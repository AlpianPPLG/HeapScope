# 01 — Overview

## 1. Visi

HeapScope adalah platform kecil untuk **memahami perilaku heap aplikasi native** dari dua sisi:

1. **Allocator yang observable** — allocator arena/slab sederhana yang mengekspos statistik internal (alloc/free, peak usage, fragmentation), sehingga perilaku memory bisa diamati langsung.
2. **Profiler heap** — alat yang mengintersep event alokasi dari aplikasi C/C++ (tanpa modifikasi kode, via `LD_PRELOAD`) dan menghasilkan laporan yang bisa menjawab: *siapa mengalokasi, seberapa besar, kapan, berapa lama hidup, dan di mana fragmentasi muncul?*

Proyek ini bukan pengganti `jemalloc`/`mimalloc` produksi. Fokusnya adalah **pemahaman mekanisme** dan **tooling yang menjelaskan**.

## 2. Problem Statement

Bug dan masalah performa terkait heap sering sulit dijelaskan hanya dari "program pakai RAM banyak". Pertanyaan nyata yang ingin dijawab:

- Callsite mana yang mendominasi alokasi?
- Apakah memori naik karena leak, peak workload, atau fragmentation?
- Berapa overhead allocator tertentu pada workload tertentu?
- Apakah memory benar-benar kembali ke sistem atau hanya ditahan allocator?
- Bagaimana bentuk timeline alokasi selama request/job berjalan?

HeapScope menjawab ini dengan **event tracing + statistik + visualisasi**.

## 3. Goals

### MVP Goals

- **Custom allocator**: arena dan slab kecil dengan API sederhana.
- **Statistik**: alloc/free count, live bytes, peak bytes, fragmentation metrics.
- **Interception**: `LD_PRELOAD` shim untuk `malloc/free/calloc/realloc`.
- **Trace output**: JSON Lines (JSONL) event stream yang mudah diproses.
- **Profiler CLI**: parse trace, hasilkan flamegraph, timeline, leak suspects, heap diff.
- **Benchmark**: harness perbandingan overhead vs system malloc (dan opsional jemalloc/mimalloc bila terpasang).

### Stretch Goals

- **eBPF uprobes**: profiling low-overhead, attach ke proses berjalan tanpa `LD_PRELOAD`.
- **DWARF symbolization kaya**: inline frames, source file:line, demangling C++.
- **Leak suspect report lanjutan**: scoring berbasis lifetime, size, callsite dominance, growth pattern.
- **Heap diff**: bandingkan snapshot sebelum/sesudah workload, termasuk delta per callsite.

### Non-Goals (MVP)

- Allocator produksi general-purpose yang thread-safe penuh dan secepat jemalloc.
- Full replacement untuk Valgrind/ASan/Heaptrack.
- Mendukung semua platform; target awal: Linux x86_64, ELF, glibc/dynamic linking.
- Menangkap alokasi yang tidak melewati simbol libc yang di-hook (mis. mmap manual internal tertentu) — kecuali ditambah instrumentasi khusus.

## 4. Komponen

| Komponen | Bahasa | Lokasi | Peran |
|---|---|---|---|
| Allocator | C | `allocator/` | Arena/slab, statistik, API observable |
| Intercept shim | C | `intercept/` | `LD_PRELOAD` hook malloc/free/calloc/realloc, tulis trace |
| Profiler CLI | Rust | `profiler/` | Parse trace, analisis, generate report |
| Examples | C | `examples/` | Workload untuk demo & benchmark |
| Scripts | Bash | `scripts/` | Run interceptor, benchmark automation |

## 5. Target Pengguna

- Mahasiswa/engineer yang ingin belajar memory allocator & profiling.
- Developer native yang ingin insight cepat perilaku heap.
- Reviewer portofolio teknis: menilai pemahaman sistem, ABI, tooling, dan measurement.

## 6. Glossary

| Istilah | Definisi |
|---|---|
| **Arena** | Region memory besar; alokasi dilakukan dengan bump pointer; free biasanya massal (reset/destroy). |
| **Slab** | Allocator untuk object size class tetap; blok dibagi slot fixed-size. |
| **Fragmentasi internal** | Ruang terbuang di dalam blok yang dialokasikan karena padding/size class rounding. |
| **Fragmentasi eksternal** | Ruang bebas total cukup, tapi tidak contiguous untuk alokasi tertentu. |
| **Live bytes** | Total bytes yang masih dialokasikan (belum free). |
| **Peak bytes** | Nilai maksimum live bytes sepanjang eksekusi. |
| **Callsite** | Lokasi kode pemanggil alokasi; diwakili stack trace/instruction pointer. |
| **LD_PRELOAD** | Mekanisme dynamic linker Linux untuk memuat shared library lebih dulu, memungkinkan override simbol. |
| **Uprobe** | Probe eBPF pada user-space function/symbol. |
| **DWARF** | Format debug info untuk memetakan alamat ke fungsi/source line. |
| **JSONL** | JSON Lines; satu objek JSON per baris, cocok untuk event stream. |

## 7. Prinsip Desain

1. **Observable by default** — allocator dan interceptor selalu bisa menghasilkan statistik/trace.
2. **Separation of concerns** — hot path alokasi mencatat event minimal; analisis berat dilakukan offline di profiler CLI.
3. **Honest measurement** — overhead profiling dilaporkan; mode tanpa stack capture tersedia.
4. **Portable format** — trace JSONL sederhana, bisa diproses tool lain.
5. **Progressive depth** — MVP mudah dijalankan, stretch goal (eBPF/DWARF penuh) menambah kedalaman.

## 8. Risiko & Mitigasi

| Risiko | Dampak | Mitigasi |
|---|---|---|
| `LD_PRELOAD` meng-hook fungsi yang dipanggil saat init | Deadlock/rekursi | Reentrancy guard (thread-local), lazy init, gunakan `dlsym(RTLD_NEXT, ...)` |
| Stack unwinding mahal | Overhead tinggi | Mode sampling, configurable stack depth, opsi tanpa stack |
| Symbolization lambat/tidak akurat | Report sulit dibaca | Cache symbolization, fallback ke raw address, opsi `addr2line` offline |
| Alokasi dari static-linked binary tidak ter-hook | Data tidak lengkap | Dokumentasikan batasan; stretch: eBPF uprobes / binary patching |
| Fragmentasi sulit didefinisikan universal | Metrik menyesatkan | Laporkan definisi metrik eksplisit; pisahkan internal vs eksternal |

## 9. Kriteria Keberhasilan

Proyek dianggap sukses jika:

- Bisa menjalankan contoh C/C++ dengan `LD_PRELOAD` dan menghasilkan trace.
- Trace bisa diubah menjadi flamegraph dan timeline yang bermakna.
- Allocator custom memiliki statistik yang bisa diverifikasi dengan test.
- Ada laporan benchmark yang membandingkan overhead dan perilaku memori secara jujur.
- Dokumentasi menjelaskan desain, tradeoff, dan batasan dengan jelas.
