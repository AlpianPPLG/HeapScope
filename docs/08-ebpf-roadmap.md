# 08 — eBPF Roadmap (Stretch Goal)

## 1. Mengapa eBPF?

Mode `LD_PRELOAD` punya batasan: perlu set environment sebelum proses start, tidak bekerja untuk static binary, dan bisa bentrok dengan mekanisme preload lain. eBPF uprobes menawarkan alternatif:

- Attach ke proses yang **sudah berjalan**.
- Tidak perlu modifikasi binary/launch command.
- Overhead bisa rendah jika event difilter di kernel.
- Bisa mengamati simbol user-space (`malloc` di libc) via uprobes.

## 2. Konsep Uprobe

Uprobe menempelkan probe pada instruksi di user-space executable/library. Saat fungsi dipanggil, eBPF handler berjalan di kernel context.

```text
Target process calls malloc()
        │
        ▼
uprobe/malloc_enter  (BPF prog) -> capture size, tid, ts, stack
        │
        ▼
uretprobe/malloc_return (BPF prog) -> capture return ptr
        │
        ▼
BPF ring buffer / perf buffer -> userspace profiler
```

## 3. Arsitektur yang Diusulkan

```mermaid
flowchart LR
    subgraph Kernel
        UP[uprobe: malloc enter]
        UR[uretprobe: malloc return]
        FP[uprobe: free enter]
        MAPS[BPF maps\nhash ptr->info]
        RB[Ring Buffer]
        UP --> MAPS
        UR --> MAPS
        UR --> RB
        FP --> RB
    end
    subgraph UserSpace
        Loader[libbpf loader\nheapscope-ebpf]
        Agg[Aggregator]
        Out[JSONL/events]
        Loader --> Agg --> Out
    end
    RB --> Loader
```

## 4. Event yang Ditangkap

| Probe | Data |
|---|---|
| `uprobe/malloc` | size, tid, timestamp, user stack id |
| `uretprobe/malloc` | return ptr, correlate with enter |
| `uprobe/free` | ptr, tid, timestamp |
| `uprobe/calloc` | nmemb, size |
| `uretprobe/calloc` | ptr |
| `uprobe/realloc` | old_ptr, size |
| `uretprobe/realloc` | new_ptr |

Korelasi enter/return: simpan `size` di BPF hash map keyed by `tid` saat enter, baca saat return.

## 5. Stack Capture

eBPF menyediakan `bpf_get_stackid()` untuk user stack. Keuntungan: stack diambil di kernel, lebih murah dan tidak memicu alokasi user-space.

Perlu:

- `BPF_MAP_TYPE_STACK_TRACE` untuk menyimpan stack traces.
- Symbolization tetap dilakukan di user-space/offline.

## 6. Tantangan

| Tantangan | Penjelasan | Mitigasi |
|---|---|---|
| Kernel/BTF requirements | Butuh kernel modern + BTF untuk CO-RE | Dokumentasikan requirement; fallback ke LD_PRELOAD |
| Uretprobe overhead/bugs | Uretprobe memakai trampoline; bisa bermasalah di beberapa kernel | Uji kernel target; opsi uprobes only + manual return tracking |
| Privilege | eBPF biasanya butuh CAP_BPF/CAP_PERFMON/root | Jalankan sebagai root atau dengan capabilities |
| Inlined/optimized allocators | Simbol bisa inlined/LTO | Attach ke libc symbol, bukan app symbol |
| Tail-call / custom allocators | App bisa pakai allocator sendiri | Attach ke multiple symbols |
| Event volume | High alloc rate = banyak event | Kernel-side sampling, ring buffer sizing, filter by size |

## 7. Tooling Stack

- **libbpf + CO-RE**: portability antar kernel.
- **bpftool**: generate vmlinux.h / skeleton.
- **C untuk BPF program**, Rust/C untuk userspace loader.
- **Aya** (Rust eBPF) alternatif menarik, tapi menambah kompleksitas build.

MVP stretch: implementasi kecil dengan `libbpf` C loader yang menulis JSONL kompatibel dengan profiler HeapScope.

## 8. Deliverable Stretch

1. `ebpf/heapscope.bpf.c` — uprobe/uretprobe programs.
2. `ebpf/loader.c` — attach, read ring buffer, tulis JSONL.
3. Dokumentasi requirement kernel/capabilities.
4. Benchmark overhead eBPF vs LD_PRELOAD.

## 9. Non-Goal Stretch

- Tidak menggantikan mode LD_PRELOAD; keduanya co-exist.
- Tidak menjamin support kernel lama.
- Tidak menangkap semua allocator custom tanpa konfigurasi simbol tambahan.
