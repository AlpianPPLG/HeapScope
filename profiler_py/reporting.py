from __future__ import annotations

import csv
import json
from pathlib import Path
from heapscope import Analysis


def summary_dict(a: Analysis) -> dict:
    dur = max(0, a.last_ts_ns - a.first_ts_ns)
    top = sorted(a.callsites.values(), key=lambda x: x.alloc_bytes, reverse=True)[:20]
    return {
        "exe": a.exe,
        "pid": a.pid,
        "duration_ns": dur,
        "total_allocs": a.total_allocs,
        "total_frees": a.total_frees,
        "total_alloc_bytes": a.total_alloc_bytes,
        "total_free_bytes": a.total_free_bytes,
        "peak_live_bytes": a.peak_live_bytes,
        "peak_live_count": a.peak_live_count,
        "live_at_end_bytes": a.live_bytes,
        "live_at_end_count": a.live_count,
        "size_histogram": dict(a.size_histogram),
        "top_callsites_by_alloc_bytes": [
            {
                "frame": hex(cs.stack[0]) if cs.stack else "0x0",
                "alloc_bytes": cs.alloc_bytes,
                "alloc_count": cs.alloc_count,
                "live_bytes": cs.live_bytes,
                "live_count": cs.live_count,
            }
            for cs in top
        ],
    }


def write_summary(a: Analysis, path: Path) -> None:
    path.write_text(json.dumps(summary_dict(a), indent=2), encoding="utf-8")


def write_callsites_csv(a: Analysis, path: Path) -> None:
    rows = sorted(a.callsites.values(), key=lambda x: x.alloc_bytes, reverse=True)
    with path.open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["frame", "alloc_count", "free_count", "alloc_bytes", "free_bytes", "live_count", "live_bytes"])
        for cs in rows:
            frame = hex(cs.stack[0]) if cs.stack else "0x0"
            w.writerow([frame, cs.alloc_count, cs.free_count, cs.alloc_bytes, cs.free_bytes, cs.live_count, cs.live_bytes])


def print_summary(a: Analysis) -> None:
    d = summary_dict(a)
    print("HeapScope Summary")
    for k in ["exe", "pid", "duration_ns", "total_allocs", "total_frees", "total_alloc_bytes", "total_free_bytes", "peak_live_bytes", "peak_live_count", "live_at_end_bytes", "live_at_end_count"]:
        print(f"{k}: {d[k]}")


def write_flamegraph(a: Analysis, path: Path) -> None:
    folded: dict[str, int] = {}
    for cs in a.callsites.values():
        stack = [hex(x) for x in reversed(cs.stack)] if cs.stack else ["<no-stack>"]
        key = ";".join(stack)
        folded[key] = folded.get(key, 0) + cs.alloc_bytes
    total = sum(folded.values())
    width, row_h, pad = 1200, 18, 10
    # build simple tree
    class Node:
        __slots__ = ("value", "children")
        def __init__(self):
            self.value = 0
            self.children = {}
        def insert(self, frames, val):
            self.value += val
            if frames:
                self.children.setdefault(frames[0], Node()).insert(frames[1:], val)
        def depth(self):
            return 1 if not self.children else 1 + max(c.depth() for c in self.children.values())
        def render(self, out, x, y, w, total, level):
            cur_x = x
            for name, child in self.children.items():
                cw = (child.value / total) * w if total else 0
                if cw < 0.5:
                    cur_x += cw
                    continue
                cy = y - level * row_h
                color = color_for(name)
                label = name if len(name) <= int(cw / 6.5) else name[: max(1, int(cw / 6.5) - 1)] + "…"
                out.append(f"<g class='f'><title>{esc(name)} ({child.value} bytes)</title><rect x='{cur_x:.2f}' y='{cy:.2f}' width='{cw:.2f}' height='{row_h-1}' fill='{color}' stroke='#fff'/>")
                if cw > 40:
                    out.append(f"<text x='{cur_x+2:.2f}' y='{cy+12:.2f}'>{esc(label)}</text>")
                out.append("</g>")
                child.render(out, cur_x, y, w, total, level + 1)
                cur_x += cw

    def esc(s: str) -> str:
        return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")
    def color_for(name: str) -> str:
        h = 2166136261
        for b in name.encode():
            h ^= b
            h = (h * 16777619) & 0xFFFFFFFF
        r = 200 + (h % 40)
        g = 120 + ((h >> 8) % 90)
        b = 80 + ((h >> 16) % 60)
        return f"rgb({r},{g},{b})"

    root = Node()
    for k, v in folded.items():
        root.insert(k.split(";"), v)
    depth = root.depth() if folded else 1
    height = pad * 2 + 40 + depth * row_h
    out = [f"<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' viewBox='0 0 {width} {height}'>",
           "<style>text{font-family:monospace;font-size:10px;fill:#111}.f:hover{opacity:.8}</style>",
           f"<rect x='0' y='0' width='{width}' height='{height}' fill='#fff'/>",
           f"<text x='{pad}' y='20' font-size='14'>HeapScope Alloc Bytes Flamegraph</text>",
           f"<text x='{pad}' y='34' font-size='10'>total alloc bytes: {total}</text>"]
    if total:
        root.render(out, pad, height - pad - row_h, width - pad * 2, total, 0)
    else:
        out.append(f"<text x='{pad}' y='60'>No allocation data</text>")
    out.append("</svg>")
    path.write_text("\n".join(out), encoding="utf-8")


