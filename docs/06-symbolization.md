# 06 — Symbolization

## 1. Masalah

Trace runtime menyimpan alamat mentah seperti `0x55aabbcc1234`. Alamat ini tidak bermakna bagi manusia. Symbolization memetakan alamat ke:

- nama fungsi (`parse_request`)
- offset dalam fungsi (`+0x42`)
- file sumber dan baris (`server.c:128`) bila debug info tersedia
- nama binary/shared object (`/usr/lib/libfoo.so`)

## 2. Sumber Informasi

| Sumber | Kegunaan | Ketersediaan |
|---|---|---|
| ELF symbol table (`.symtab`) | Nama fungsi | Sering di-strip pada release binary |
| `.dynsym` | Simbol dinamis | Biasanya ada untuk exported/dynamic symbols |
| DWARF (`.debug_*`) | Fungsi, inline, source line | Perlu debug info (`-g`) |
| `/proc/<pid>/maps` | Pemetaan alamat runtime ke file | Harus ditangkap saat profiling |
| Build ID (`.note.gnu.build-id`) | Identifikasi binary tepat | Berguna untuk symbol lookup eksternal |

## 3. Alur Symbolization

```text
runtime addr (0x7f12345678)
    │
    ├─ cari mapping di /proc/pid/maps snapshot
    │    -> /usr/lib/libfoo.so @ [0x7f12345000 - 0x7f12347000), file_offset_base=0x1000
    │
    ├─ hitung file offset
    │    file_off = addr - map_start + map_file_offset_base
    │
    ├─ resolve dengan addr2line/libdw
    │    addr2line -f -p -e /usr/lib/libfoo.so 0x...
    │
    └─ hasil: libfoo.so!process_item+0x18 (foo.c:42)
```

## 4. ASLR dan Mapping

ASLR mengacak base address. Karena itu trace harus menyertakan maps snapshot. Tanpa maps, alamat runtime tidak bisa dipetakan ke offset file secara andal.

HeapScope interceptor menulis `trace.jsonl.maps` atau event `maps` saat startup:

```json
{"type":"maps","ts_ns":...,"entries":[
  {"start":"0x55aa000","end":"0x55ab000","perm":"r-xp","offset":"0x1000","path":"/path/app"}
]}
```

MVP bisa cukup menyimpan file maps mentah di samping trace.

## 5. Strategi Implementasi

### 5.1 MVP: `addr2line` subprocess

Profiler Rust memanggil `addr2line`:

```bash
addr2line -f -p -e /path/to/bin 0xOFFSET
```

Keuntungan: sederhana, tidak perlu binding DWARF kompleks. Kekurangan: proses spawning overhead; perlu batching.

Optimasi:

- Kelompokkan alamat per binary.
- Cache hasil `addr -> symbol`.
- Panggil `addr2line` dengan banyak alamat sekaligus.

### 5.2 Stretch: `libdw` / gimli

Gunakan library DWARF (Rust: `addr2line` crate + `gimli`) untuk symbolization in-process. Lebih cepat, bisa inline frames, tidak bergantung binary eksternal.

## 6. Output Symbol

```rust
struct SymbolizedFrame {
    raw_addr: u64,
    module: Option<String>,
    function: Option<String>,
    offset: Option<u64>,
    file: Option<String>,
    line: Option<u32>,
    inlined: Vec<InlineFrame>, // stretch
}
```

Format display:

```text
app`worker_loop+0x3c (src/worker.c:88)
libc.so.6`__libc_start_main+0xf3
0x7fff12345678  # fallback
```

## 7. C++ Demangling

C++ symbol mangled (`_ZN...`). Profiler harus demangle:

- Rust: crate `rustc-demangle`/`cpp_demangle` (opsional).
- MVP: shell out ke `c++filt` atau gunakan `addr2line -C`.

## 8. Caching

Symbolization bisa mahal. Cache dua level:

1. **Per-trace cache**: `HashMap<(module, offset), SymbolizedFrame>`.
2. **Disk cache opsional**: `~/.cache/heapscope/symbols/<build-id>.json`.

MVP cukup in-memory cache.

## 9. Kegagalan Symbolization

Symbolization bisa gagal karena:

- Binary di-strip tanpa debug info.
- File binary tidak ditemukan di path yang sama.
- Maps tidak ditangkap.
- Alamat JIT/unknown mapping.

Perilaku: fallback ke `module+offset` atau raw hex. Jangan gagalkan seluruh analisis.

## 10. Rekomendasi Build Target

Untuk pengalaman terbaik, compile target dengan:

```bash
gcc -g -fno-omit-frame-pointer -O2 app.c -o app
```

- `-g`: DWARF info.
- `-fno-omit-frame-pointer`: stack unwinding lebih andal.
- `-O2` tetap boleh; tradeoff antara realisme performa dan kualitas stack.
