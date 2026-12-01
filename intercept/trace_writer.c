#include "trace_writer.h"

#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>

struct hs_trace_writer {
    int fd;
    pthread_mutex_t lock;
};

static size_t hs_u64_to_hex(uint64_t v, char *buf, size_t cap) {
    static const char hex[] = "0123456789abcdef";
    char tmp[18];
    int i = 0;
    if (cap < 3) return 0;
    if (v == 0) {
        buf[0] = '0'; buf[1] = 'x'; buf[2] = '0'; return 3;
    }
    while (v && i < 16) { tmp[i++] = hex[v & 0xF]; v >>= 4; }
    size_t n = 0;
    buf[n++] = '0'; buf[n++] = 'x';
    while (i > 0 && n + 1 < cap) buf[n++] = tmp[--i];
    return n;
}

static size_t hs_append(char *buf, size_t cap, size_t pos, const char *s) {
    while (*s && pos + 1 < cap) buf[pos++] = *s++;
    return pos;
}

static size_t hs_append_u64(char *buf, size_t cap, size_t pos, uint64_t v) {
    char tmp[32];
    int n = snprintf(tmp, sizeof(tmp), "%llu", (unsigned long long)v);
    if (n < 0) return pos;
    for (int i = 0; i < n && pos + 1 < cap; i++) buf[pos++] = tmp[i];
    return pos;
}

hs_trace_writer_t *hs_trace_open(const char *path) {
    if (!path) path = "heapscope.trace.jsonl";
    int fd = open(path, O_CREAT | O_TRUNC | O_WRONLY | O_CLOEXEC, 0644);
    if (fd < 0) return NULL;
    hs_trace_writer_t *w = (hs_trace_writer_t *)malloc(sizeof(hs_trace_writer_t));
    if (!w) { close(fd); return NULL; }
    w->fd = fd;
    pthread_mutex_init(&w->lock, NULL);
    return w;
}

void hs_trace_close(hs_trace_writer_t *w) {
    if (!w) return;
    pthread_mutex_lock(&w->lock);
    if (w->fd >= 0) { close(w->fd); w->fd = -1; }
    pthread_mutex_unlock(&w->lock);
    pthread_mutex_destroy(&w->lock);
    free(w);
}

void hs_trace_write_raw(hs_trace_writer_t *w, const char *line, size_t len) {
    if (!w || !line || len == 0) return;
    pthread_mutex_lock(&w->lock);
    if (w->fd >= 0) {
        ssize_t off = 0;
        while ((size_t)off < len) {
            ssize_t n = write(w->fd, line + off, len - (size_t)off);
            if (n <= 0) break;
            off += n;
        }
    }
    pthread_mutex_unlock(&w->lock);
}

static void hs_write_line(hs_trace_writer_t *w, char *buf, size_t pos) {
    if (pos + 2 >= 4096) pos = 4095;
    buf[pos++] = '\n';
    hs_trace_write_raw(w, buf, pos);
}

void hs_trace_meta(hs_trace_writer_t *w, int pid, int ppid, const char *exe) {
    char buf[4096];
    size_t p = 0;
    p = hs_append(buf, sizeof(buf), p, "{\"type\":\"meta\",\"v\":1,\"pid\":");
    p = hs_append_u64(buf, sizeof(buf), p, (uint64_t)pid);
    p = hs_append(buf, sizeof(buf), p, ",\"ppid\":");
    p = hs_append_u64(buf, sizeof(buf), p, (uint64_t)ppid);
    p = hs_append(buf, sizeof(buf), p, ",\"exe\":\"");
    for (const char *s = exe ? exe : ""; *s && p + 2 < sizeof(buf); s++) {
        if (*s == '"' || *s == '\\') buf[p++] = '\\';
        buf[p++] = *s;
    }
    p = hs_append(buf, sizeof(buf), p, "\"}");
    hs_write_line(w, buf, p);
}

static size_t hs_append_stack(char *buf, size_t cap, size_t pos, void **stack, int depth) {
    pos = hs_append(buf, cap, pos, ",\"stack\":[");
    for (int i = 0; i < depth; i++) {
        if (i) pos = hs_append(buf, cap, pos, ",");
        pos = hs_append(buf, cap, pos, "\"");
        char hex[32];
        size_t hn = hs_u64_to_hex((uint64_t)(uintptr_t)stack[i], hex, sizeof(hex));
        for (size_t j = 0; j < hn && pos + 1 < cap; j++) buf[pos++] = hex[j];
        pos = hs_append(buf, cap, pos, "\"");
    }
    pos = hs_append(buf, cap, pos, "]");
    return pos;
}

