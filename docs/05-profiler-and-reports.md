# 05 — Profiler & Reports

## 1. Tujuan Profiler

Profiler HeapScope mengubah trace event mentah menjadi **insight**. Fokusnya bukan sekadar jumlah alokasi, tetapi penjelasan: hotspot, lifetime, pertumbuhan, dan potensi leak.

## 2. CLI Design

```bash
heapscope analyze <trace.jsonl> --out report/ [--symbolize] [--maps maps.txt]
heapscope diff <before.jsonl> <after.jsonl> --out diff/
heapscope summary <trace.jsonl>
heapscope flamegraph <trace.jsonl> --out flame.svg
heapscope timeline <trace.jsonl> --out timeline.html
```

### Perintah MVP

- `analyze` — jalankan semua analisis standar.
- `diff` — bandingkan dua trace.
- `summary` — cetak ringkasan ke stdout/JSON.

## 3. Trace Parsing

Parser membaca JSONL secara streaming (`BufRead`) untuk menangani trace besar.

```rust
enum Event {
    Meta(MetaEvent),
    Malloc { ts_ns: u64, tid: u32, ptr: u64, size: u64, stack: Vec<u64> },
    Free { ts_ns: u64, tid: u32, ptr: u64, stack: Vec<u64> },
    Calloc { ts_ns: u64, tid: u32, ptr: u64, nmemb: u64, size: u64, stack: Vec<u64> },
    Realloc { ts_ns: u64, tid: u32, old_ptr: u64, ptr: u64, size: u64, stack: Vec<u64> },
    Snapshot(SnapshotEvent),
    Exit { ts_ns: u64 },
}
```

Robustness:

- Baris kosong diabaikan.
- Baris rusak di akhir file (crash) dilaporkan sebagai warning, bukan fatal.
- Pointer bisa berupa string hex `"0x..."` atau number; parser menerima keduanya.

## 4. State Reconstruction

Profiler membangun state dari event stream:

```text
live: HashMap<u64, LiveAlloc>

LiveAlloc {
  ptr, size, alloc_ts_ns, tid, stack_id/callsite_id
}
```

Aturan:

- `malloc/calloc` ptr != 0: insert `live[ptr]`.
- `free` ptr != 0: remove `live[ptr]`, hitung lifetime = `free_ts - alloc_ts`.
- `realloc`: treat as free(old_ptr) + malloc(ptr,size) jika keduanya ada; tangani kasus old_ptr==ptr (resize in place).

Metrik yang dihitung:

- `total_allocs`, `total_frees`, `total_bytes_alloc`
- `live_bytes`, `peak_live_bytes`, `peak_live_count`
- `alloc_rate` (bytes/s, ops/s) dari window waktu
- histogram ukuran alokasi
- histogram lifetime

## 5. Flamegraph

### 5.1 Apa yang Ditampilkan

Flamegraph heap biasa menampilkan stack yang menyebabkan alokasi. Ada beberapa mode:

- **alloc_count** — jumlah alokasi per stack.
- **alloc_bytes** — total bytes dialokasikan per stack.
- **live_bytes** — bytes masih hidup saat snapshot/end.

MVP: `alloc_bytes` dan `live_bytes`.

### 5.2 Format

Generate folded stacks:

```text
main;worker;parse_request;malloc 4096
main;worker;parse_request;malloc 8192
```

Lalu konversi ke SVG. Implementasi bisa:

- Menggunakan crate `inferno` (jika ditambahkan), atau
- Generator SVG sederhana internal (MVP, tanpa dependensi berat).

MVP: implementasi folded stack + SVG sederhana sendiri agar dependensi ringan dan edukatif.

### 5.3 Symbolization

Stack berisi alamat mentah. Sebelum flamegraph, resolve ke:

```text
module!function+0xNN (file:line)
```

Jika symbol tidak tersedia, gunakan `0xADDR` atau `module+offset`.

## 6. Timeline

Timeline menjawab "kapan memori naik/turun?"

### 6.1 Data Series

- `live_bytes` vs time
- `live_count` vs time
- `alloc_bytes/s` (rate)
- optional: per top callsite

### 6.2 Output

MVP: `timeline.html` self-contained (SVG/Canvas + JS kecil inline) atau SVG statis. Pilihan pragmatis: HTML statis dengan data JSON embedded dan grafik SVG sederhana.

Minimal fields:

- X: timestamp (ns/ms sejak start)
- Y: bytes/count
- Hover/legend: nilai pada titik

## 7. Leak Suspect Report

HeapScope tidak bisa membuktikan leak 100% tanpa semantic program. Maka output disebut **leak suspect**, bukan "leak pasti".

### 7.1 Heuristik

Alokasi dianggap suspect jika:

1. **Masih live di akhir trace** (`live_at_end == true`).
2. **Lifetime panjang**: hidup > X% durasi trace atau > ambang waktu.
3. **Callsite dominan**: callsite menyumbang proporsi besar dari live bytes.
4. **Growth pattern**: alokasi dari callsite sama terus naik antar snapshot window.

### 7.2 Scoring

```text
score = w1*live_bytes_ratio + w2*lifetime_ratio + w3*growth_ratio + w4*count_ratio
```

MVP sederhana:

- `HIGH`: live at end, lifetime > 80% trace, callsite live bytes > 10% peak.
- `MEDIUM`: live at end, lifetime > 50%.
- `LOW`: live at end, tapi kecil/baru.

### 7.3 Output

`leaks.json`:

```json
{
  "suspects": [
    {
      "rank": 1,
      "score": 0.92,
      "confidence": "HIGH",
      "live_bytes": 1048576,
      "live_count": 128,
      "callsite": "parse_config+0x42",
      "stack": ["..."],
      "reason": ["live at end", "lifetime 98% of trace", "12% of peak live bytes"]
    }
  ]
}
```

## 8. Heap Diff

Heap diff membandingkan dua trace/snapshot: **before** vs **after** workload.

### 8.1 Use Case

- Sebelum/sesudah request batch.
- Sebelum/sesudah membuka/menutup fitur.
- Mendeteksi pertumbuhan memori yang tidak kembali.

### 8.2 Metode

1. Parse kedua trace.
2. Ambil state live allocations di akhir trace (atau snapshot tertentu).
3. Bandingkan per callsite:
   - `delta_live_bytes = after.live_bytes - before.live_bytes`
   - `delta_live_count`
4. Tampilkan top growers dan top shrinkers.

### 8.3 Output

`diff/summary.json` dan `diff/growth.csv`:

| callsite | before_bytes | after_bytes | delta_bytes | delta_count |
|---|---:|---:|---:|---:|
| `cache_put` | 102400 | 524288 | +421888 | +120 |

## 9. Summary Report

`summary.json` harus memuat:

```json
{
  "trace": "trace.jsonl",
  "duration_ns": 123456,
  "total_allocs": 1000,
  "total_frees": 980,
  "total_alloc_bytes": 1048576,
  "peak_live_bytes": 262144,
  "peak_live_count": 300,
  "live_at_end_bytes": 8192,
  "live_at_end_count": 20,
  "top_callsites_by_bytes": [],
  "top_callsites_by_live_bytes": [],
  "size_histogram": {},
  "lifetime_histogram": {}
}
```

## 10. Visual Design Principles

- **Self-contained**: report HTML/SVG bisa dibuka tanpa server.
- **Explainable**: setiap grafik punya label unit (bytes, ms, count).
- **Raw + aggregated**: sediakan CSV/JSON untuk analisis lanjutan.
- **Honest**: jika data stack tidak ada, flamegraph menampilkan "stack capture disabled".