def write_timeline(a: Analysis, path: Path) -> None:
    pts = a.timeline or [(0, 0, 0)]
    start = pts[0][0]
    end = pts[-1][0]
    dur = max(1, end - start)
    max_bytes = max(1, max(p[1] for p in pts))
    width, height, pad_l, pad_r, pad_t, pad_b = 1000, 360, 70, 20, 30, 40
    gw, gh = width - pad_l - pad_r, height - pad_t - pad_b
    poly = []
    for ts, b, _ in pts:
        x = pad_l + ((ts - start) / dur) * gw
        y = pad_t + gh - (b / max_bytes) * gh
        poly.append(f"{x:.2f},{y:.2f}")
    poly_s = " ".join(poly)
    area = f"{pad_l},{pad_t+gh} {poly_s} {pad_l+gw},{pad_t+gh}"
    html_doc = f"""<!doctype html><html><head><meta charset='utf-8'><title>HeapScope Timeline</title>
<style>body{{font-family:system-ui,Arial,sans-serif;margin:24px;background:#fafafa;color:#111}} .card{{background:#fff;border:1px solid #ddd;padding:16px;border-radius:8px;max-width:1100px}} .meta{{color:#444;font-size:14px;margin-bottom:12px}}</style></head>
<body><div class='card'><h2>HeapScope Allocation Timeline</h2>
<div class='meta'>duration: {dur/1e6:.3f} ms | peak live bytes: {a.peak_live_bytes} | live at end: {a.live_bytes} bytes</div>
<svg width='{width}' height='{height}' viewBox='0 0 {width} {height}' xmlns='http://www.w3.org/2000/svg'>
<rect x='0' y='0' width='100%' height='100%' fill='white'/>
<text x='{pad_l}' y='18' font-size='12'>Live bytes over time</text>
<line x1='{pad_l}' y1='{pad_t}' x2='{pad_l}' y2='{pad_t+gh}' stroke='#333'/>
<line x1='{pad_l}' y1='{pad_t+gh}' x2='{pad_l+gw}' y2='{pad_t+gh}' stroke='#333'/>
<text x='10' y='{pad_t+8}' font-size='11'>{max_bytes}</text>
<text x='10' y='{pad_t+gh}' font-size='11'>0</text>
<text x='{pad_l}' y='{height-10}' font-size='11'>0 ms</text>
<text x='{pad_l+gw-60}' y='{height-10}' font-size='11'>{dur/1e6:.3f} ms</text>
<polygon fill='rgba(217,72,15,0.12)' stroke='none' points='{area}'/>
<polyline fill='none' stroke='#d9480f' stroke-width='2' points='{poly_s}'/>
</svg><p class='meta'>Timeline reconstructed from alloc/free/realloc events.</p></div></body></html>"""
    path.write_text(html_doc, encoding="utf-8")


def write_leaks(a: Analysis, path: Path) -> None:
    duration = max(1, a.last_ts_ns - a.first_ts_ns)
    suspects = []
    for alloc in a.ended_live:
        lifetime = max(0, a.last_ts_ns - alloc.alloc_ts_ns)
        lifetime_ratio = lifetime / duration
        bytes_ratio = (alloc.size / a.peak_live_bytes) if a.peak_live_bytes else 0.0
        score = 0.2
        reasons = ["live at end"]
        if lifetime_ratio >= 0.8:
            score += 0.5; reasons.append("lifetime >= 80% of trace")
        elif lifetime_ratio >= 0.5:
            score += 0.3; reasons.append("lifetime >= 50% of trace")
        if bytes_ratio >= 0.10:
            score += 0.2; reasons.append("single alloc >= 10% of peak")
        conf = "HIGH" if score >= 0.8 else "MEDIUM" if score >= 0.5 else "LOW"
        suspects.append({
            "score": round(score, 3), "confidence": conf, "ptr": hex(alloc.ptr), "size": alloc.size,
            "alloc_ts_ns": alloc.alloc_ts_ns, "lifetime_ns": lifetime,
            "stack": [hex(x) for x in reversed(alloc.stack)] if alloc.stack else ["<no-stack>"],
            "reasons": reasons,
        })
    suspects.sort(key=lambda x: (x["score"], x["size"]), reverse=True)
    path.write_text(json.dumps({"live_at_end_count": len(a.ended_live), "suspects": suspects[:100]}, indent=2), encoding="utf-8")


def write_diff(before: Analysis, after: Analysis, out_dir: Path) -> None:
    before_map = {(cs.stack[0] if cs.stack else 0): (cs.live_bytes, cs.live_count) for cs in before.callsites.values()}
    after_map = {(cs.stack[0] if cs.stack else 0): (cs.live_bytes, cs.live_count) for cs in after.callsites.values()}
    keys = set(before_map) | set(after_map)
    rows = []
    for k in keys:
        b = before_map.get(k, (0, 0))
        a = after_map.get(k, (0, 0))
        db = a[0] - b[0]
        dc = a[1] - b[1]
        if db or dc:
            rows.append((k, b[0], a[0], db, b[1], a[1], dc))
    rows.sort(key=lambda r: abs(r[3]), reverse=True)
    (out_dir / "summary.json").write_text(json.dumps({
        "before_live_bytes": before.live_bytes, "after_live_bytes": after.live_bytes,
        "delta_live_bytes": after.live_bytes - before.live_bytes,
        "before_live_count": before.live_count, "after_live_count": after.live_count,
        "delta_live_count": after.live_count - before.live_count,
        "changed_callsites": len(rows),
    }, indent=2), encoding="utf-8")
    with (out_dir / "growth.csv").open("w", newline="", encoding="utf-8") as f:
        w = csv.writer(f)
        w.writerow(["frame", "before_live_bytes", "after_live_bytes", "delta_live_bytes", "before_live_count", "after_live_count", "delta_live_count"])
        for r in rows:
            w.writerow([hex(r[0]), *r[1:]])
