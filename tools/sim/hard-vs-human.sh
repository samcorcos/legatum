#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
brain=hard; salts=64; params=""; label=""; seat_mode=""; rival=""
while [ $# -gt 0 ]; do
  case "$1" in
    --local) shift;;
    --brain) brain="${2:?--brain needs a value}"; shift 2;;
    --salts) salts="${2:?--salts needs a value}"; shift 2;;
    --ai-params) params="${2:?--ai-params needs a file}"; shift 2;;
    --seat-brain|--opponent-brain|--all-seats)
      [ -z "$seat_mode" ] || { echo "seat modes are mutually exclusive" >&2; exit 2; }
      seat_mode="$1"; shift;;
    --label) label="${2:?--label needs a value}"; shift 2;;
    --rival-search) rival="--rival-search"; shift;;
    -h|--help) echo "usage: tools/sim/hard-vs-human.sh [--local] [--brain hard|hard+search|normal|easy] [--salts N] [--ai-params FILE] [--seat-brain|--opponent-brain|--all-seats] [--rival-search (rivals play Hard+Search where the map says so; default is plain Hard like the app)] [--label TEXT]"; exit 0;;
    *) echo "unknown option: $1" >&2; exit 2;;
  esac
done
case "$salts" in ''|*[!0-9]*|0) echo "--salts must be a positive integer" >&2; exit 2;; esac
[ -z "$seat_mode" ] || [ -n "$params" ] || { echo "seat mode requires --ai-params" >&2; exit 2; }
report="$(mktemp)"
target_dir="${CARGO_TARGET_DIR:-target}"
cleanup() { rm -f "$report"; }
trap cleanup EXIT
CARGO_TARGET_DIR="$target_dir" CARGO_BUILD_JOBS=4 tools/sim/build-slot.sh -- cargo build --release -p legatum-sim --example hard_vs_human
if [ -n "$params" ]; then
  param_brain=params
  [ "$brain" != hard+search ] || param_brain=params+search
  sim_args=(--brain "$param_brain" --salts "$salts" --ai-params "$params")
  if [ -n "$seat_mode" ]; then sim_args+=("$seat_mode"); fi
  if [ -n "$rival" ]; then sim_args+=("$rival"); fi
else
  sim_args=(--brain "$brain" --salts "$salts")
  if [ -n "$rival" ]; then sim_args+=("$rival"); fi
fi
RAYON_NUM_THREADS=4 "$target_dir/release/examples/hard_vs_human" "${sim_args[@]}" > "$report"
python3 tools/sim/hard-vs-human-report.py "$report" \
  --ledger docs/sim-results/hard-vs-human/ledger.jsonl \
  --chart docs/sim-results/hard-vs-human/chart.png --label "$label"
python3 tools/sim/freshness.py stamp docs/sim-results/hard-vs-human/chart.png
