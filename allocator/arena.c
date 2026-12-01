#include "heap_alloc.h"
#include <stdlib.h>
#include <string.h>
#include <stdint.h>

struct hs_arena {
    uint8_t *base;
    size_t capacity;
    size_t offset;
    hs_stats_t stats;
};

static size_t hs_align_up_size(size_t x, size_t align) {
    return (x + (align - 1)) & ~(align - 1);
}

static size_t hs_norm_align(size_t align) {
    size_t d = sizeof(void *);
    if (align < d) return d;
    /* round up to power of two */
    align--;
    align |= align >> 1;
    align |= align >> 2;
    align |= align >> 4;
    align |= align >> 8;
    align |= align >> 16;
#if SIZE_MAX > 0xffffffffu
    align |= align >> 32;
#endif
    align++;
    return align;
}

hs_arena_t *hs_arena_create(size_t capacity) {
    if (capacity == 0) return NULL;
    hs_arena_t *a = (hs_arena_t *)calloc(1, sizeof(hs_arena_t));
    if (!a) return NULL;
    a->base = (uint8_t *)malloc(capacity);
    if (!a->base) {
        free(a);
        return NULL;
    }
    a->capacity = capacity;
    a->offset = 0;
    hs_stats_reset(&a->stats);
    a->stats.mapped_bytes = (uint64_t)capacity;
    return a;
}

void *hs_arena_alloc(hs_arena_t *a, size_t size, size_t align) {
    if (!a || size == 0) return NULL;
    align = hs_norm_align(align);
    size_t cur = (size_t)(a->base + a->offset - a->base);
    size_t aligned = hs_align_up_size(cur, align);
    size_t pad = aligned - cur;
    if (aligned > a->capacity || size > a->capacity - aligned) {
        return NULL;
    }
    void *ptr = a->base + aligned;
    a->offset = aligned + size;
    a->stats.alloc_count++;
    a->stats.live_count++;
    a->stats.live_bytes += (uint64_t)size;
    a->stats.total_alloc_bytes += (uint64_t)size;
    a->stats.internal_frag_bytes += (uint64_t)pad;
    if (a->stats.live_bytes > a->stats.peak_live_bytes) {
        a->stats.peak_live_bytes = a->stats.live_bytes;
    }
    /* tail waste is external-like but not tracked per alloc; reported as mapped-live-internal */
    return ptr;
}

void hs_arena_reset(hs_arena_t *a) {
    if (!a) return;
    a->offset = 0;
    a->stats.free_count += a->stats.live_count;
    a->stats.total_free_bytes += a->stats.live_bytes;
    a->stats.live_count = 0;
    a->stats.live_bytes = 0;
    a->stats.internal_frag_bytes = 0;
    a->stats.external_frag_bytes = 0;
}

void hs_arena_destroy(hs_arena_t *a) {
    if (!a) return;
    free(a->base);
    free(a);
}

void hs_arena_stats(const hs_arena_t *a, hs_stats_t *out) {
    if (!out) return;
    if (!a) { hs_stats_reset(out); return; }
    *out = a->stats;
    /* external frag estimate: unusable tail when capacity remains but not accounted as live/internal */
    uint64_t used = (uint64_t)a->offset;
    if (a->stats.mapped_bytes >= used) {
        uint64_t tail = a->stats.mapped_bytes - used;
        /* tail is not necessarily external frag; report conservatively as 0 in MVP */
        (void)tail;
    }
    out->external_frag_bytes = 0;
}

size_t hs_arena_capacity(const hs_arena_t *a) { return a ? a->capacity : 0; }
size_t hs_arena_used(const hs_arena_t *a) { return a ? a->offset : 0; }