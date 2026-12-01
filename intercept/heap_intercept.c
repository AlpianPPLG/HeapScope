#include "trace_writer.h"

#include <dlfcn.h>
#include <execinfo.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static void *(*real_malloc)(size_t);
static void (*real_free)(void *);
static void *(*real_calloc)(size_t, size_t);
static void *(*real_realloc)(void *, size_t);

static hs_trace_writer_t *writer;
static pthread_once_t init_once = PTHREAD_ONCE_INIT;
static _Thread_local int in_hook = 0;
static int stack_enabled = 1;
static int stack_depth = 16;

static unsigned char bootstrap_buf[256 * 1024];
static size_t bootstrap_off = 0;

static bool in_bootstrap(const void *p) {
    const unsigned char *c = (const unsigned char *)p;
    return c >= bootstrap_buf && c < bootstrap_buf + sizeof(bootstrap_buf);
}

static void *bootstrap_alloc(size_t sz) {
    size_t align = sizeof(void *);
    size_t off = (bootstrap_off + align - 1) & ~(align - 1);
    if (off + sz > sizeof(bootstrap_buf)) return NULL;
    void *p = bootstrap_buf + off;
    bootstrap_off = off + sz;
    return p;
}

static uint64_t now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC_RAW, &ts);
    return (uint64_t)ts.tv_sec * 1000000000ull + (uint64_t)ts.tv_nsec;
}

static uint32_t get_tid(void) {
#ifdef SYS_gettid
    return (uint32_t)syscall(SYS_gettid);
#else
    return (uint32_t)getpid();
#endif
}

static int capture_stack(void **buf, int max_depth) {
    if (!stack_enabled || max_depth <= 0) return 0;
    int n = backtrace(buf, max_depth);
    return n < 0 ? 0 : n;
}

static void do_init(void) {
    real_malloc = (void *(*)(size_t))dlsym(RTLD_NEXT, "malloc");
    real_free = (void (*)(void *))dlsym(RTLD_NEXT, "free");
    real_calloc = (void *(*)(size_t, size_t))dlsym(RTLD_NEXT, "calloc");
    real_realloc = (void *(*)(void *, size_t))dlsym(RTLD_NEXT, "realloc");

    const char *out = getenv("HEAPSCOPE_OUT");
    if (!out || !*out) out = "heapscope.trace.jsonl";
    const char *se = getenv("HEAPSCOPE_STACK");
    if (se) stack_enabled = atoi(se) != 0;
    const char *sd = getenv("HEAPSCOPE_STACK_DEPTH");
    if (sd) {
        stack_depth = atoi(sd);
        if (stack_depth < 0) stack_depth = 0;
        if (stack_depth > 64) stack_depth = 64;
    }

    writer = hs_trace_open(out);
    if (writer) {
        char exe[4096] = {0};
        ssize_t n = readlink("/proc/self/exe", exe, sizeof(exe) - 1);
        if (n > 0) exe[n] = 0;
        hs_trace_meta(writer, getpid(), getppid(), exe);
    }
}

static void ensure_init(void) {
    pthread_once(&init_once, do_init);
}

__attribute__((destructor))
static void hs_fini(void) {
    if (writer) {
        hs_trace_exit(writer, now_ns());
        hs_trace_close(writer);
        writer = NULL;
    }
}

void *malloc(size_t size) {
    if (!real_malloc) {
        /* early bootstrap: dlsym may call calloc/malloc */
        ensure_init();
        if (!real_malloc) return bootstrap_alloc(size);
    }
    if (in_hook) return real_malloc(size);
    in_hook = 1;
    void *ptr = real_malloc(size);
    uint64_t ts = now_ns();
    uint32_t tid = get_tid();
    void *stack[64];
    int depth = capture_stack(stack, stack_depth);
    if (writer) hs_trace_malloc(writer, ts, tid, (uintptr_t)ptr, size, stack, depth);
    in_hook = 0;
    return ptr;
}

void free(void *ptr) {
    if (!real_free) { ensure_init(); }
    if (!ptr) return;
    if (in_bootstrap(ptr)) return;
    if (in_hook) { real_free(ptr); return; }
    in_hook = 1;
    uint64_t ts = now_ns();
    uint32_t tid = get_tid();
    void *stack[64];
    int depth = capture_stack(stack, stack_depth);
    if (writer) hs_trace_free(writer, ts, tid, (uintptr_t)ptr, stack, depth);
    real_free(ptr);
    in_hook = 0;
}

void *calloc(size_t nmemb, size_t size) {
    if (!real_calloc) {
        /* dlsym may call calloc; serve from bootstrap */
        size_t total = nmemb * size;
        void *p = bootstrap_alloc(total);
        if (p) memset(p, 0, total);
        ensure_init();
        return p;
    }
    if (in_hook) return real_calloc(nmemb, size);
    in_hook = 1;
    void *ptr = real_calloc(nmemb, size);
    uint64_t ts = now_ns();
    uint32_t tid = get_tid();
    void *stack[64];
    int depth = capture_stack(stack, stack_depth);
    if (writer) hs_trace_calloc(writer, ts, tid, (uintptr_t)ptr, nmemb, size, stack, depth);
    in_hook = 0;
    return ptr;
}

void *realloc(void *old_ptr, size_t size) {
    if (!real_realloc) { ensure_init(); if (!real_realloc) return NULL; }
    if (in_bootstrap(old_ptr)) {
        /* can't realloc bootstrap memory; allocate new via real malloc */
        void *p = real_malloc(size);
        if (p && old_ptr) memcpy(p, old_ptr, size); /* best effort */
        return p;
    }
    if (in_hook) return real_realloc(old_ptr, size);
    in_hook = 1;
    void *ptr = real_realloc(old_ptr, size);
    uint64_t ts = now_ns();
    uint32_t tid = get_tid();
    void *stack[64];
    int depth = capture_stack(stack, stack_depth);
    if (writer) hs_trace_realloc(writer, ts, tid, (uintptr_t)old_ptr, (uintptr_t)ptr, size, stack, depth);
    in_hook = 0;
    return ptr;
}