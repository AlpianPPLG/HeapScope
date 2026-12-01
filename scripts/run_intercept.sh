#!/usr/bin/env bash
set -euo pipefail

if [ $# -lt 2 ]; then
  echo "Usage: $0 <output-trace.jsonl> <command...>" >&2
  exit 2
fi

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$1"
shift

make -C "$ROOT/intercept" >/dev/null

export LD_PRELOAD="$ROOT/intercept/libheap_intercept.so"
export HEAPSCOPE_OUT="$OUT"
export HEAPSCOPE_STACK="${HEAPSCOPE_STACK:-1}"
export HEAPSCOPE_STACK_DEPTH="${HEAPSCOPE_STACK_DEPTH:-16}"

"$@"
echo "Trace written to $OUT" >&2
