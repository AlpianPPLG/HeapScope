use crate::report::Analysis;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn write_timeline(a: &Analysis, path: &Path) -> Result<(), String> {
    let f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(f);
    let mut points: Vec<(u64, u64, u64)> = a.timeline.iter().map(|p| (p.ts_ns, p.live_bytes, p.live_count)).collect();
    if points.is_empty() {
        points.push((0, 0, 0));
    }
    let start = points.first().map(|p| p.0).unwrap_or(0);
    let end = points.last().map(|p| p.0).unwrap_or(start);
    let max_bytes = points.iter().map(|p| p.1).max().unwrap_or(1).max(1);
    let width = 1000.0f64;
    let height = 360.0f64;
    let pad_l = 70.0f64;
    let pad_r = 20.0f64;
    let pad_t = 30.0f64;
    let pad_b = 40.0f64;
    let gw = width - pad_l - pad_r;
    let gh = height - pad_t - pad_b;
    let dur = (end.saturating_sub(start)).max(1) as f64;

    let mut poly = String::new();
    for (i, (ts, bytes, _)) in points.iter().enumerate() {
        let x = pad_l + (((*ts - start) as f64 / dur) * gw);
        let y = pad_t + gh - ((*bytes as f64 / max_bytes as f64) * gh);
        if i > 0 { poly.push(' '); }
        poly.push_str(&format!("{x:.2},{y:.2}"));
    }

    let mut html = String::new();
    html.push_str("<!doctype html><html><head><meta charset='utf-8'><title>HeapScope Timeline</title>");
    html.push_str("<style>body{font-family:system-ui,Arial,sans-serif;margin:24px;background:#fafafa;color:#111} .card{background:#fff;border:1px solid #ddd;padding:16px;border-radius:8px;max-width:1100px} .meta{color:#444;font-size:14px;margin-bottom:12px}</style>");
    html.push_str("</head><body><div class='card'><h2>HeapScope Allocation Timeline</h2>");
    html.push_str(&format!("<div class='meta'>duration: {:.3} ms | peak live bytes: {} | live at end: {} bytes</div>",
        dur / 1_000_000.0, a.peak_live_bytes, a.live_bytes));
    html.push_str(&format!("<svg width='{width}' height='{height}' viewBox='0 0 {width} {height}' xmlns='http://www.w3.org/2000/svg'>"));
    html.push_str("<rect x='0' y='0' width='100%' height='100%' fill='white'/>");
    html.push_str(&format!("<text x='{pad_l}' y='18' font-size='12'>Live bytes over time</text>"));
    // axes
    html.push_str(&format!("<line x1='{pad_l}' y1='{pad_t}' x2='{pad_l}' y2='{:.2}' stroke='#333'/>", pad_t + gh));
    html.push_str(&format!("<line x1='{pad_l}' y1='{:.2}' x2='{:.2}' y2='{:.2}' stroke='#333'/>", pad_t + gh, pad_l + gw, pad_t + gh));
    // labels
    html.push_str(&format!("<text x='10' y='{:.2}' font-size='11'>{}</text>", pad_t + 8.0, max_bytes));
    html.push_str(&format!("<text x='10' y='{:.2}' font-size='11'>0</text>", pad_t + gh));
    html.push_str(&format!("<text x='{pad_l}' y='{:.2}' font-size='11'>0 ms</text>", height - 10.0));
    html.push_str(&format!("<text x='{:.2}' y='{:.2}' font-size='11'>{:.3} ms</text>", pad_l + gw - 60.0, height - 10.0, dur / 1_000_000.0));
    // grid
    for i in 1..5 {
        let y = pad_t + gh * (i as f64 / 5.0);
        html.push_str(&format!("<line x1='{pad_l}' y1='{y:.2}' x2='{:.2}' y2='{y:.2}' stroke='#eee'/>", pad_l + gw));
    }
    // polyline
    html.push_str(&format!("<polyline fill='none' stroke='#d9480f' stroke-width='2' points='{poly}'/>"));
    // area
    let mut area = format!("{pad_l},{:.2} {poly} {:.2},{:.2}", pad_t + gh, pad_l + gw, pad_t + gh);
    let _ = &mut area;
    html.push_str(&format!("<polygon fill='rgba(217,72,15,0.12)' stroke='none' points='{}'/>", area));
    html.push_str("</svg>");
    html.push_str("<p class='meta'>Timeline is reconstructed from alloc/free/realloc events. Spikes indicate bursts or retained allocations.</p>");
    html.push_str("</div></body></html>");

    w.write_all(html.as_bytes()).map_err(|e| e.to_string())
}