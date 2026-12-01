use std::fs::File;
use std::io::{BufRead, BufReader};

#[derive(Debug, Clone)]
pub enum Event {
    Meta {
        pid: u64,
        exe: String,
    },
    Malloc {
        ts_ns: u64,
        tid: u64,
        ptr: u64,
        size: u64,
        stack: Vec<u64>,
    },
    Free {
        ts_ns: u64,
        tid: u64,
        ptr: u64,
        stack: Vec<u64>,
    },
    Calloc {
        ts_ns: u64,
        tid: u64,
        ptr: u64,
        nmemb: u64,
        size: u64,
        stack: Vec<u64>,
    },
    Realloc {
        ts_ns: u64,
        tid: u64,
        old_ptr: u64,
        ptr: u64,
        size: u64,
        stack: Vec<u64>,
    },
    Exit {
        ts_ns: u64,
    },
    Unknown,
}

pub fn parse_file(path: &str) -> Result<Vec<Event>, String> {
    let f = File::open(path).map_err(|e| format!("open trace {path}: {e}"))?;
    let r = BufReader::new(f);
    let mut out = Vec::new();
    for (i, line) in r.lines().enumerate() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("warn: trace read error at line {}: {e}", i + 1);
                continue;
            }
        };
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        match parse_line(t) {
            Some(ev) => out.push(ev),
            None => eprintln!("warn: skipping malformed trace line {}", i + 1),
        }
    }
    Ok(out)
}

fn parse_line(line: &str) -> Option<Event> {
    let obj = parse_json_object(line)?;
    let typ = obj.get("type")?.as_str()?;
    match typ {
        "meta" => Some(Event::Meta {
            pid: obj.get("pid").and_then(json_u64).unwrap_or(0),
            exe: obj.get("exe").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        }),
        "malloc" => Some(Event::Malloc {
            ts_ns: obj.get("ts_ns").and_then(json_u64).unwrap_or(0),
            tid: obj.get("tid").and_then(json_u64).unwrap_or(0),
            ptr: obj.get("ptr").and_then(json_u64).unwrap_or(0),
            size: obj.get("size").and_then(json_u64).unwrap_or(0),
            stack: obj.get("stack").and_then(json_u64_array).unwrap_or_default(),
        }),
        "free" => Some(Event::Free {
            ts_ns: obj.get("ts_ns").and_then(json_u64).unwrap_or(0),
            tid: obj.get("tid").and_then(json_u64).unwrap_or(0),
            ptr: obj.get("ptr").and_then(json_u64).unwrap_or(0),
            stack: obj.get("stack").and_then(json_u64_array).unwrap_or_default(),
        }),
        "calloc" => Some(Event::Calloc {
            ts_ns: obj.get("ts_ns").and_then(json_u64).unwrap_or(0),
            tid: obj.get("tid").and_then(json_u64).unwrap_or(0),
            ptr: obj.get("ptr").and_then(json_u64).unwrap_or(0),
            nmemb: obj.get("nmemb").and_then(json_u64).unwrap_or(0),
            size: obj.get("size").and_then(json_u64).unwrap_or(0),
            stack: obj.get("stack").and_then(json_u64_array).unwrap_or_default(),
        }),
        "realloc" => Some(Event::Realloc {
            ts_ns: obj.get("ts_ns").and_then(json_u64).unwrap_or(0),
            tid: obj.get("tid").and_then(json_u64).unwrap_or(0),
            old_ptr: obj.get("old_ptr").and_then(json_u64).unwrap_or(0),
            ptr: obj.get("ptr").and_then(json_u64).unwrap_or(0),
            size: obj.get("size").and_then(json_u64).unwrap_or(0),
            stack: obj.get("stack").and_then(json_u64_array).unwrap_or_default(),
        }),
        "exit" => Some(Event::Exit {
            ts_ns: obj.get("ts_ns").and_then(json_u64).unwrap_or(0),
        }),
        _ => Some(Event::Unknown),
    }
}

/* Minimal JSON parser for flat objects used by HeapScope trace.
 * Supports: string, number, array of string/number, nested objects are ignored except not expected.
 * This keeps MVP dependency-free in restricted environments.
 */

#[derive(Debug, Clone)]
enum JVal {
    Str(String),
    Num(u64),
    Arr(Vec<JVal>),
    Obj(std::collections::BTreeMap<String, JVal>),
    Bool(bool),
    Null,
}

impl JVal {
    fn as_str(&self) -> Option<&str> {
        match self { JVal::Str(s) => Some(s), _ => None }
    }
}

