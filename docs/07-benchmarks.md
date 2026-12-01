# 07 — Benchmarks

## 1. Tujuan Benchmark

Benchmark HeapScope harus menjawab dua hal:

1. **Overhead profiler**: berapa biaya tambahan `LD_PRELOAD` interceptor + tracing?
2. **Perilaku allocator**: bagaimana arena/slab/custom vs system malloc/jemalloc/mimalloc dalam throughput, latency, dan fragmentasi?

Hasil benchmark harus **jujur dan reproducible**.

## 2. Prinsip Metodologi

- **Same workload, same machine, same build flags**.
- Laporkan environment: CPU, RAM, OS, kernel, glibc, compiler version.
- Jalankan N iterasi, laporkan median + p95 + stddev.
- Warmup run sebelum pengukuran.
- Pisahkan overhead tracing dari overhead allocator.
- Catat bahwa `LD_PRELOAD` dapat mengubah perilaku cache/timing.

## 3. Workloads

### 3.1 `small_allocs`

Banyak alokasi kecil (16-256 bytes), hidup pendek. Menguji throughput alloc/free.

### 3.2 `mixed_lifetime`

Alokasi kecil/menengah dengan lifetime campuran. Menguji fragmentasi dan free-list behavior.

### 3.3 `burst_peak`

Burst alokasi besar, lalu free sebagian. Menguji peak usage dan RSS behavior.

### 3.4 `fragmentation`

Pola alokasi yang sengaja memicu external fragmentation: alloc banyak object, free selang-seling, alloc object lebih besar.

### 3.5 `realistic_sim`

Simulasi sederhana request/response: tiap "request" alloc beberapa object, proses, lalu free.

## 4. Matriks Perbandingan

| Konfigurasi | Deskripsi |
|---|---|
| `baseline` | Program tanpa LD_PRELOAD |
| `heapscope-no-stack` | Interceptor aktif, stack capture off |
| `heapscope-stack16` | Interceptor aktif, stack depth 16 |
| `system-malloc` | glibc malloc default |
| `jemalloc` | `LD_PRELOAD=libjemalloc.so` (jika ada) |
| `mimalloc` | `LD_PRELOAD=libmimalloc.so` (jika ada) |

> Catatan: membandingkan interceptor HeapScope dengan jemalloc/mimalloc bukan apples-to-apples; HeapScope interceptor *membungkus* allocator, bukan menggantinya. Laporan harus memisahkan "profiling overhead" dari "allocator replacement performance".

## 5. Metrik

| Metrik | Unit | Cara ukur |
|---|---|---|
| Wall time | ms | `/usr/bin/time -p` atau clock di harness |
| CPU time | ms | `time` / `getrusage` |
| Throughput | ops/s | alokasi+free / waktu |
| Peak RSS | KB | `ru_maxrss` |
| Peak live bytes | bytes | dari HeapScope trace/stats |
| Heap utilization | % | live_bytes / mapped_bytes |
| Internal fragmentation | % | definisi dari docs 03 |
| Trace size | MB | ukuran file JSONL |
| Overhead | % | `(t_profiled - t_baseline) / t_baseline * 100` |

## 6. Harness

`scripts/benchmark.sh` menjalankan semua workload x konfigurasi.

Output: `bench/results.csv` dan `bench/report.md`.

Contoh format CSV:

```csv
workload,config,run,wall_ms,cpu_ms,peak_rss_kb,peak_live_bytes,trace_mb
small_allocs,baseline,1,120,118,10240,,
small_allocs,heapscope-stack16,1,210,205,18432,524288,12.4
```

## 7. Pelaporan

Laporan benchmark harus menyertakan:

1. **Environment table**.
2. **Raw results** (CSV).
3. **Summary table** dengan median/p95.
4. **Grafik** (opsional, bisa ASCII/table dulu).
5. **Interpretasi**: kenapa overhead muncul, kapan acceptable.
6. **Caveats**: observer effect, stack unwinding, IO trace.

## 8. Expected Findings (Hipotesis)

Hipotesis yang wajar untuk divalidasi:

- `HEAPSCOPE_STACK=0` punya overhead jauh lebih rendah daripada stack depth 16.
- Stack capture mendominasi overhead pada alokasi kecil/frequent.
- JSONL trace dapat besar; sampling/min-size efektif mengurangi.
- Arena sangat cepat untuk alloc burst tapi buruk untuk free individual.
- Slab efisien untuk fixed-size objects dengan internal fragmentation terkontrol.

Jangan klaim angka sebelum benchmark dijalankan. Laporan harus menandai hasil aktual vs hipotesis.

## 9. Reproduksi

```bash
# build
make -C allocator
make -C intercept
(cd profiler && cargo build --release)

# run benchmarks
./scripts/benchmark.sh --runs 5 --out bench/

# generate report
./profiler/target/release/heapscope analyze bench/trace.jsonl --out bench/report/
```
