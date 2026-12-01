# HeapScope Documentation

Dokumentasi ini disusun modular agar bisa dibaca berurutan atau per topik.

## Reading Order

1. [01-overview.md](01-overview.md) — Visi, scope, glossary, kriteria sukses.
2. [02-architecture.md](02-architecture.md) — Arsitektur komponen dan data flow.
3. [03-allocator-design.md](03-allocator-design.md) — Desain arena/slab, layout, fragmentasi, statistik.
4. [04-intercept-and-tracing.md](04-intercept-and-tracing.md) — LD_PRELOAD, reentrancy, trace format.
5. [05-profiler-and-reports.md](05-profiler-and-reports.md) — Flamegraph, timeline, leak suspects, diff.
6. [06-symbolization.md](06-symbolization.md) — DWARF/addr2line, maps, ASLR.
7. [07-benchmarks.md](07-benchmarks.md) — Metodologi benchmark dan pelaporan overhead.
8. [08-ebpf-roadmap.md](08-ebpf-roadmap.md) — Stretch goal eBPF uprobes.
9. [09-development-guide.md](09-development-guide.md) — Build, test, konvensi, workflow.

## Quick Map

| Butuh jawaban tentang... | Baca |
|---|---|
| Apa tujuan proyek? | 01 |
| Bagaimana komponen saling terhubung? | 02 |
| Bagaimana arena/slab bekerja? | 03 |
| Bagaimana malloc di-hook? | 04 |
| Apa arti flamegraph/leak suspect? | 05 |
| Kenapa alamat perlu maps? | 06 |
| Bagaimana mengukur overhead? | 07 |
| Bagaimana rencana eBPF? | 08 |
| Bagaimana build/test? | 09 |
