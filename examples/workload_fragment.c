#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(void) {
    void *ptrs[1024] = {0};
    for (int i = 0; i < 1024; i++) {
        ptrs[i] = malloc((size_t)(32 + (i % 7) * 16));
        if (ptrs[i]) memset(ptrs[i], i & 0xff, 16);
    }
    /* free every other block to create holes */
    for (int i = 0; i < 1024; i += 2) {
        free(ptrs[i]);
        ptrs[i] = NULL;
    }
    /* allocate larger blocks that may not fit holes perfectly */
    for (int i = 0; i < 512; i++) {
        void *p = malloc(192);
        if (p) memset(p, 0xcd, 192);
        /* intentionally leak some to make fragmentation/leak report interesting in demo */
        if (i % 16 != 0) free(p);
    }
    for (int i = 1; i < 1024; i += 2) free(ptrs[i]);
    printf("workload_fragment done\n");
    return 0;
}