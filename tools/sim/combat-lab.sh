#!/usr/bin/env bash
# The combat lab (crates/sim/examples/combat_lab.rs; docs in docs/sim-results/combat-lab/README.md).
#
#   tools/sim/combat-lab.sh sweep  [--repeats 32] [-- combat_lab args]   full grid, then the report
#   tools/sim/combat-lab.sh check                                        fixed subset against the committed baseline
#   tools/sim/combat-lab.sh baseline                                     rewrite the fixed-subset baseline
#
# `check` is the regression gate for tactical changes: 21 cells, 12 dice seeds each, five
# policies against the live defender. It exits 1 if the AI's capture rate in any fixed cell fell
# by more than 34 points, a forced policy moved by more than 34, or the mean AI capture rate fell
# by more than 5 points. After an intentional change
# that moves the numbers, rerun `baseline` and commit the new file with an explanation.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"
out_dir="${COMBAT_LAB_OUT:-docs/sim-results/combat-lab}"
repo_dir="docs/sim-results/combat-lab"
baseline="$repo_dir/fixed-baseline.json"
target_dir="${CARGO_TARGET_DIR:-target}"
bin="$target_dir/release/examples/combat_lab"
build_bin() {
  mkdir -p "$repo_dir"
  cargo build --release -p legatum-sim --example combat_lab 2>&1 | tail -3
}
mode="${1:-}"; [ $# -eq 0 ] || shift
case "$mode" in
  sweep)
    repeats=32
    while [ $# -gt 0 ] && [ "$1" != "--" ]; do
      case "$1" in
        --repeats) repeats="${2:?}"; shift 2;;
        *) echo "unknown option: $1" >&2; exit 2;;
      esac
    done
    [ "${1:-}" != "--" ] || shift
    mkdir -p "$out_dir"
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    build_bin
    "$bin" --repeats "$repeats" --out "$work/out" "$@"
    cp "$work/out/summary.json" "$out_dir/summary.json"
    gzip -c "$work/out/cells.csv" > "$out_dir/cells.csv.gz"
    python3 tools/sim/combat-lab-report.py "$out_dir/cells.csv.gz" --summary "$out_dir/summary.json" --out "$out_dir"
    case "$out_dir" in
      docs/sim-results/*)
        python3 tools/sim/freshness.py stamp "$out_dir/summary.json" "$out_dir/cells.csv.gz" \
          "$out_dir/results.md" "$out_dir/forecast-vs-storm.png" "$out_dir/policies.png";;
    esac
    ;;
  check)
    build_bin
    "$bin" --subset fixed --check "$baseline"
    ;;
  baseline)
    mkdir -p "$repo_dir"
    build_bin
    "$bin" --subset fixed --write-baseline "$baseline"
    python3 tools/sim/freshness.py stamp "$baseline"
    ;;
  *)
    sed -n 2,12p "$0"; exit 2;;
esac
