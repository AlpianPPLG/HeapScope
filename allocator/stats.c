#include "heap_alloc.h"
#include <stdio.h>
#include <string.h>

void hs_stats_reset(hs_stats_t *s) {
    if (!s) return;
    memset(s, 0, sizeof(*s));
}

double hs_internal_frag_ratio(const hs_stats_t *s) {
    if (!s) return 0.0;
    uint64_t denom = s->live_bytes + s->internal_frag_bytes;
    if (denom == 0) return 0.0;
    return (double)s->internal_frag_bytes / (double)denom;
}

double hs_utilization(const hs_stats_t *s) {
    if (!s || s->mapped_bytes == 0) return 0.0;
    return (double)s->live_bytes / (double)s->mapped_bytes;
}

void hs_stats_print(const hs_stats_t *s, const char *name) {
    if (!s) return;
    const char *n = name ? name : "allocator";
    printf("== %s stats ==\n", n);
    printf("alloc_count:        %llu\n", (unsigned long long)s->alloc_count);
    printf("free_count:         %llu\n", (unsigned long long)s->free_count);
    printf("realloc_count:      %llu\n", (unsigned long long)s->realloc_count);
    printf("live_count:         %llu\n", (unsigned long long)s->live_count);
    printf("live_bytes:         %llu\n", (unsigned long long)s->live_bytes);
    printf("peak_live_bytes:    %llu\n", (unsigned long long)s->peak_live_bytes);
    printf("total_alloc_bytes:  %llu\n", (unsigned long long)s->total_alloc_bytes);
    printf("total_free_bytes:   %llu\n", (unsigned long long)s->total_free_bytes);
    printf("mapped_bytes:       %llu\n", (unsigned long long)s->mapped_bytes);
    printf("internal_frag_bytes:%llu\n", (unsigned long long)s->internal_frag_bytes);
    printf("external_frag_bytes:%llu\n", (unsigned long long)s->external_frag_bytes);
    printf("internal_frag_ratio:%f\n", hs_internal_frag_ratio(s));
    printf("utilization:        %f\n", hs_utilization(s));
}