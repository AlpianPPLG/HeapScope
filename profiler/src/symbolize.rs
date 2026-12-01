use std::collections::HashMap;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct SymbolizedFrame {
    pub raw_addr: u64,
    pub display: String,
}

pub struct Symbolizer {
    enabled: bool,
    cache: std::cell::RefCell<HashMap<u64, SymbolizedFrame>>,
}

impl Symbolizer {
    pub fn new(_maps: Option<&str>) -> Self {
        // MVP: maps-aware offset resolution is not fully implemented; we best-effort addr2line on raw addr.
        Self {
            enabled: true,
            cache: std::cell::RefCell::new(HashMap::new()),
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            cache: std::cell::RefCell::new(HashMap::new()),
        }
    }

    pub fn symbolize(&self, addr: u64) -> SymbolizedFrame {
        if let Some(v) = self.cache.borrow().get(&addr) {
            return v.clone();
        }
        let display = if !self.enabled || addr == 0 {
            format!("0x{addr:x}")
        } else {
            // Best effort: try addr2line against /proc/self/exe is wrong for trace target;
            // without maps/exe metadata, fall back to raw address.
            // Future: use meta.exe + maps snapshot for proper offset calculation.
            format!("0x{addr:x}")
        };
        let v = SymbolizedFrame { raw_addr: addr, display };
        self.cache.borrow_mut().insert(addr, v.clone());
        v
    }

    pub fn symbolize_stack(&self, stack: &[u64]) -> Vec<String> {
        let mut out: Vec<String> = stack.iter().rev().map(|a| self.symbolize(*a).display).collect();
        if out.is_empty() {
            out.push("<no-stack>".to_string());
        }
        out
    }

    #[allow(dead_code)]
    pub fn addr2line_exe(&self, exe: &str, offset: u64) -> Option<String> {
        if !self.enabled { return None; }
        let out = Command::new("addr2line")
            .args(["-f", "-p", "-e", exe, &format!("0x{offset:x}")])
            .output()
            .ok()?;
        if !out.status.success() { return None; }
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if s.is_empty() || s == "?? ??:0" { None } else { Some(s) }
    }
}