mod diff;
mod flamegraph;
mod leak;
mod report;
mod symbolize;
mod timeline;
mod trace;

use std::env;
use std::path::PathBuf;
use std::process;

fn usage() {
    eprintln!("HeapScope Profiler");
    eprintln!();
    eprintln!("Usage:");
    eprintln!("  heapscope analyze <trace.jsonl> --out <dir> [--no-symbolize]");
    eprintln!("  heapscope summary <trace.jsonl>");
    eprintln!("  heapscope diff <before.jsonl> <after.jsonl> --out <dir>");
    eprintln!("  heapscope flamegraph <trace.jsonl> --out <file.svg>");
    eprintln!("  heapscope timeline <trace.jsonl> --out <file.html>");
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        usage();
        process::exit(2);
    }
    let cmd = args[1].as_str();
    let res = match cmd {
        "analyze" => cmd_analyze(&args[2..]),
        "summary" => cmd_summary(&args[2..]),
        "diff" => cmd_diff(&args[2..]),
        "flamegraph" => cmd_flamegraph(&args[2..]),
        "timeline" => cmd_timeline(&args[2..]),
        "-h" | "--help" | "help" => {
            usage();
            Ok(())
        }
        _ => {
            eprintln!("Unknown command: {cmd}");
            usage();
            Err("unknown command".to_string())
        }
    };
    if let Err(e) = res {
        eprintln!("Error: {e}");
        process::exit(1);
    }
}

fn get_flag(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name && i + 1 < args.len() {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn positional(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") {
            if matches!(a.as_str(), "--out" | "--maps") {
                i += 2;
                continue;
            }
            i += 1;
            continue;
        }
        out.push(a.clone());
        i += 1;
    }
    out
}

fn cmd_analyze(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    let trace = pos.get(0).ok_or("missing <trace.jsonl>")?;
    let out = get_flag(args, "--out").unwrap_or_else(|| "heapscope-report".to_string());
    let symbolize = !has_flag(args, "--no-symbolize");
    let maps = get_flag(args, "--maps");
    let events = trace::parse_file(trace)?;
    let analysis = report::analyze(&events);
    std::fs::create_dir_all(&out).map_err(|e| format!("create out dir: {e}"))?;
    report::write_summary(&analysis, &PathBuf::from(&out).join("summary.json"))?;
    report::write_callsites_csv(&analysis, &PathBuf::from(&out).join("callsites.csv"))?;
    let sym = if symbolize {
        symbolize::Symbolizer::new(maps.as_deref())
    } else {
        symbolize::Symbolizer::disabled()
    };
    flamegraph::write_flamegraph(&analysis, &sym, &PathBuf::from(&out).join("flamegraph.svg"))?;
    timeline::write_timeline(&analysis, &PathBuf::from(&out).join("timeline.html"))?;
    leak::write_leaks(&analysis, &sym, &PathBuf::from(&out).join("leaks.json"))?;
    println!("Report written to {out}");
    println!("  allocs: {}, frees: {}, peak_live_bytes: {}", analysis.total_allocs, analysis.total_frees, analysis.peak_live_bytes);
    Ok(())
}

fn cmd_summary(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    let trace = pos.get(0).ok_or("missing <trace.jsonl>")?;
    let events = trace::parse_file(trace)?;
    let analysis = report::analyze(&events);
    println!("{}", report::summary_text(&analysis));
    Ok(())
}

fn cmd_diff(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    if pos.len() < 2 {
        return Err("missing <before.jsonl> <after.jsonl>".to_string());
    }
    let out = get_flag(args, "--out").unwrap_or_else(|| "heapscope-diff".to_string());
    std::fs::create_dir_all(&out).map_err(|e| format!("create out dir: {e}"))?;
    let before = report::analyze(&trace::parse_file(&pos[0])?);
    let after = report::analyze(&trace::parse_file(&pos[1])?);
    diff::write_diff(&before, &after, &PathBuf::from(&out))?;
    println!("Diff report written to {out}");
    Ok(())
}

fn cmd_flamegraph(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    let trace = pos.get(0).ok_or("missing <trace.jsonl>")?;
    let out = get_flag(args, "--out").unwrap_or_else(|| "flamegraph.svg".to_string());
    let events = trace::parse_file(trace)?;
    let analysis = report::analyze(&events);
    let sym = symbolize::Symbolizer::new(None);
    flamegraph::write_flamegraph(&analysis, &sym, &PathBuf::from(&out))?;
    println!("Flamegraph written to {out}");
    Ok(())
}

fn cmd_timeline(args: &[String]) -> Result<(), String> {
    let pos = positional(args);
    let trace = pos.get(0).ok_or("missing <trace.jsonl>")?;
    let out = get_flag(args, "--out").unwrap_or_else(|| "timeline.html".to_string());
    let events = trace::parse_file(trace)?;
    let analysis = report::analyze(&events);
    timeline::write_timeline(&analysis, &PathBuf::from(&out))?;
    println!("Timeline written to {out}");
    Ok(())
}