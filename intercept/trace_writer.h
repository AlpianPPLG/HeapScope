#ifndef HEAPSCOPE_TRACE_WRITER_H
#define HEAPSCOPE_TRACE_WRITER_H

#include <stddef.h>
#include <stdint.h>

typedef struct hs_trace_writer hs_trace_writer_t;

hs_trace_writer_t *hs_trace_open(const char *path);
void hs_trace_close(hs_trace_writer_t *w);
void hs_trace_write_raw(hs_trace_writer_t *w, const char *line, size_t len);

/* High-level event helpers. These format into a stack buffer and call write_raw. */
void hs_trace_meta(hs_trace_writer_t *w, int pid, int ppid, const char *exe);
void hs_trace_malloc(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t ptr, size_t size, void **stack, int depth);
void hs_trace_free(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t ptr, void **stack, int depth);
void hs_trace_calloc(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t ptr, size_t nmemb, size_t size, void **stack, int depth);
void hs_trace_realloc(hs_trace_writer_t *w, uint64_t ts_ns, uint32_t tid, uintptr_t old_ptr, uintptr_t ptr, size_t size, void **stack, int depth);
void hs_trace_exit(hs_trace_writer_t *w, uint64_t ts_ns);

#endif /* HEAPSCOPE_TRACE_WRITER_H */