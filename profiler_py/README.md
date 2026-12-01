# Python Profiler Fallback

Implementasi ini ada agar HeapScope tetap bisa dianalisis di environment tanpa Rust/Cargo.

## Commands

```bash
python3 profiler_py/cli.py analyze trace.jsonl --out report/
python3 profiler_py/cli.py summary trace.jsonl
python3 profiler_py/cli.py diff before.jsonl after.jsonl --out diff/
```

Output kompatibel dengan MVP: `summary.json`, `callsites.csv`, `flamegraph.svg`, `timeline.html`, `leaks.json`.

Keterbatasan: symbolization masih raw address; gunakan profiler Rust + addr2line/maps untuk resolusi simbol yang lebih kaya.