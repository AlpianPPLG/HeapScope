from __future__ import annotations

import argparse
from pathlib import Path

from heapscope import analyze, parse_trace
from reporting import print_summary, write_callsites_csv, write_diff, write_flamegraph, write_leaks, write_summary, write_timeline


def cmd_analyze(args):
    a = analyze(parse_trace(args.trace))
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    write_summary(a, out / "summary.json")
    write_callsites_csv(a, out / "callsites.csv")
    write_flamegraph(a, out / "flamegraph.svg")
    write_timeline(a, out / "timeline.html")
    write_leaks(a, out / "leaks.json")
    print(f"Report written to {out}")
    print(f"  allocs: {a.total_allocs}, frees: {a.total_frees}, peak_live_bytes: {a.peak_live_bytes}")


def cmd_summary(args):
    a = analyze(parse_trace(args.trace))
    print_summary(a)


def cmd_diff(args):
    before = analyze(parse_trace(args.before))
    after = analyze(parse_trace(args.after))
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    write_diff(before, after, out)
    print(f"Diff report written to {out}")


def main():
    p = argparse.ArgumentParser(prog="heapscope-py")
    sub = p.add_subparsers(dest="cmd", required=True)

    a = sub.add_parser("analyze")
    a.add_argument("trace")
    a.add_argument("--out", default="heapscope-report")
    a.set_defaults(func=cmd_analyze)

    s = sub.add_parser("summary")
    s.add_argument("trace")
    s.set_defaults(func=cmd_summary)

    d = sub.add_parser("diff")
    d.add_argument("before")
    d.add_argument("after")
    d.add_argument("--out", default="heapscope-diff")
    d.set_defaults(func=cmd_diff)

    args = p.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
