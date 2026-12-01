# 02 — Arsitektur

## 1. High-Level Architecture

```mermaid
flowchart LR
    subgraph Target[Target Process]
        App[C/C++ App]
        Shim[libheap_intercept.so\nLD_PRELOAD]
        RTLD[libc malloc/free/...]
        App -->|calls malloc/free| Shim
        Shim -->|dlsym RTLD_NEXT| RTLD
    end

    Shim -->|JSONL events| Trace[(trace.jsonl)]
    Shim -->|optional| Sym[(maps/symbol hints)]

    subgraph Profiler[HeapScope Profiler CLI - Rust]
        Parse[Trace Parser]
        Agg[Aggregator]
        FG[Flamegraph]
        TL[Timeline]
        Leak[Leak Suspect]
        Diff[Heap Diff]
        Symz[Symbolizer\naddr2line]
        Parse --> Agg
        Agg --> FG
        Agg --> TL
        Agg --> Leak
        Agg --> Diff
        Parse --> Symz
        Symz --> FG
        Symz --> Leak
    end

    Trace --> Parse
    FG --> Out[(report/)]
    TL --> Out
    Leak --> Out
    Diff --> Out
```

## 2. Komponen dan Tanggung Jawab

### 2.1 Custom Allocator (`allocator/`)

Allocator adalah **komponen edukatif dan observable**. Ia dapat digunakan:

- Sebagai library standalone untuk eksperimen/test.
- Sebagai backend internal eksperimen (opsional) untuk membandingkan perilaku arena/slab.

Modul:

- `heap_alloc.h` — API publik, struct stats, konfigurasi.
- `arena.c` — bump allocator dengan region.
- `slab.c` — fixed-size slab allocator untuk size class.
- `stats.c` — perhitungan statistik dan fragmentasi.

### 2.2 Intercept Shim (`intercept/`)

Shared library yang dimuat via `LD_PRELOAD`. Tanggung jawab:

- Intercept `malloc`, `free`, `calloc`, `realloc`, `posix_memalign` (opsional).
- Resolve simbol asli via `dlsym(RTLD_NEXT, ...)`.
- Catat event ke trace JSONL.
- Tangani reentrancy (alokasi dari dalam logging jangan memicu logging lagi).
- Konfigurasi via environment variable.

### 2.3 Profiler CLI (`profiler/`)

Binary Rust yang membaca trace dan menghasilkan report:

- `analyze` — buat flamegraph, timeline, summary, leak suspects.
- `diff` — bandingkan dua trace/snapshot.
- `symbolize` — resolve address ke symbol (opsional, bisa saat analyze).

## 3. Data Flow

### 3.1 Runtime Trace Flow

1. User menjalankan: `LD_PRELOAD=... HEAPSCOPE_OUT=trace.jsonl ./app`.
2. Dynamic linker memuat shim sebelum libc resolution normal untuk simbol yang di-hook.
3. App memanggil `malloc(size)`.
4. Shim:
   - cek reentrancy guard;
   - ambil timestamp;
   - panggil real `malloc`;
   - kumpulkan metadata (ptr, size, stack/callsite);
   - tulis event JSONL;
   - return ptr ke app.
5. Saat `free(ptr)`, shim mencatat event free dan memanggil real `free`.

### 3.2 Offline Analysis Flow

1. Profiler membaca JSONL secara streaming.
2. Parser membangun state: live allocations map `ptr -> alloc info`.
3. Aggregator menghitung:
   - total alloc/free, live bytes, peak bytes;
   - per-callsite bytes/count;
   - lifetime distribution;
   - fragmentation estimate (berdasarkan data yang tersedia).
4. Generator report menulis `report/summary.json`, `flamegraph.svg`, `timeline.html`, `leaks.json`.

## 4. Trace Event Model

Format: **JSON Lines**. Satu event per baris. Alasan: streamable, mudah di-append, tahan crash sebagian (baris terakhir bisa rusak tapi baris sebelumnya masih valid).

### Event Types

