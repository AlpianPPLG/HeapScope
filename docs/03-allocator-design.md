# 03 — Allocator Design

## 1. Tujuan Allocator HeapScope

Allocator di HeapScope **bukan** untuk menggantikan glibc malloc. Tujuannya:

- Menunjukkan pemahaman layout memory, alignment, fragmentation, dan bookkeeping.
- Menyediakan allocator yang *observable*: semua operasi memperbarui statistik.
- Menjadi objek eksperimen benchmark/profiling.

Dua allocator MVP:

1. **Arena (bump) allocator** — cepat, sederhana, free massal.
2. **Slab allocator** — fixed-size class, free individual, cocok untuk object berulang.

## 2. Common API

```c
// allocator/heap_alloc.h
typedef struct hs_stats {
    uint64_t alloc_count;
    uint64_t free_count;
    uint64_t realloc_count;
    uint64_t live_count;
    uint64_t live_bytes;        // bytes requested & masih live
    uint64_t peak_live_bytes;
    uint64_t total_alloc_bytes; // cumulative requested
    uint64_t total_free_bytes;
    uint64_t mapped_bytes;      // bytes dari OS/mmap/sbrk-equivalent pool
    uint64_t internal_frag_bytes; // pembulatan/alignment/size-class waste
    uint64_t external_frag_bytes; // estimasi (slab/free-list)
} hs_stats_t;

typedef struct hs_arena hs_arena_t;
typedef struct hs_slab  hs_slab_t;

hs_arena_t *hs_arena_create(size_t capacity);
void       *hs_arena_alloc(hs_arena_t *a, size_t size, size_t align);
void        hs_arena_reset(hs_arena_t *a);   // free massal
void        hs_arena_destroy(hs_arena_t *a);
void        hs_arena_stats(hs_arena_t *a, hs_stats_t *out);

hs_slab_t  *hs_slab_create(size_t slot_size, size_t slots_per_chunk);
void       *hs_slab_alloc(hs_slab_t *s);
void        hs_slab_free(hs_slab_t *s, void *ptr);
void        hs_slab_destroy(hs_slab_t *s);
void        hs_slab_stats(hs_slab_t *s, hs_stats_t *out);
```

Catatan: API arena menerima `align` untuk menunjukkan pemahaman alignment. Slab memiliki alignment implisit dari `slot_size` dan header layout.

## 3. Arena Allocator

### 3.1 Konsep

Arena memiliki buffer kontinu dan pointer offset (`bump`). Alokasi hanya menaikkan pointer. Deallocation individual tidak didukung; pembebasan dilakukan dengan `reset` atau `destroy`.

```
+---------------------------------------------------------------+
| arena header | object A | pad | object B | pad | object C | ... free ... |
+---------------------------------------------------------------+
^base           ^bump(old)       ^bump
```

### 3.2 Layout

```c
struct hs_arena {
    uint8_t *base;
    size_t   capacity;
    size_t   offset;      // bump pointer
    hs_stats_t stats;
};
```

MVP: satu region `mmap`/`malloc` besar. Stretch: chain of regions saat penuh.

### 3.3 Algoritma Alloc

```text
alloc(a, size, align):
  align = normalize(align) >= sizeof(void*)
  start = align_up(a.base + a.offset, align)
  end   = start + size
  if end > a.base + a.capacity: return NULL
  a.offset = end - a.base
  update stats (alloc_count++, live_bytes+=size, peak=max, internal_frag+=padding)
  return start
```

### 3.4 Fragmentasi Arena

- **Internal fragmentation**: padding alignment + sisa slot yang tidak terpakai sampai reset. Dihitung sebagai `aligned_start - bump_before`.
- **External fragmentation**: secara praktis tidak ada dalam satu bump linear, tapi ada *wasted tail* jika sisa capacity tidak cukup untuk request berikutnya.
- **Caveat**: arena tidak bisa `free` individual, jadi live bytes "logis" bisa turun hanya saat `reset`.

### 3.5 Use Cases

- Alokasi fase request/job yang hidup bersama.
- Compiler/interpreter temporary objects.
- Parsing/AST building.

## 4. Slab Allocator

### 4.1 Konsep

Slab membagi chunk memory menjadi slot fixed-size. Cocok untuk alokasi object dengan ukuran sama/serupa. Free individual dilakukan dengan mengembalikan slot ke free list.

```
Chunk:
+--------+--------+--------+--------+--------+
| slot0  | slot1  | slot2  | slot3  | slot4  | ...
+--------+--------+--------+--------+--------+
             ^free      ^used     ^free
Free list: slot2 -> slot0 -> NULL
```

### 4.2 Layout