void hs_trace_malloc(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t ptr, size_t size, void **stack, int depth) {
    char buf[4096]; size_t p = 0; char hex[32]; size_t hn;
    p = hs_append(buf, sizeof(buf), p, "{\"type\":\"malloc\",\"ts_ns\":");
    p = hs_append_u64(buf, sizeof(buf), p, ts_ns);
    p = hs_append(buf, sizeof(buf), p, ",\"tid\":");
    p = hs_append_u64(buf, sizeof(buf), p, tid);
    p = hs_append(buf, sizeof(buf), p, ",\"ptr\":\"");
    hn = hs_u64_to_hex((uint64_t)ptr, hex, sizeof(hex));
    for (size_t i=0;i<hn && p+1<sizeof(buf);i++) buf[p++]=hex[i];
    p = hs_append(buf, sizeof(buf), p, "\",\"size\":");
    p = hs_append_u64(buf, sizeof(buf), p, (uint64_t)size);
    p = hs_append_stack(buf, sizeof(buf), p, stack, depth);
    p = hs_append(buf, sizeof(buf), p, "}");
    hs_write_line(w, buf, p);
}

void hs_trace_free(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t ptr, void **stack, int depth) {
    char buf[4096]; size_t p = 0; char hex[32]; size_t hn;
    p = hs_append(buf, sizeof(buf), p, "{\"type\":\"free\",\"ts_ns\":");
    p = hs_append_u64(buf, sizeof(buf), p, ts_ns);
    p = hs_append(buf, sizeof(buf), p, ",\"tid\":");
    p = hs_append_u64(buf, sizeof(buf), p, tid);
    p = hs_append(buf, sizeof(buf), p, ",\"ptr\":\"");
    hn = hs_u64_to_hex((uint64_t)ptr, hex, sizeof(hex));
    for (size_t i=0;i<hn && p+1<sizeof(buf);i++) buf[p++]=hex[i];
    p = hs_append(buf, sizeof(buf), p, "\"");
    p = hs_append_stack(buf, sizeof(buf), p, stack, depth);
    p = hs_append(buf, sizeof(buf), p, "}");
    hs_write_line(w, buf, p);
}

void hs_trace_calloc(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t ptr, size_t nmemb, size_t size, void **stack, int depth) {
    char buf[4096]; size_t p = 0; char hex[32]; size_t hn;
    p = hs_append(buf, sizeof(buf), p, "{\"type\":\"calloc\",\"ts_ns\":");
    p = hs_append_u64(buf, sizeof(buf), p, ts_ns);
    p = hs_append(buf, sizeof(buf), p, ",\"tid\":");
    p = hs_append_u64(buf, sizeof(buf), p, tid);
    p = hs_append(buf, sizeof(buf), p, ",\"ptr\":\"");
    hn = hs_u64_to_hex((uint64_t)ptr, hex, sizeof(hex));
    for (size_t i=0;i<hn && p+1<sizeof(buf);i++) buf[p++]=hex[i];
    p = hs_append(buf, sizeof(buf), p, "\",\"nmemb\":");
    p = hs_append_u64(buf, sizeof(buf), p, (uint64_t)nmemb);
    p = hs_append(buf, sizeof(buf), p, ",\"size\":");
    p = hs_append_u64(buf, sizeof(buf), p, (uint64_t)size);
    p = hs_append_stack(buf, sizeof(buf), p, stack, depth);
    p = hs_append(buf, sizeof(buf), p, "}");
    hs_write_line(w, buf, p);
}

void hs_trace_realloc(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t old_ptr, uintptr_t ptr, size_t size, void **stack, int depth) {
    char buf[4096]; size_t p = 0; char hex[32]; size_t hn;
    p = hs_append(buf, sizeof(buf), p, "{\"type\":\"realloc\",\"ts_ns\":");
    p = hs_append_u64(buf, sizeof(buf), p, ts_ns);
    p = hs_append(buf, sizeof(buf), p, ",\"tid\":");
    p = hs_append_u64(buf, sizeof(buf), p, tid);
    p = hs_append(buf, sizeof(buf), p, ",\"old_ptr\":\"");
    hn = hs_u64_to_hex((uint64_t)old_ptr, hex, sizeof(hex));
    for (size_t i=0;i<hn && p+1<sizeof(buf);i++) buf[p++]=hex[i];
    p = hs_append(buf, sizeof(buf), p, "\",\"ptr\":\"");
    hn = hs_u64_to_hex((uint64_t)ptr, hex, sizeof(hex));
    for (size_t i=0;i<hn && p+1<sizeof(buf);i++) buf[p++]=hex[i];
    p = hs_append(buf, sizeof(buf), p, "\",\"size\":");
    p = hs_append_u64(buf, sizeof(buf), p, (uint64_t)size);
    p = hs_append_stack(buf, sizeof(buf), p, stack, depth);
    p = hs_append(buf, sizeof(buf), p, "}");
    hs_write_line(w, buf, p);
}

void hs_trace_exit(hs_trace_writer_t *w, uint64_t ts_ns) {
    char buf[256]; size_t p = 0;
    p = hs_append(buf, sizeof(buf), p, "{\"type\":\"exit\",\"ts_ns\":");
    p = hs_append_u64(buf, sizeof(buf), p, ts_ns);
    p = hs_append(buf, sizeof(buf), p, "}");
    hs_write_line(w, buf, p);
}