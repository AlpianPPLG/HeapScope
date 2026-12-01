#!/usr/bin/env python3
"""HeapScope profiler CLI (Python fallback / reference implementation).

This mirrors the Rust profiler's MVP commands so the project can be used in
environments without Cargo. Output formats are compatible with docs.
"""
from __future__ import annotations

import argparse
import csv
import html
import json
import os
from collections import defaultdict
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any


@dataclass
class LiveAlloc:
    ptr: int
    size: int
    alloc_ts_ns: int
    tid: int
    stack: list[int]


@dataclass
class CallsiteStat:
    stack: list[int] = field(default_factory=list)
    alloc_count: int = 0
    free_count: int = 0
    alloc_bytes: int = 0
    free_bytes: int = 0
    live_count: int = 0
    live_bytes: int = 0


@dataclass
class Analysis:
    exe: str = ""
    pid: int = 0
    first_ts_ns: int = 0
    last_ts_ns: int = 0
    total_allocs: int = 0
    total_frees: int = 0
    total_alloc_bytes: int = 0
    total_free_bytes: int = 0
    live_bytes: int = 0
    live_count: int = 0
    peak_live_bytes: int = 0
    peak_live_count: int = 0
    live: dict[int, LiveAlloc] = field(default_factory=dict)
    callsites: dict[int, CallsiteStat] = field(default_factory=dict)
    timeline: list[tuple[int, int, int]] = field(default_factory=list)
    size_histogram: dict[str, int] = field(default_factory=lambda: defaultdict(int))
    ended_live: list[LiveAlloc] = field(default_factory=list)


def parse_u64(v: Any) -> int:
    if isinstance(v, int):
        return v if v >= 0 else 0
    if isinstance(v, str):
        s = v.strip()
        try:
            if s.lower().startswith("0x"):
                return int(s, 16)
            return int(s)
        except ValueError:
            return 0
    return 0


def parse_stack(v: Any) -> list[int]:
    if not isinstance(v, list):
        return []
    return [parse_u64(x) for x in v]


def parse_trace(path: str) -> list[dict[str, Any]]:
    events = []
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        for i, line in enumerate(f, 1):
            line = line.strip()
            if not line:
                continue
            try:
                events.append(json.loads(line))
            except json.JSONDecodeError:
                print(f"warn: skipping malformed trace line {i}")
    return events


def size_bucket(size: int) -> str:
    if size <= 16: return "0-16"
    if size <= 64: return "17-64"
    if size <= 256: return "65-256"
    if size <= 1024: return "257-1K"
    if size <= 4096: return "1K-4K"
    if size <= 16384: return "4K-16K"
    if size <= 65536: return "16K-64K"
    return ">64K"


def callsite_key(stack: list[int]) -> int:
    return stack[0] if stack else 0


def update_peak(a: Analysis) -> None:
    if a.live_bytes > a.peak_live_bytes:
        a.peak_live_bytes = a.live_bytes
    if a.live_count > a.peak_live_count:
        a.peak_live_count = a.live_count


def record_timeline(a: Analysis, ts_ns: int) -> None:
    a.timeline.append((ts_ns, a.live_bytes, a.live_count))


def touch_ts(a: Analysis, ts_ns: int) -> None:
    if a.first_ts_ns == 0 or ts_ns < a.first_ts_ns:
        a.first_ts_ns = ts_ns
    if ts_ns > a.last_ts_ns:
        a.last_ts_ns = ts_ns


def record_alloc(a: Analysis, ts_ns: int, tid: int, ptr: int, size: int, stack: list[int]) -> None:
    touch_ts(a, ts_ns)
    if ptr == 0:
        return
    a.total_allocs += 1
    a.total_alloc_bytes += size
    a.live_bytes += size
    a.live_count += 1
    a.size_histogram[size_bucket(size)] += 1
    key = callsite_key(stack)
    cs = a.callsites.get(key)
    if cs is None:
        cs = CallsiteStat(stack=list(stack))
        a.callsites[key] = cs
    cs.alloc_count += 1
    cs.alloc_bytes += size
    cs.live_count += 1
    cs.live_bytes += size
    a.live[ptr] = LiveAlloc(ptr=ptr, size=size, alloc_ts_ns=ts_ns, tid=tid, stack=list(stack))
    update_peak(a)
    record_timeline(a, ts_ns)


def record_free(a: Analysis, ts_ns: int, ptr: int) -> None:
    touch_ts(a, ts_ns)
    if ptr == 0:
        return
    a.total_frees += 1
    old = a.live.pop(ptr, None)
    if old is not None:
        a.total_free_bytes += old.size
        a.live_bytes = max(0, a.live_bytes - old.size)
        a.live_count = max(0, a.live_count - 1)
        key = callsite_key(old.stack)
        cs = a.callsites.get(key)
        if cs is not None:
            cs.free_count += 1
            cs.free_bytes += old.size
            cs.live_count = max(0, cs.live_count - 1)
            cs.live_bytes = max(0, cs.live_bytes - old.size)
    record_timeline(a, ts_ns)


def analyze(events: list[dict[str, Any]]) -> Analysis:
    a = Analysis()
    for ev in events:
        typ = ev.get("type")
        if typ == "meta":
            a.pid = parse_u64(ev.get("pid"))
            a.exe = str(ev.get("exe", ""))
        elif typ == "malloc":
            record_alloc(a, parse_u64(ev.get("ts_ns")), parse_u64(ev.get("tid")), parse_u64(ev.get("ptr")), parse_u64(ev.get("size")), parse_stack(ev.get("stack")))
        elif typ == "calloc":
            nmemb = parse_u64(ev.get("nmemb"))
            size = parse_u64(ev.get("size"))
            record_alloc(a, parse_u64(ev.get("ts_ns")), parse_u64(ev.get("tid")), parse_u64(ev.get("ptr")), nmemb * size, parse_stack(ev.get("stack")))
        elif typ == "free":
            record_free(a, parse_u64(ev.get("ts_ns")), parse_u64(ev.get("ptr")))
        elif typ == "realloc":
            old_ptr = parse_u64(ev.get("old_ptr"))
            ts = parse_u64(ev.get("ts_ns"))
            if old_ptr != 0:
                record_free(a, ts, old_ptr)
            ptr = parse_u64(ev.get("ptr"))
            if ptr != 0:
                record_alloc(a, ts, parse_u64(ev.get("tid")), ptr, parse_u64(ev.get("size")), parse_stack(ev.get("stack")))
        elif typ == "exit":
            touch_ts(a, parse_u64(ev.get("ts_ns")))
    a.ended_live = list(a.live.values())
    return a