fn json_u64(v: &JVal) -> Option<u64> {
    match v {
        JVal::Num(n) => Some(*n),
        JVal::Str(s) => parse_u64_str(s),
        _ => None,
    }
}

fn json_u64_array(v: &JVal) -> Option<Vec<u64>> {
    match v {
        JVal::Arr(a) => Some(a.iter().filter_map(json_u64).collect()),
        _ => None,
    }
}

fn parse_u64_str(s: &str) -> Option<u64> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()
    } else {
        s.parse::<u64>().ok()
    }
}

struct P<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn skip_ws(&mut self) { while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') { self.i += 1; } }
    fn peek(&mut self) -> Option<u8> { self.skip_ws(); self.b.get(self.i).copied() }
    fn next(&mut self) -> Option<u8> { self.skip_ws(); let c = self.b.get(self.i).copied()?; self.i += 1; Some(c) }
    fn parse_val(&mut self) -> Option<JVal> {
        match self.peek()? {
            b'"' => self.parse_str().map(JVal::Str),
            b'{' => self.parse_obj().map(JVal::Obj),
            b'[' => self.parse_arr().map(JVal::Arr),
            b't' => { self.consume(b"true")?; Some(JVal::Bool(true)) }
            b'f' => { self.consume(b"false")?; Some(JVal::Bool(false)) }
            b'n' => { self.consume(b"null")?; Some(JVal::Null) }
            c if c == b'-' || c.is_ascii_digit() => self.parse_num().map(JVal::Num),
            _ => None,
        }
    }
    fn consume(&mut self, s: &[u8]) -> Option<()> {
        self.skip_ws();
        if self.b.get(self.i..self.i+s.len())? == s { self.i += s.len(); Some(()) } else { None }
    }
    fn parse_str(&mut self) -> Option<String> {
        if self.next()? != b'"' { return None; }
        let mut out = String::new();
        while self.i < self.b.len() {
            let c = self.b[self.i]; self.i += 1;
            match c {
                b'"' => return Some(out),
                b'\\' => {
                    let e = *self.b.get(self.i)?; self.i += 1;
                    let ch = match e {
                        b'"' => '"', b'\\' => '\\', b'/' => '/', b'b' => '\u{0008}',
                        b'f' => '\u{000C}', b'n' => '\n', b'r' => '\r', b't' => '\t',
                        b'u' => {
                            let hex = std::str::from_utf8(self.b.get(self.i..self.i+4)?).ok()?;
                            let cp = u32::from_str_radix(hex, 16).ok()?;
                            self.i += 4;
                            char::from_u32(cp)?
                        }
                        _ => return None,
                    };
                    out.push(ch);
                }
                _ => out.push(c as char),
            }
        }
        None
    }
    fn parse_num(&mut self) -> Option<u64> {
        self.skip_ws();
        let start = self.i;
        if self.peek() == Some(b'-') { self.i += 1; }
        while self.i < self.b.len() && self.b[self.i].is_ascii_digit() { self.i += 1; }
        let s = std::str::from_utf8(&self.b[start..self.i]).ok()?;
        // Trace IDs/sizes are unsigned in our schema; clamp negative parse failures.
        if s.starts_with('-') { return None; }
        s.parse::<u64>().ok()
    }
    fn parse_arr(&mut self) -> Option<Vec<JVal>> {
        if self.next()? != b'[' { return None; }
        let mut out = Vec::new();
        if self.peek()? == b']' { self.i += 1; return Some(out); }
        loop {
            out.push(self.parse_val()?);
            match self.next()? {
                b',' => continue,
                b']' => break,
                _ => return None,
            }
        }
        Some(out)
    }
    fn parse_obj(&mut self) -> Option<std::collections::BTreeMap<String, JVal>> {
        if self.next()? != b'{' { return None; }
        let mut out = std::collections::BTreeMap::new();
        if self.peek()? == b'}' { self.i += 1; return Some(out); }
        loop {
            let k = self.parse_str()?;
            if self.next()? != b':' { return None; }
            let v = self.parse_val()?;
            out.insert(k, v);
            match self.next()? {
                b',' => continue,
                b'}' => break,
                _ => return None,
            }
        }
        Some(out)
    }
}

fn parse_json_object(line: &str) -> Option<std::collections::BTreeMap<String, JVal>> {
    let mut p = P { b: line.as_bytes(), i: 0 };
    match p.parse_val()? {
        JVal::Obj(m) => Some(m),
        _ => None,
    }
}