| Event | Kapan | Field utama |
|---|---|---|
| `meta` | Awal trace | version, pid, exe, cmdline, time, pagesize, clock |
| `malloc` | Setelah malloc sukses/gagal | ptr, size, tid, ts_ns, stack |
| `free` | Saat free dipanggil | ptr, tid, ts_ns, stack |
| `calloc` | Setelah calloc | ptr, nmemb, size, tid, ts_ns, stack |
| `realloc` | Setelah realloc | old_ptr, ptr, size, tid, ts_ns, stack |
| `mmap` | Opsional | ptr, len, prot, flags |
| `munmap` | Opsional | ptr, len |
| `snapshot` | Opsional periodik | live_bytes, live_count, peak_bytes |
| `exit` | Saat proses keluar | reason, ts_ns |

Contoh:

```json
{"type":"meta","v":1,"pid":1234,"exe":"/tmp/app","ts_ns":1710000000000}
{"type":"malloc","ts_ns":1710000000123,"tid":1234,"ptr":"0x55aabbcc","size":128,"stack":["0x7f...","0x55..."]}
{"type":"free","ts_ns":1710000000456,"tid":1234,"ptr":"0x55aabbcc","stack":["0x7f..."]}
```

## 5. Concurrency Model

### Interceptor

- **Reentrancy guard**: `__thread bool in_hook` / `_Thread_local`. Jika hook memanggil fungsi yang mengalokasi (mis. `backtrace`, formatting), event tidak direkam ulang.
- **Thread safety**: trace writer memakai mutex ringan atau lock-free ring buffer + background flush thread. MVP: mutex + buffered `write`.
- **Timestamp**: `CLOCK_MONOTONIC_RAW` via `clock_gettime`.
- **Stack capture**: `backtrace()` atau `__builtin_return_address` (terbatas) / unwinder ringan. MVP: `backtrace()` dengan depth terbatas.

### Profiler

- Offline, single-process. Bisa parallel parse per file chunk di masa depan; MVP single-threaded streaming.

## 6. Configuration (Environment Variables)

| Var | Default | Deskripsi |
|---|---|---|
| `HEAPSCOPE_OUT` | `heapscope.trace.jsonl` | Path output trace |
| `HEAPSCOPE_STACK` | `1` | `1` capture stack, `0` disable |
| `HEAPSCOPE_STACK_DEPTH` | `16` | Max frame depth |
| `HEAPSCOPE_SAMPLE` | `1` | Record 1 dari N alokasi (sampling) |
| `HEAPSCOPE_MIN_SIZE` | `0` | Hanya catat alokasi >= size |
| `HEAPSCOPE_SYNC` | `0` | `1` fsync/flush agresif (lebih aman, lebih lambat) |
| `HEAPSCOPE_MAPS` | `1` | Tulis `/proc/self/maps` snapshot ke file samping |

## 7. Directory/Artifact Layout

Saat profiling dijalankan:

```
report/
├── summary.json          # metrik utama
├── flamegraph.svg        # alloc flamegraph
├── timeline.html         # timeline interaktif sederhana
├── leaks.json            # leak suspects
├── callsites.csv         # agregasi per callsite
└── meta.json             # trace metadata
```

## 8. Design Tradeoffs

| Keputusan | Pilihan | Alasan | Tradeoff |
|---|---|---|---|
| Trace format | JSONL | Mudah debug, streamable | Lebih besar dari protobuf/binary |
| Stack capture MVP | `backtrace()` | Mudah, tersedia di glibc | Bisa memicu alokasi/overhead; kurang akurat di optimized code |
| Profiler bahasa | Rust | Aman, cepat, ergonomis untuk CLI/data processing | Build toolchain tambahan |
| Allocator impl | C | Dekat dengan ABI/libc, mudah di-`LD_PRELOAD` | Perlu disiplin memory safety manual |
| Symbolization | Offline `addr2line` | Simpel, tidak menambah overhead runtime | Butuh binary dengan simbol/debug info |

## 9. Extensibility

Arsitektur disiapkan untuk ekstensi:

- **Backend trace**: JSONL sekarang, bisa tambah protobuf/binary writer.
- **Event source**: `LD_PRELOAD` sekarang, eBPF uprobes nanti menghasilkan event model yang sama.
- **Report sink**: file lokal sekarang, bisa diekspor ke pprof/Perfetto format.
- **Allocator backend**: arena/slab dapat diuji dengan workload yang sama lewat harness.
