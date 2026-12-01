#ifndef HEAPSCOPE_HEAP_ALLOC_H
#define HEAPSCOPE_HEAP_ALLOC_H

#include <stddef.h>
#include <stdint.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct hs_stats {
    uint64_t alloc_count;
    uint64_t free_count;
    uint64_t realloc_count;
    uint64_t live_count;
    uint64_t live_bytes;          /* requested bytes still live */
    uint64_t peak_live_bytes;
    uint64_t total_alloc_bytes;   /* cumulative requested bytes */
    uint64_t total_free_bytes;
    uint64_t mapped_bytes;        /* bytes obtained from backing memory */
    uint64_t internal_frag_bytes; /* alignment/rounding waste */
    uint64_t external_frag_bytes; /* estimated unusable free bytes */
} hs_stats_t;

typedef struct hs_arena hs_arena_t;
typedef struct hs_slab  hs_slab_t;

/* ---- Arena ---- */
hs_arena_t *hs_arena_create(size_t capacity);
void       *hs_arena_alloc(hs_arena_t *a, size_t size, size_t align);
void        hs_arena_reset(hs_arena_t *a);
void        hs_arena_destroy(hs_arena_t *a);
void        hs_arena_stats(const hs_arena_t *a, hs_stats_t *out);
size_t      hs_arena_capacity(const hs_arena_t *a);
size_t      hs_arena_used(const hs_arena_t *a);

/* ---- Slab ---- */
hs_slab_t  *hs_slab_create(size_t slot_size, size_t slots_per_chunk);
void       *hs_slab_alloc(hs_slab_t *s);
void       *hs_slab_alloc_sized(hs_slab_t *s, size_t requested_size);
void        hs_slab_free(hs_slab_t *s, void *ptr);
void        hs_slab_destroy(hs_slab_t *s);
void        hs_slab_stats(const hs_slab_t *s, hs_stats_t *out);
size_t      hs_slab_slot_size(const hs_slab_t *s);

/* ---- Stats helpers ---- */
void hs_stats_reset(hs_stats_t *s);
void hs_stats_print(const hs_stats_t *s, const char *name);
double hs_internal_frag_ratio(const hs_stats_t *s);
double hs_utilization(const hs_stats_t *s);

#ifdef __cplusplus
}
#endif

#endif /* HEAPSCOPE_HEAP_ALLOC_H */