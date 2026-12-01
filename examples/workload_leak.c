#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void *leaky_alloc(size_t n) {
    void *p = malloc(n);
    if (p) memset(p, 0x42, n < 32 ? n : 32);
    return p;
}

int main(void) {
    for (int i = 0; i < 50; i++) {
        void *p = malloc(128);
        if (p) memset(p, 0, 128);
        free(p);
    }
    for (int i = 0; i < 20; i++) {
        /* intentional leak for demo */
        void *p = leaky_alloc(1024 * (size_t)(i + 1));
        (void)p;
    }
    printf("workload_leak done\n");
    return 0;
}