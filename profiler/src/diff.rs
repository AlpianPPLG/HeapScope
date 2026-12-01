use crate::report::Analysis;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

pub fn write_diff(before: &Analysis, after: &Analysis, out_dir: &Path) -> Result<(), String> {
    let mut before_map: BTreeMap<u64, (u64, u64)> = BTreeMap::new(); // frame -> (bytes,count)
    let mut after_map: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
    for cs in before.callsites.values() {
        let k = cs.stack.first().copied().unwrap_or(0);
        before_map.insert(k, (cs.live_bytes, cs.live_count));
    }
    for cs in after.callsites.values() {
        let k = cs.stack.first().copied().unwrap_or(0);
        after_map.insert(k, (cs.live_bytes, cs.live_count));
    }

    let mut keys: Vec<u64> = before_map.keys().chain(after_map.keys()).copied().collect();
    keys.sort();
    keys.dedup();

    let mut rows = Vec::new();
    for k in keys {
        let b = before_map.get(&k).copied().unwrap_or((0, 0));
        let a = after_map.get(&k).copied().unwrap_or((0, 0));
        let delta_bytes = a.0 as i64 - b.0 as i64;
        let delta_count = a.1 as i64 - b.1 as i64;
        if delta_bytes != 0 || delta_count != 0 {
            rows.push((k, b.0, a.0, delta_bytes, b.1, a.1, delta_count));
        }
    }
    rows.sort_by(|x, y| y.3.abs().cmp(&x.3.abs()));

    let summary_path = out_dir.join("summary.json");
    let f = File::create(&summary_path).map_err(|e| format!("create {}: {e}", summary_path.display()))?;
    let mut w = BufWriter::new(f);
    writeln!(w, "{{").map_err(|e| e.to_string())?;
    writeln!(w, "  \"before_live_bytes\": {},", before.live_bytes).map_err(|e| e.to_string())?;
    writeln!(w, "  \"after_live_bytes\": {},", after.live_bytes).map_err(|e| e.to_string())?;
    writeln!(w, "  \"delta_live_bytes\": {},", after.live_bytes as i64 - before.live_bytes as i64).map_err(|e| e.to_string())?;
    writeln!(w, "  \"before_live_count\": {},", before.live_count).map_err(|e| e.to_string())?;
    writeln!(w, "  \"after_live_count\": {},", after.live_count).map_err(|e| e.to_string())?;
    writeln!(w, "  \"delta_live_count\": {},", after.live_count as i64 - before.live_count as i64).map_err(|e| e.to_string())?;
    writeln!(w, "  \"changed_callsites\": {}", rows.len()).map_err(|e| e.to_string())?;
    writeln!(w, "}}").map_err(|e| e.to_string())?;

    let csv_path = out_dir.join("growth.csv");
    let f = File::create(&csv_path).map_err(|e| format!("create {}: {e}", csv_path.display()))?;
    let mut w = BufWriter::new(f);
    writeln!(w, "frame,before_live_bytes,after_live_bytes,delta_live_bytes,before_live_count,after_live_count,delta_live_count").map_err(|e| e.to_string())?;
    for r in rows {
        writeln!(w, "0x{:x},{},{},{},{},{},{}", r.0, r.1, r.2, r.3, r.4, r.5, r.6).map_err(|e| e.to_string())?;
    }
    Ok(())
}