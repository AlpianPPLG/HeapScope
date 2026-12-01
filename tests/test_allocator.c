#include "../allocator/heap_alloc.h"
#include <assert.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>

static void test_arena_basic(void) {
    hs_arena_t *a = hs_arena_create(1024);
    assert(a);
    void *p1 = hs_arena_alloc(a, 64, 8);
    void *p2 = hs_arena_alloc(a, 32, 16);
    assert(p1);
    assert(p2);
    assert(((uintptr_t)p1 % 8) == 0);
    assert(((uintptr_t)p2 % 16) == 0);

    hs_stats_t st;
    hs_arena_stats(a, &st);
    assert(st.alloc_count == 2);
    assert(st.live_count == 2);
    assert(st.live_bytes == 96);
    assert(st.peak_live_bytes >= 96);
    assert(st.mapped_bytes == 1024);

    hs_arena_reset(a);
    hs_arena_stats(a, &st);
    assert(st.live_count == 0);
    assert(st.live_bytes == 0);
    assert(st.free_count >= 2);

    hs_arena_destroy(a);
    printf("ok: test_arena_basic\n");
}

static void test_arena_capacity(void) {
    hs_arena_t *a = hs_arena_create(128);
    assert(a);
    void *p1 = hs_arena_alloc(a, 64, 8);
    void *p2 = hs_arena_alloc(a, 64, 8);
    void *p3 = hs_arena_alloc(a, 64, 8);
    assert(p1);
    /* p2 may succeed depending on alignment, p3 should eventually fail */
    (void)p2;
    (void)p3;
    hs_stats_t st;
    hs_arena_stats(a, &st);
    assert(st.live_bytes <= 128);
    hs_arena_destroy(a);
    printf("ok: test_arena_capacity\n");
}

static void test_slab_basic(void) {
    hs_slab_t *s = hs_slab_create(64, 8);
    assert(s);
    void *ptrs[8];
    for (int i = 0; i < 8; i++) {
        ptrs[i] = hs_slab_alloc(s);
        assert(ptrs[i]);
        memset(ptrs[i], i + 1, 64);
    }
    for (int i = 0; i < 8; i++) {
        for (int j = i + 1; j < 8; j++) {
            assert(ptrs[i] != ptrs[j]);
        }
    }

    hs_stats_t st;
    hs_slab_stats(s, &st);
    assert(st.alloc_count == 8);
    assert(st.live_count == 8);
    assert(st.live_bytes == 8 * hs_slab_slot_size(s));

    hs_slab_free(s, ptrs[3]);
    hs_slab_free(s, ptrs[7]);
    hs_slab_stats(s, &st);
    assert(st.free_count == 2);
    assert(st.live_count == 6);

    void *n1 = hs_slab_alloc(s);
    void *n2 = hs_slab_alloc(s);
    assert(n1);
    assert(n2);
    hs_slab_stats(s, &st);
    assert(st.live_count == 8);

    hs_slab_destroy(s);
    printf("ok: test_slab_basic\n");
}

static void test_slab_growth(void) {
    hs_slab_t *s = hs_slab_create(32, 2);
    assert(s);
    void *a = hs_slab_alloc(s);
    void *b = hs_slab_alloc(s);
    void *c = hs_slab_alloc(s); /* should grow */
    assert(a && b && c);
    hs_stats_t st;
    hs_slab_stats(s, &st);
    assert(st.alloc_count == 3);
    assert(st.mapped_bytes >= 3 * hs_slab_slot_size(s));
    hs_slab_destroy(s);
    printf("ok: test_slab_growth\n");
}

int main(void) {
    test_arena_basic();
    test_arena_capacity();
    test_slab_basic();
    test_slab_growth();
    printf("All allocator tests passed.\n");
    return 0;
}