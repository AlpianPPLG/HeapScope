#include "heap_alloc.h"
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stdbool.h>

typedef struct hs_slab_chunk {
    struct hs_slab_chunk *next;
    uint8_t *mem;
    size_t slot_count;
} hs_slab_chunk_t;

typedef struct hs_slab_free_node {
    struct hs_slab_free_node *next;
} hs_slab_free_node_t;

struct hs_slab {
    size_t slot_size;
    size_t slots_per_chunk;
    hs_slab_chunk_t *chunks;
    hs_slab_free_node_t *free_list;
    hs_stats_t stats;
};

static size_t hs_align_up(size_t x, size_t a) { return (x + (a - 1)) & ~(a - 1); }

static bool hs_slab_grow(hs_slab_t *s) {
    hs_slab_chunk_t *chunk = (hs_slab_chunk_t *)calloc(1, sizeof(hs_slab_chunk_t));
    if (!chunk) return false;
    size_t bytes = s->slot_size * s->slots_per_chunk;
    chunk->mem = (uint8_t *)malloc(bytes);
    if (!chunk->mem) { free(chunk); return false; }
    chunk->slot_count = s->slots_per_chunk;
    chunk->next = s->chunks;
    s->chunks = chunk;
    s->stats.mapped_bytes += (uint64_t)bytes;

    for (size_t i = 0; i < s->slots_per_chunk; i++) {
        hs_slab_free_node_t *node = (hs_slab_free_node_t *)(chunk->mem + i * s->slot_size);
        node->next = s->free_list;
        s->free_list = node;
    }
    return true;
}

hs_slab_t *hs_slab_create(size_t slot_size, size_t slots_per_chunk) {
    if (slot_size == 0 || slots_per_chunk == 0) return NULL;
    size_t min_slot = sizeof(hs_slab_free_node_t);
    if (slot_size < min_slot) slot_size = min_slot;
    slot_size = hs_align_up(slot_size, sizeof(void *));

    hs_slab_t *s = (hs_slab_t *)calloc(1, sizeof(hs_slab_t));
    if (!s) return NULL;
    s->slot_size = slot_size;
    s->slots_per_chunk = slots_per_chunk;
    hs_stats_reset(&s->stats);
    if (!hs_slab_grow(s)) {
        free(s);
        return NULL;
    }
    return s;
}

void *hs_slab_alloc_sized(hs_slab_t *s, size_t requested_size) {
    if (!s) return NULL;
    if (!s->free_list) {
        if (!hs_slab_grow(s)) return NULL;
    }
    hs_slab_free_node_t *node = s->free_list;
    s->free_list = node->next;
    memset(node, 0, s->slot_size);

    s->stats.alloc_count++;
    s->stats.live_count++;
    s->stats.live_bytes += (uint64_t)s->slot_size;
    s->stats.total_alloc_bytes += (uint64_t)s->slot_size;
    if (requested_size > 0 && requested_size < s->slot_size) {
        s->stats.internal_frag_bytes += (uint64_t)(s->slot_size - requested_size);
    }
    if (s->stats.live_bytes > s->stats.peak_live_bytes) {
        s->stats.peak_live_bytes = s->stats.live_bytes;
    }
    return (void *)node;
}

void *hs_slab_alloc(hs_slab_t *s) {
    return hs_slab_alloc_sized(s, s ? s->slot_size : 0);
}

static bool hs_slab_owns(const hs_slab_t *s, const void *ptr) {
    const uint8_t *p = (const uint8_t *)ptr;
    for (const hs_slab_chunk_t *c = s->chunks; c; c = c->next) {
        size_t bytes = s->slot_size * c->slot_count;
        if (p >= c->mem && p < c->mem + bytes) {
            size_t off = (size_t)(p - c->mem);
            return (off % s->slot_size) == 0;
        }
    }
    return false;
}

void hs_slab_free(hs_slab_t *s, void *ptr) {
    if (!s || !ptr) return;
    if (!hs_slab_owns(s, ptr)) return; /* debug-mode candidate: assert */
    hs_slab_free_node_t *node = (hs_slab_free_node_t *)ptr;
    node->next = s->free_list;
    s->free_list = node;

    if (s->stats.live_count > 0) s->stats.live_count--;
    if (s->stats.live_bytes >= s->slot_size) s->stats.live_bytes -= (uint64_t)s->slot_size;
    s->stats.free_count++;
    s->stats.total_free_bytes += (uint64_t)s->slot_size;
    /* Internal frag is tracked conservatively on alloc; exact per-object requested size
     * would require metadata. MVP keeps alloc-time accounting. */
}

void hs_slab_destroy(hs_slab_t *s) {
    if (!s) return;
    hs_slab_chunk_t *c = s->chunks;
    while (c) {
        hs_slab_chunk_t *next = c->next;
        free(c->mem);
        free(c);
        c = next;
    }
    free(s);
}

void hs_slab_stats(const hs_slab_t *s, hs_stats_t *out) {
    if (!out) return;
    if (!s) { hs_stats_reset(out); return; }
    *out = s->stats;
    /* external frag estimate: mapped minus live minus free-slot bytes is 0 for pure slab;
     * real external frag comes from partially used chunks that can't be returned. */
    uint64_t live_or_free = s->stats.mapped_bytes;
    if (live_or_free >= s->stats.live_bytes)
        out->external_frag_bytes = 0;
}

size_t hs_slab_slot_size(const hs_slab_t *s) { return s ? s->slot_size : 0; }