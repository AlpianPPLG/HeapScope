# 09 — Development Guide

## 1. Prasyarat

### Wajib (MVP)

- Linux x86_64 (target utama)
- GCC atau Clang (`gcc >= 10` disarankan)
- GNU Make
- Rust toolchain (`cargo`, `rustc >= 1.75` disarankan)
- `addr2line` (biasanya dari binutils)

### Opsional

- `jemalloc`, `mimalloc` untuk benchmark perbandingan
- `clang`, `llvm` untuk eksperimen
- `libbpf-dev`, `bpftool`, kernel BTF untuk eBPF stretch
- `valgrind` untuk memvalidasi allocator/profiler sendiri

## 2. Build

```bash
# dari root repo
make -C allocator
make -C intercept
(cd profiler && cargo build)
```

Build release:

```bash
make -C allocator CFLAGS="-O2 -DNDEBUG"
make -C intercept CFLAGS="-O2 -DNDEBUG"
(cd profiler && cargo build --release)
```

## 3. Menjalankan Contoh

```bash
# build contoh
make -C examples

# jalankan dengan interceptor
LD_PRELOAD=./intercept/libheap_intercept.so \
HEAPSCOPE_OUT=/tmp/heapscope.trace.jsonl \
HEAPSCOPE_STACK=1 \
HEAPSCOPE_STACK_DEPTH=16 \
./examples/workload_small

# analisis
(cd profiler && cargo run -- analyze /tmp/heapscope.trace.jsonl --out /tmp/heapscope-report)
```

## 4. Struktur Kode

### Allocator (`allocator/`)

- `heap_alloc.h` — API & struct. Jangan expose internal layout di header publik kecuali perlu.
- `arena.c` — implementasi arena.
- `slab.c` — implementasi slab.
- `stats.c` — helper statistik/formatting.

### Interceptor (`intercept/`)

- `heap_intercept.c` — hook malloc/free/calloc/realloc.
- `trace_writer.c/h` — buffered JSONL writer.

### Profiler (`profiler/src/`)

- `main.rs` — CLI parsing dan dispatch.
- `trace.rs` — event model dan parser.
- `flamegraph.rs` — folded stacks + SVG.
- `timeline.rs` — timeline report.
- `leak.rs` — leak suspect heuristics.
- `diff.rs` — snapshot diff.
- `symbolize.rs` — addr2line wrapper.
- `report.rs` — summary aggregation.

## 5. Konvensi Kode

### C

- C11, `-Wall -Wextra -Wpedantic`.
- Prefix fungsi publik dengan `hs_`.
- Gunakan `size_t` untuk ukuran, `uint64_t` untuk counter/stats.
- Cek return value `mmap`, `write`, `dlsym`.
- Hindari alokasi di hot path interceptor selain yang tak terhindarkan.

### Rust

- `cargo fmt` dan `cargo clippy`.
- Error handling dengan `Result`, pesan error kontekstual.
- Hindari unwrap pada input trace; trace bisa corrupt/partial.

## 6. Testing

### Allocator tests

```bash
make -C allocator test
./allocator/test_allocator
```

Yang diuji:

- arena alloc mengembalikan pointer aligned.
- arena reset membuat offset kembali.
- slab alloc/free tidak overlap.
- stats: alloc/free count, live bytes, peak.

### Interceptor smoke test

```bash
make -C intercept
LD_PRELOAD=./intercept/libheap_intercept.so HEAPSCOPE_OUT=/tmp/t.jsonl /bin/ls >/dev/null
test -s /tmp/t.jsonl
```

### Profiler tests

```bash
cd profiler
cargo test
```

## 7. Debugging

- Gunakan `HEAPSCOPE_SYNC=1` untuk flush agresif saat debug crash.
- `strace -e write` untuk melihat trace writer.
- `gdb --args env LD_PRELOAD=... ./app` — hati-hati reentrancy.
- `LD_DEBUG=libs` untuk debug dynamic linker.

## 8. Menambah Event Baru

1. Tambah struct event di interceptor.
2. Tulis JSONL field di `trace_writer`.
3. Tambah variant di `profiler/src/trace.rs`.
4. Update aggregator/report.
5. Tambah test parser.

## 9. Menambah Report Baru

1. Buat modul `profiler/src/<report>.rs`.
2. Terima `&AnalysisState` atau event stream.
3. Tulis output ke `report/`.
4. Daftarkan di `main.rs` subcommand/analyze pipeline.
5. Dokumentasikan format output di `docs/05-profiler-and-reports.md`.

## 10. Checklist PR/Perubahan

- [ ] Build bersih tanpa warning penting.
- [ ] Test lulus.
- [ ] Dokumentasi diperbarui jika perilaku/format berubah.
- [ ] Benchmark dijalankan jika perubahan menyentuh hot path.
- [ ] Tidak ada logging/alokasi tak sengaja di interceptor hot path.
