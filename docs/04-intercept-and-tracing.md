# 04 — Intercept & Tracing

## 1. Tujuan

Mode interceptor memungkinkan HeapScope memprofil aplikasi C/C++ **tanpa recompile** (selama alokasi melalui dynamic symbols yang di-hook). Mekanismenya adalah `LD_PRELOAD` pada Linux.

## 2. LD_PRELOAD Primer

Dynamic linker (`ld-linux.so`) menyelesaikan simbol shared library. Dengan `LD_PRELOAD`, library kita dimuat lebih dulu, sehingga simbol `malloc/free/...` milik kita dipakai oleh proses.

```bash
LD_PRELOAD=./libheap_intercept.so HEAPSCOPE_OUT=trace.jsonl ./target_app
```

Keterbatasan penting:

- Hanya berlaku untuk **dynamically linked** executables/libraries.
- Tidak menangkap alokasi yang di-resolve statis atau memanggil `mmap` langsung tanpa melalui libc hook.
- `LD_PRELOAD` diabaikan pada setuid/setgid binaries (keamanan Linux) — ini benar dan didokumentasikan.

## 3. Simbol yang Di-hook

### MVP

| Simbol | Catatan |
|---|---|
| `malloc(size_t)` | Hook utama |
| `free(void*)` | Hook utama; `free(NULL)` tetap aman |
| `calloc(size_t, size_t)` | Perlu hati-hati saat init (dlsym bisa memanggil calloc) |
| `realloc(void*, size_t)` | Catat old_ptr, new_ptr, size |

### Opsional

| Simbol | Alasan |
|---|---|
| `posix_memalign`, `aligned_alloc`, `memalign` | Alignment-aware allocation |
| `mmap/munmap` | Melihat large allocation / allocator backend |
| `operator new/delete` | Biasanya turun ke malloc; hook opsional untuk C++ detail |
| `brk/sbrk` | Jarang diperlukan, noisy |

## 4. Resolusi Simbol Asli

Gunakan `dlsym(RTLD_NEXT, "malloc")` untuk mendapatkan alamat fungsi asli berikutnya di chain.

```c
static void *(*real_malloc)(size_t);
static void (*real_free)(void*);

static void hs_init(void) {
    real_malloc = dlsym(RTLD_NEXT, "malloc");
    real_free   = dlsym(RTLD_NEXT, "free");
    // ...
}
```

Inisialisasi harus **thread-safe dan reentrancy-safe**. Gunakan `pthread_once` atau atomic init flag + mutex, tapi hati-hati karena mutex/alloc bisa saling bergantung saat early startup.

## 5. Reentrancy & Bootstrap Problem

Masalah klasik: saat kita log event, kode logging mungkin memanggil `malloc`. Jika hook memanggil logging yang memanggil `malloc`, terjadi rekursi tak hingga.

### Strategi

1. **Thread-local guard**:
   ```c
   static _Thread_local int hs_in_hook = 0;
   void *malloc(size_t sz) {
       if (hs_in_hook) return real_malloc(sz);
       hs_in_hook = 1;
       void *p = real_malloc(sz);
       log_event(...);
       hs_in_hook = 0;
       return p;
   }
   ```
2. **Bootstrap allocator**: sebelum `real_malloc` siap, sediakan static buffer kecil untuk alokasi init (khusus `dlsym`/calloc bootstrap).
3. **No-allocation logging path**: trace writer menulis ke buffer preallocated dan `write()` syscall, bukan `fprintf` yang bisa allocate.
4. **Init order**: tangkap `calloc` karena beberapa `dlsym` implementation memanggil `calloc` saat resolving.

Contoh bootstrap:

```c
static unsigned char bootstrap_buf[64 * 1024];
static size_t bootstrap_off = 0;

void *malloc(size_t sz) {
    if (!real_malloc) return bootstrap_alloc(sz);
    ...
}
```

`bootstrap_alloc` hanya bump pointer; `free` untuk pointer di bootstrap buffer adalah no-op.

## 6. Stack Capture

Callsite adalah kunci analisis. Pilihan:

| Metode | Pros | Cons |
|---|---|---|
| `backtrace()` + `backtrace_symbols()` | Mudah | `backtrace_symbols` allocate; overhead; simbol bisa terbatas |
| `backtrace()` saja, simbolisasi offline | Tidak allocate string symbol saat runtime | Perlu resolve nanti |
| `__builtin_return_address(N)` | Sangat murah | Terbatas, fragile, tanpa full unwind |
| libunwind | Lebih baik untuk DWARF | Dependensi, kompleksitas |
| Frame pointer walking | Cepat | Butuh `-fno-omit-frame-pointer` |

