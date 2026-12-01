#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    void *ptrs[256];
    for (int i = 0; i < 256; i++) {
        size_t sz = (size_t)(16 + (i % 200));
        ptrs[i] = malloc(sz);
        if (!ptrs[i]) { perror("malloc"); return 1; }
        memset(ptrs[i], i & 0xff, sz);
    }
    for (int i = 0; i < 256; i += 2) {
        free(ptrs[i]);
        ptrs[i] = NULL;
    }
    for (int i = 0; i < 256; i += 2) {
        ptrs[i] = malloc(64);
        if (ptrs[i]) memset(ptrs[i], 0xab, 64);
    }
    for (int i = 0; i < 256; i++) free(ptrs[i]);
    printf("workload_small done\n");
    return 0;
}