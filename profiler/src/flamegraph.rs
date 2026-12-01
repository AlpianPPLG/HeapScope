use crate::report::Analysis;
use crate::symbolize::Symbolizer;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn write_flamegraph(a: &Analysis, sym: &Symbolizer, path: &Path) -> Result<(), String> {
    let mut folded: BTreeMap<String, u64> = BTreeMap::new();
    for cs in a.callsites.values() {
        let mut frames = sym.symbolize_stack(&cs.stack);
        if frames.is_empty() { frames.push("<unknown>".to_string()); }
        let key = frames.join(";");
        *folded.entry(key).or_insert(0) += cs.alloc_bytes;
    }
    let svg = render_svg(&folded, "HeapScope Alloc Bytes Flamegraph");
    let f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(f);
    w.write_all(svg.as_bytes()).map_err(|e| e.to_string())
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn render_svg(folded: &BTreeMap<String, u64>, title: &str) -> String {
    let width = 1200.0f64;
    let row_h = 18.0f64;
    let pad = 10.0f64;
    let mut root: Node = Node::default();
    let mut total: u64 = 0;
    for (k, v) in folded {
        total += *v;
        let frames: Vec<&str> = k.split(';').collect();
        root.insert(&frames, *v);
    }
    let depth = root.depth();
    let height = pad * 2.0 + 40.0 + (depth.max(1) as f64) * row_h;
    let mut out = String::new();
    out.push_str(&format!("<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' viewBox='0 0 {width} {height}'>\n"));
    out.push_str("<style>text{font-family:monospace;font-size:10px;fill:#111} .f:hover{opacity:0.8}</style>\n");
    out.push_str(&format!("<rect x='0' y='0' width='{width}' height='{height}' fill='#fff'/>\n"));
    out.push_str(&format!("<text x='{pad}' y='20' font-size='14'>{}</text>\n", esc(title)));
    out.push_str(&format!("<text x='{pad}' y='34' font-size='10'>total alloc bytes: {total}</text>\n"));
    if total > 0 {
        let y_base = height - pad - row_h;
        root.render(&mut out, pad, y_base, width - pad * 2.0, row_h, total as f64, 0);
    } else {
        out.push_str(&format!("<text x='{pad}' y='60'>No allocation data</text>\n"));
    }
    out.push_str("</svg>\n");
    out
}

#[derive(Default)]
struct Node {
    value: u64,
    children: BTreeMap<String, Node>,
}

impl Node {
    fn insert(&mut self, frames: &[&str], value: u64) {
        self.value += value;
        if let Some((head, tail)) = frames.split_first() {
            self.children.entry((*head).to_string()).or_default().insert(tail, value);
        }
    }
    fn depth(&self) -> usize {
        if self.children.is_empty() { 1 } else { 1 + self.children.values().map(|c| c.depth()).max().unwrap_or(0) }
    }
    fn render(&self, out: &mut String, x: f64, y: f64, w: f64, row_h: f64, total: f64, level: usize) {
        let mut cur_x = x;
        for (name, child) in &self.children {
            let cw = (child.value as f64 / total) * w;
            if cw < 0.5 { cur_x += cw; continue; }
            let cy = y - (level as f64) * row_h;
            let color = color_for(name);
            out.push_str(&format!(
                "<g class='f'><title>{} ({} bytes)</title><rect x='{:.2}' y='{:.2}' width='{:.2}' height='{:.2}' fill='{}' stroke='#fff'/>\n",
                esc(name), child.value, cur_x, cy, cw.max(0.0), (row_h - 1.0).max(0.0), color
            ));
            if cw > 40.0 {
                let label = truncate(name, ((cw / 6.5) as usize).max(1));
                out.push_str(&format!("<text x='{:.2}' y='{:.2}'>{}</text>\n", cur_x + 2.0, cy + 12.0, esc(&label)));
            }
            out.push_str("</g>\n");
            child.render(out, cur_x, y, w, row_h, total, level + 1);
            cur_x += cw;
        }
    }
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n.saturating_sub(1)).collect::<String>() + "…" }
}

fn color_for(name: &str) -> String {
    let mut h: u32 = 2166136261;
    for b in name.as_bytes() { h ^= *b as u32; h = h.wrapping_mul(16777619); }
    let r = 200 + (h % 40) as u8;
    let g = 120 + ((h >> 8) % 90) as u8;
    let b = 80 + ((h >> 16) % 60) as u8;
    format!("rgb({r},{g},{b})")
}