**MVP**: `backtrace()` menyimpan alamat mentah (`void*[]`) ke buffer stack-allocated; tulis sebagai hex string/array integer ke trace. Symbolization dilakukan offline oleh profiler.

## 7. Trace Writer

### 7.1 Format

JSONL, satu event per baris. Field umum:

```json
{
  "type": "malloc",
  "ts_ns": 123456789,
  "tid": 9876,
  "ptr": "0x55aa...",
  "size": 128,
  "stack": ["0x7f..", "0x55.."]
}
```

### 7.2 Writer Design

MVP writer:

- Preallocated per-thread buffer (mis. 64KB).
- Format event dengan `snprintf`/custom integer formatter ke buffer.
- Flush dengan `write(fd, ...)` saat buffer penuh atau saat event penting.
- Mutex global untuk file descriptor, atau per-thread buffer + atomic append. MVP: global mutex sederhana; trace order antar thread diatur oleh timestamp.

### 7.3 Backpressure

Jika aplikasi mengalokasi sangat cepat, trace bisa membesar. Mitigasi:

- `HEAPSCOPE_SAMPLE=N` — record 1 dari N.
- `HEAPSCOPE_MIN_SIZE` — filter alokasi kecil.
- `HEAPSCOPE_STACK=0` — matikan stack capture.
- Ring buffer mode (stretch): drop oldest/newest dengan counter dropped events.

## 8. Event Schema Detail

### `meta`

```json
{"type":"meta","v":1,"pid":1,"ppid":0,"exe":"...","cmd":"...","ts_ns":0,"clock":"monotonic_raw","pagesize":4096}
```

### `malloc`

```json
{"type":"malloc","ts_ns":100,"tid":1,"ptr":"0x10","size":64,"align":0,"stack":["0x401234"]}
```

### `free`

```json
{"type":"free","ts_ns":120,"tid":1,"ptr":"0x10","stack":["0x401299"]}
```

`ptr=null` atau `0x0` untuk free NULL boleh dicatat sebagai no-op event opsional; MVP bisa mengabaikan.

### `realloc`

```json
{"type":"realloc","ts_ns":130,"tid":1,"old_ptr":"0x10","ptr":"0x20","size":128,"stack":["0x401300"]}
```

Semantik: jika `old_ptr != 0 && ptr != 0`, ini free+alloc logis. Jika `old_ptr == 0`, sama seperti malloc. Jika `size == 0`, perilaku implementation-defined; catat raw.

### `snapshot`

```json
{"type":"snapshot","ts_ns":999,"live_count":120,"live_bytes":8192,"peak_live_bytes":16384}
```

Snapshot periodik berguna untuk timeline tanpa memproses semua event.

## 9. Maps & Symbolization Hints

Untuk symbolization offline, simpan `/proc/self/maps` saat startup:

```text
55aa000000-55aa001000 r-xp 00000000 fd:01 123 /path/to/app
7f00000000-7f00002000 r-xp 00000000 fd:01 456 /usr/lib/libc.so.6
```

Profiler memakai ini untuk menghitung offset file: `file_offset = addr - mapping_start + mapping_file_offset`. Ini penting karena ASLR membuat alamat runtime berbeda tiap eksekusi.

## 10. Keamanan & Robustness

- **Signal safety**: hindari fungsi tidak async-signal-safe di path yang bisa dipanggil dari signal handler. MVP mendokumentasikan batasan; stretch pakai signal-safe writer.
- **Fork**: setelah `fork`, child punya FD sama; perlu `pthread_atfork` handler atau `O_CLOEXEC`/reopen strategy. MVP: dokumentasikan; tulis pid di setiap event.
- **Exec**: trace FD dengan `CLOEXEC` opsional tergantung kebutuhan.
- **Crash**: flush best-effort; JSONL memungkinkan recovery parsial.
- **PII/Secrets**: jangan catat isi memori, hanya metadata.

## 11. Batasan LD_PRELOAD Mode

- Tidak melihat alokasi internal yang tidak lewat simbol yang di-hook.
- Static binaries tidak didukung.
- Alokasi sebelum shim terpasang penuh bisa terlewat.
- Stack capture dapat mengubah timing/perilaku (observer effect).
- Beberapa runtime/custom allocator mungkin bypass libc.

Batasan ini menjadi motivasi stretch goal eBPF uprobes.
