use crate::trace::Event;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct LiveAlloc {
    pub ptr: u64,
    pub size: u64,
    pub alloc_ts_ns: u64,
    pub tid: u64,
    pub stack: Vec<u64>,
}

#[derive(Debug, Clone, Default)]
pub struct CallsiteStat {
    pub alloc_count: u64,
    pub free_count: u64,
    pub alloc_bytes: u64,
    pub free_bytes: u64,
    pub live_count: u64,
    pub live_bytes: u64,
    pub stack: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct TimePoint {
    pub ts_ns: u64,
    pub live_bytes: u64,
    pub live_count: u64,
}

#[derive(Debug, Default)]
pub struct Analysis {
    pub exe: String,
    pub pid: u64,
    pub first_ts_ns: u64,
    pub last_ts_ns: u64,
    pub total_allocs: u64,
    pub total_frees: u64,
    pub total_alloc_bytes: u64,
    pub total_free_bytes: u64,
    pub live_bytes: u64,
    pub live_count: u64,
    pub peak_live_bytes: u64,
    pub peak_live_count: u64,
    pub live: BTreeMap<u64, LiveAlloc>,
    pub callsites: BTreeMap<u64, CallsiteStat>, // keyed by top frame
    pub timeline: Vec<TimePoint>,
    pub size_histogram: BTreeMap<String, u64>,
    pub ended_live: Vec<LiveAlloc>,
}

fn size_bucket(size: u64) -> String {
    match size {
        0..=16 => "0-16".to_string(),
        17..=64 => "17-64".to_string(),
        65..=256 => "65-256".to_string(),
        257..=1024 => "257-1K".to_string(),
        1025..=4096 => "1K-4K".to_string(),
        4097..=16384 => "4K-16K".to_string(),
        16385..=65536 => "16K-64K".to_string(),
        _ => ">64K".to_string(),
    }
}

fn callsite_key(stack: &[u64]) -> u64 {
    *stack.first().unwrap_or(&0)
}

fn update_peak(a: &mut Analysis) {
    if a.live_bytes > a.peak_live_bytes {
        a.peak_live_bytes = a.live_bytes;
    }
    if a.live_count > a.peak_live_count {
        a.peak_live_count = a.live_count;
    }
}

fn record_timeline(a: &mut Analysis, ts_ns: u64) {
    a.timeline.push(TimePoint {
        ts_ns,
        live_bytes: a.live_bytes,
        live_count: a.live_count,
    });
}

fn record_alloc(a: &mut Analysis, ts_ns: u64, tid: u64, ptr: u64, size: u64, stack: Vec<u64>) {
    if a.first_ts_ns == 0 || ts_ns < a.first_ts_ns { a.first_ts_ns = ts_ns; }
    if ts_ns > a.last_ts_ns { a.last_ts_ns = ts_ns; }
    if ptr == 0 { return; }
    a.total_allocs += 1;
    a.total_alloc_bytes += size;
    a.live_bytes += size;
    a.live_count += 1;
    *a.size_histogram.entry(size_bucket(size)).or_insert(0) += 1;

    let key = callsite_key(&stack);
    let cs = a.callsites.entry(key).or_insert_with(|| CallsiteStat { stack: stack.clone(), ..Default::default() });
    cs.alloc_count += 1;
    cs.alloc_bytes += size;
    cs.live_count += 1;
    cs.live_bytes += size;

    a.live.insert(ptr, LiveAlloc { ptr, size, alloc_ts_ns: ts_ns, tid, stack });
    update_peak(a);
    record_timeline(a, ts_ns);
}

fn record_free(a: &mut Analysis, ts_ns: u64, ptr: u64) {
    if a.first_ts_ns == 0 || ts_ns < a.first_ts_ns { a.first_ts_ns = ts_ns; }
    if ts_ns > a.last_ts_ns { a.last_ts_ns = ts_ns; }
    if ptr == 0 { return; }
    a.total_frees += 1;
    if let Some(old) = a.live.remove(&ptr) {
        a.total_free_bytes += old.size;
        a.live_bytes = a.live_bytes.saturating_sub(old.size);
        a.live_count = a.live_count.saturating_sub(1);
        let key = callsite_key(&old.stack);
        if let Some(cs) = a.callsites.get_mut(&key) {
            cs.free_count += 1;
            cs.free_bytes += old.size;
            cs.live_count = cs.live_count.saturating_sub(1);
            cs.live_bytes = cs.live_bytes.saturating_sub(old.size);
        }
    }
    record_timeline(a, ts_ns);
}

pub fn analyze(events: &[Event]) -> Analysis {
    let mut a = Analysis::default();
    for ev in events {
        match ev {
            Event::Meta { pid, exe } => { a.pid = *pid; a.exe = exe.clone(); }
            Event::Malloc { ts_ns, tid, ptr, size, stack } => record_alloc(&mut a, *ts_ns, *tid, *ptr, *size, stack.clone()),
            Event::Calloc { ts_ns, tid, ptr, nmemb, size, stack } => record_alloc(&mut a, *ts_ns, *tid, *ptr, nmemb.saturating_mul(*size), stack.clone()),
            Event::Free { ts_ns, ptr, .. } => record_free(&mut a, *ts_ns, *ptr),
            Event::Realloc { ts_ns, tid, old_ptr, ptr, size, stack } => {
                if *old_ptr != 0 { record_free(&mut a, *ts_ns, *old_ptr); }
                if *ptr != 0 { record_alloc(&mut a, *ts_ns, *tid, *ptr, *size, stack.clone()); }
            }
            Event::Exit { ts_ns } => {
                if a.first_ts_ns == 0 || *ts_ns < a.first_ts_ns { a.first_ts_ns = *ts_ns; }
                if *ts_ns > a.last_ts_ns { a.last_ts_ns = *ts_ns; }
            }
            Event::Unknown => {}
        }
    }
    a.ended_live = a.live.values().cloned().collect();
    a
}

pub fn summary_text(a: &Analysis) -> String {
    let dur = a.last_ts_ns.saturating_sub(a.first_ts_ns);
    format!(
        "HeapScope Summary\nexe: {}\npid: {}\nduration_ns: {}\ntotal_allocs: {}\ntotal_frees: {}\ntotal_alloc_bytes: {}\ntotal_free_bytes: {}\npeak_live_bytes: {}\npeak_live_count: {}\nlive_at_end_bytes: {}\nlive_at_end_count: {}\n",
        a.exe, a.pid, dur, a.total_allocs, a.total_frees, a.total_alloc_bytes, a.total_free_bytes,
        a.peak_live_bytes, a.peak_live_count, a.live_bytes, a.live_count
    )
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

pub fn write_summary(a: &Analysis, path: &Path) -> Result<(), String> {
    let f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(f);
    let dur = a.last_ts_ns.saturating_sub(a.first_ts_ns);
    let mut top: Vec<_> = a.callsites.values().collect();
    top.sort_by(|x, y| y.alloc_bytes.cmp(&x.alloc_bytes));
    top.truncate(20);

    writeln!(w, "{{").map_err(|e| e.to_string())?;
    writeln!(w, "  \"exe\": \"{}\",", json_escape(&a.exe)).map_err(|e| e.to_string())?;
    writeln!(w, "  \"pid\": {},", a.pid).map_err(|e| e.to_string())?;
    writeln!(w, "  \"duration_ns\": {},", dur).map_err(|e| e.to_string())?;
    writeln!(w, "  \"total_allocs\": {},", a.total_allocs).map_err(|e| e.to_string())?;
    writeln!(w, "  \"total_frees\": {},", a.total_frees).map_err(|e| e.to_string())?;
    writeln!(w, "  \"total_alloc_bytes\": {},", a.total_alloc_bytes).map_err(|e| e.to_string())?;
    writeln!(w, "  \"total_free_bytes\": {},", a.total_free_bytes).map_err(|e| e.to_string())?;
    writeln!(w, "  \"peak_live_bytes\": {},", a.peak_live_bytes).map_err(|e| e.to_string())?;
    writeln!(w, "  \"peak_live_count\": {},", a.peak_live_count).map_err(|e| e.to_string())?;
    writeln!(w, "  \"live_at_end_bytes\": {},", a.live_bytes).map_err(|e| e.to_string())?;
    writeln!(w, "  \"live_at_end_count\": {},", a.live_count).map_err(|e| e.to_string())?;

    writeln!(w, "  \"size_histogram\": {{").map_err(|e| e.to_string())?;
    let hist_len = a.size_histogram.len();
    for (i, (k, v)) in a.size_histogram.iter().enumerate() {
        let comma = if i + 1 < hist_len { "," } else { "" };
        writeln!(w, "    \"{}\": {}{}", json_escape(k), v, comma).map_err(|e| e.to_string())?;
    }
    writeln!(w, "  }},").map_err(|e| e.to_string())?;

    writeln!(w, "  \"top_callsites_by_alloc_bytes\": [").map_err(|e| e.to_string())?;
    for (i, cs) in top.iter().enumerate() {
        let comma = if i + 1 < top.len() { "," } else { "" };
        let frame = cs.stack.first().copied().unwrap_or(0);
        writeln!(w, "    {{\"frame\":\"0x{:x}\",\"alloc_bytes\":{},\"alloc_count\":{},\"live_bytes\":{},\"live_count\":{}}}{}",
            frame, cs.alloc_bytes, cs.alloc_count, cs.live_bytes, cs.live_count, comma).map_err(|e| e.to_string())?;
    }
    writeln!(w, "  ]").map_err(|e| e.to_string())?;
    writeln!(w, "}}").map_err(|e| e.to_string())?;
    Ok(())
}

pub fn write_callsites_csv(a: &Analysis, path: &Path) -> Result<(), String> {
    let f = File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut w = BufWriter::new(f);
    writeln!(w, "frame,alloc_count,free_count,alloc_bytes,free_bytes,live_count,live_bytes").map_err(|e| e.to_string())?;
    let mut rows: Vec<_> = a.callsites.values().collect();
    rows.sort_by(|x, y| y.alloc_bytes.cmp(&x.alloc_bytes));
    for cs in rows {
        let frame = cs.stack.first().copied().unwrap_or(0);
        writeln!(w, "0x{:x},{},{},{},{},{},{}", frame, cs.alloc_count, cs.free_count, cs.alloc_bytes, cs.free_bytes, cs.live_count, cs.live_bytes)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}