```c
typedef struct hs_slab_chunk {
    struct hs_slab_chunk *next;
    uint8_t *mem;
    size_t   slot_size;
    size_t   slot_count;
    uint64_t free_bitmap_words; // optional; MVP uses intrusive free list
} hs_slab_chunk_t;

typedef struct hs_slab_free_node {
    struct hs_slab_free_node *next;
} hs_slab_free_node_t;

struct hs_slab {
    size_t slot_size;      // >= sizeof(void*) and aligned
    size_t slots_per_chunk;
    hs_slab_chunk_t *chunks;
    hs_slab_free_node_t *free_list;
    hs_stats_t stats;
};
```

### 4.3 Algoritma

**Create**: alokasikan chunk pertama, bangun free list untuk semua slot.

**Alloc**:
```text
alloc(s):
  if s.free_list == NULL: grow_chunk(s)
  if s.free_list == NULL: return NULL
  node = s.free_list
  s.free_list = node.next
  stats.alloc_count++; stats.live_count++; stats.live_bytes += s.slot_size
  stats.internal_frag_bytes += (s.slot_size - requested_size?) // see note
  return node
```

**Free**:
```text
free(s, ptr):
  validate ptr in chunk range (debug mode)
  node = (hs_slab_free_node_t*)ptr
  node.next = s.free_list
  s.free_list = node
  stats.free_count++; stats.live_count--; stats.live_bytes -= s.slot_size
```

> **Catatan internal fragmentation slab**: jika user meminta 48 bytes tapi slot class 64 bytes, 16 bytes adalah internal fragmentation. API MVP `hs_slab_alloc` tidak menerima size; varian `hs_slab_alloc_sized` bisa mencatat requested size untuk metrik akurat.

### 4.4 Fragmentasi Slab

- **Internal**: `slot_size - requested_size`.
- **External**: rendah untuk objek same-size, tapi bisa ada chunk sebagian terpakai yang tidak bisa dikembalikan ke OS karena masih ada slot live. Metrik: `mapped_bytes - live_bytes - free_bytes_in_reusable_chunks`.

## 5. Statistik & Metrik

### 5.1 Metrik Wajib MVP

| Metrik | Definisi | Sumber |
|---|---|---|
| `alloc_count` | Jumlah alokasi sukses | counter |
| `free_count` | Jumlah free sukses | counter |
| `live_count` | Alokasi yang belum dibebaskan | alloc - free |
| `live_bytes` | Bytes request yang masih live | sum(requested) |
| `peak_live_bytes` | Max `live_bytes` | max tracker |
| `mapped_bytes` | Bytes diperoleh dari OS/pool | mmap/chunk size |
| `internal_frag_bytes` | Waste karena alignment/size class | padding + rounding |
| `external_frag_bytes` | Estimasi free tapi tidak usable | allocator-specific |

### 5.2 Definisi Fragmentasi (Harus Dilaporkan)

Fragmentasi sering disalahartikan. HeapScope melaporkan definisi di output:

- **Internal fragmentation ratio**: `internal_frag_bytes / (live_bytes + internal_frag_bytes)`.
- **External fragmentation ratio**: `external_frag_bytes / mapped_bytes`.
- **Heap utilization**: `live_bytes / mapped_bytes`.

Untuk trace interceptor (bukan allocator custom), external fragmentation *sebenarnya* sulit diukur tanpa akses internal allocator libc. Maka profiler melaporkan **estimasi** berbasis virtual span live objects vs live bytes, dan menandainya sebagai heuristic.

## 6. Thread Safety

MVP:

- Arena: **not thread-safe** by default; bisa dibungkus mutex oleh caller. Varian `hs_arena_tsafe` opsional.
- Slab: **not thread-safe** by default. Stretch: per-thread cache / mutex.

Keputusan ini eksplisit agar overhead sinkronisasi tidak mengaburkan konsep dasar. Interceptor `LD_PRELOAD` tetap harus thread-safe karena target app bisa multithread.

## 7. Error Handling

- `alloc` return `NULL` saat out of memory / capacity exhausted.
- `free(NULL)` adalah no-op (konsisten dengan libc).
- Debug mode: assert ptr berada dalam chunk arena/slab, detect double free via bitmap/canary (stretch).
- Semua fungsi stats menerima pointer output dan mengisi nol bila handle NULL.

## 8. Testing Strategy

- Unit test: alloc/free count, peak, alignment, reset behavior.
- Property test sederhana: random alloc/free sequence pada slab, tidak ada overlap.
- Fragmentation test: alokasi dengan size class rounding menghasilkan internal frag terukur.
- Stress test: banyak alokasi kecil untuk melihat chunk growth.

## 9. Batasan MVP

- Arena tidak mendukung free individual.
- Slab single size class per instance (bukan general-purpose malloc).
- Tidak ada coalescing antar size class.
- Tidak ada NUMA awareness.
- Tidak ada `mmap` large object threshold seperti allocator produksi.
