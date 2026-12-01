# HeapScope

**HeapScope** adalah proyek riset/engineering yang menggabungkan dua komponen utama:

1. **Custom Allocator** — allocator arena/slab sederhana yang *observable*, dengan statistik alokasi real-time.
2. **Heap Profiler** — tooling untuk mengintersep alokasi (`LD_PRELOAD`), merekam event, dan menghasilkan visualisasi serta laporan perilaku heap aplikasi native C/C++.

> Tujuan: memahami layout memory, fragmentation, ABI, overhead allocator, dan teknik profiling heap modern.

## Status Proyek

| Komponen | Status | Catatan |
|---|---|---|
| Dokumentasi arsitektur | ✅ | Modular di `docs/` |
| Arena allocator | ✅ MVP | `allocator/arena.c` |
| Slab allocator | ✅ MVP | `allocator/slab.c` |
| Statistik allocator | ✅ MVP | alloc/free count, peak, fragmentation |
| LD_PRELOAD interceptor | ✅ MVP | intercept malloc/free/calloc/realloc |
| Trace format (JSONL) | ✅ MVP | event stream + metadata |
| Flamegraph generator | ✅ MVP | folded stacks → SVG |
| Timeline generator | ✅ MVP | alokasi sepanjang waktu → HTML/SVG |
| Leak suspect report | ✅ MVP | heuristik alokasi hidup lama |
| Heap diff | ✅ MVP | bandingkan dua snapshot |
| Benchmark harness | ✅ MVP | bandingkan vs system malloc |
| eBPF uprobes | 🔲 Stretch | desain terdokumentasi, implementasi parsial/roadmap |
| DWARF symbolization penuh | 🔶 Dasar | addr2line integration |

## Struktur Repository

```
HeapScope/
├── README.md
├── docs/
│   ├── 01-overview.md              # Visi, scope, glossary
│   ├── 02-architecture.md          # Arsitektur sistem & data flow
│   ├── 03-allocator-design.md      # Desain arena/slab, layout, statistik
│   ├── 04-intercept-and-tracing.md # LD_PRELOAD, hook, trace format
│   ├── 05-profiler-and-reports.md  # Flamegraph, timeline, leak, diff
│   ├── 06-symbolization.md         # DWARF, addr2line, callstack
│   ├── 07-benchmarks.md            # Metodologi benchmark & overhead
│   ├── 08-ebpf-roadmap.md          # Stretch goal: eBPF uprobes
│   └── 09-development-guide.md     # Build, test, kontribusi
├── allocator/
│   ├── heap_alloc.h                # Public API allocator + stats
│   ├── arena.c                     # Arena allocator
│   ├── slab.c                      # Slab allocator
│   ├── stats.c                     # Statistik & fragmentasi
│   └── Makefile
├── intercept/
│   ├── heap_intercept.c            # LD_PRELOAD shim
│   ├── trace_writer.c              # JSONL trace writer
│   ├── trace_writer.h
│   └── Makefile
├── profiler/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs                 # CLI entrypoint
│       ├── trace.rs                # Trace parser
│       ├── flamegraph.rs           # Flamegraph generator
│       ├── timeline.rs             # Timeline generator
│       ├── leak.rs                 # Leak suspect analysis
│       ├── diff.rs                 # Heap snapshot diff
│       ├── symbolize.rs            # addr2line wrapper
│       └── report.rs               # Report aggregation
├── examples/
│   ├── workload_small.c
│   ├── workload_fragment.c
│   └── workload_leak.c
├── scripts/
│   ├── run_intercept.sh
│   └── benchmark.sh
└── tests/
    └── test_allocator.c
```

## Quick Start

### 1. Build allocator & interceptor

```bash
make -C allocator
make -C intercept
```

### 2. Jalankan target dengan interceptor

```bash
LD_PRELOAD=./intercept/libheap_intercept.so \
HEAPSCOPE_OUT=trace.jsonl \
./examples/workload_small
```

### 3. Analisis trace

```bash
cd profiler
cargo run -- analyze ../trace.jsonl --out report/
```

### 4. Bandingkan snapshot

```bash
cargo run -- diff before.jsonl after.jsonl --out diff-report/
```

## Konsep Kunci

- **Observability**: setiap alokasi punya metadata (size, timestamp, callsite/stack id).
- **Low friction**: mode `LD_PRELOAD` tidak perlu recompile target (untuk alokasi yang lewat dynamic linker).
- **Explainability**: output bukan hanya angka, tapi flamegraph, timeline, dan laporan suspect.
- **Measurement honesty**: benchmark selalu melaporkan overhead profiling itu sendiri.

## Deliverable Standout

- Perbandingan overhead vs `malloc` (glibc), `jemalloc`, `mimalloc` pada workload yang sama.
- Laporan fragmentasi: internal/external fragmentation, peak RSS vs heap usage.
- Leak suspect report berbasis lifetime + callsite dominance.

## Dokumentasi

Mulai dari [`docs/01-overview.md`](docs/01-overview.md) untuk membaca desain secara berurutan.

## Lisensi

TBD (disarankan MIT/Apache-2.0 untuk komponen kode; CC-BY untuk docs jika dipisah).
