use crate::report::Analysis;
use crate::symbolize::Symbolizer;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn write_leaks(a: &Analysis, sym: &Symbolizer, path: &Path) -> Result<(), String> {
    let duration = a.last_ts_ns.saturating_sub(a.first_ts_ns).max(1);
    let mut suspects: Vec<Suspect> = Vec::new();

    for alloc in &a.ended_live {
        let lifetime = a.last_ts_ns.saturating_sub(alloc.alloc_ts_ns);
        let lifetime_ratio = lifetime as f64 / duration as f64;
        let bytes_ratio = if a.peak_live_bytes > 0 { alloc.size as f64 / a.peak_live_bytes as f64 } else { 0.0 };
        let mut score = 0.0;
        let mut reasons = Vec::new();
        if lifetime_ratio >= 0.8 { score += 0.5; reasons.push("lifetime >= 80% of trace".to_string()); }
        else if lifetime_ratio >= 0.5 { score += 0.3; reasons.push("lifetime >= 50% of trace".to_string()); }
        if bytes_ratio >= 0.10 { score += 0.2; reasons.push("single alloc >= 10% of peak".to_string()); }
        score += 0.2; // live at end
        reasons.push("live at end".to_string());

        let confidence = if score >= 0.8 { "HIGH" } else if score >= 0.5 { "MEDIUM" } else { "LOW" };
        suspects.push(Suspect {
            score,
            confidence: confidence.to_string(),
            ptr: alloc.ptr,
            size: alloc.size,
            alloc_ts_ns: alloc.alloc_ts_ns,
            lifetime_ns: lifetime,
            stack: sym.symbolize_stack(&alloc.stack),
            reasons,
        });
    }

    suspects.sort_by(|x, y| y.score.partial_cmp(&x.score).unwrap_or(std::cmp::Ordering::Equal).then(y.size.cmp(&x.size)));
    suspects.truncate(100);

    let f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(f);
    writeln!(w, "{{").map_err(|e| e.to_string())?;
    writeln!(w, "  \"live_at_end_count\": {},", a.ended_live.len()).map_err(|e| e.to_string())?;
    writeln!(w, "  \"suspects\": [").map_err(|e| e.to_string())?;
    for (i, s) in suspects.iter().enumerate() {
        let comma = if i + 1 < suspects.len() { "," } else { "" };
        writeln!(w, "    {{").map_err(|e| e.to_string())?;
        writeln!(w, "      \"rank\": {},", i + 1).map_err(|e| e.to_string())?;
        writeln!(w, "      \"score\": {:.3},", s.score).map_err(|e| e.to_string())?;
        writeln!(w, "      \"confidence\": \"{}\",", s.confidence).map_err(|e| e.to_string())?;
        writeln!(w, "      \"ptr\": \"0x{:x}\",", s.ptr).map_err(|e| e.to_string())?;
        writeln!(w, "      \"size\": {},", s.size).map_err(|e| e.to_string())?;
        writeln!(w, "      \"alloc_ts_ns\": {},", s.alloc_ts_ns).map_err(|e| e.to_string())?;
        writeln!(w, "      \"lifetime_ns\": {},", s.lifetime_ns).map_err(|e| e.to_string())?;
        writeln!(w, "      \"stack\": [").map_err(|e| e.to_string())?;
        for (j, fr) in s.stack.iter().enumerate() {
            let c = if j + 1 < s.stack.len() { "," } else { "" };
            writeln!(w, "        \"{}\"{}", json_escape(fr), c).map_err(|e| e.to_string())?;
        }
        writeln!(w, "      ],").map_err(|e| e.to_string())?;
        writeln!(w, "      \"reasons\": [").map_err(|e| e.to_string())?;
        for (j, r) in s.reasons.iter().enumerate() {
            let c = if j + 1 < s.reasons.len() { "," } else { "" };
            writeln!(w, "        \"{}\"{}", json_escape(r), c).map_err(|e| e.to_string())?;
        }
        writeln!(w, "      ]").map_err(|e| e.to_string())?;
        writeln!(w, "    }}{}", comma).map_err(|e| e.to_string())?;
    }
    writeln!(w, "  ]").map_err(|e| e.to_string())?;
    writeln!(w, "}}").map_err(|e| e.to_string())?;
    Ok(())
}

struct Suspect {
    score: f64,
    confidence: String,
    ptr: u64,
    size: u64,
    alloc_ts_ns: u64,
    lifetime_ns: u64,
    stack: Vec<String>,
    reasons: Vec<String>,
}

fn json_escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if c.is_control() => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}