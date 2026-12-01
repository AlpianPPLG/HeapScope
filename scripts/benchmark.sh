#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RUNS=${RUNS:-3}
OUT_DIR=${1:-"$ROOT/bench"}
mkdir -p "$OUT_DIR"

make -C "$ROOT/allocator" >/dev/null
make -C "$ROOT/intercept" >/dev/null
make -C "$ROOT/examples" >/dev/null

CSV="$OUT_DIR/results.csv"
echo "workload,config,run,wall_ms,peak_rss_kb,trace_bytes" > "$CSV"

run_case() {
  local workload="$1" config="$2" run="$3"
  local trace="$OUT_DIR/${workload}-${config}-${run}.jsonl"
  rm -f "$trace"
  local cmd=("$ROOT/examples/$workload")
  local envp=()
  case "$config" in
    baseline) ;;
    heapscope-no-stack)
      envp=("LD_PRELOAD=$ROOT/intercept/libheap_intercept.so" "HEAPSCOPE_OUT=$trace" "HEAPSCOPE_STACK=0")
      ;;
    heapscope-stack16)
      envp=("LD_PRELOAD=$ROOT/intercept/libheap_intercept.so" "HEAPSCOPE_OUT=$trace" "HEAPSCOPE_STACK=1" "HEAPSCOPE_STACK_DEPTH=16")
      ;;
    *) echo "unknown config $config" >&2; exit 1;;
  esac

  local time_out
  time_out=$( /usr/bin/time -f "%e %M" env ${envp[@]+"${envp[@]}"} "${cmd[@]}" 2>&1 >/dev/null | tail -n1 )
  local wall_s rss_kb
  wall_s=$(echo "$time_out" | awk '{print $1}')
  rss_kb=$(echo "$time_out" | awk '{print $2}')
  local wall_ms
  wall_ms=$(awk -v s="$wall_s" 'BEGIN{printf "%.0f", s*1000}')
  local trace_bytes=0
  if [ -f "$trace" ]; then trace_bytes=$(stat -c%s "$trace"); fi
  echo "$workload,$config,$run,$wall_ms,$rss_kb,$trace_bytes" >> "$CSV"
  echo "[$config] $workload run $run: ${wall_ms}ms rss=${rss_kb}KB trace=${trace_bytes}B"
}

for workload in workload_small workload_fragment workload_leak; do
  for config in baseline heapscope-no-stack heapscope-stack16; do
    for run in $(seq 1 "$RUNS"); do
      run_case "$workload" "$config" "$run"
    done
  done
done

echo "Results: $CSV"
