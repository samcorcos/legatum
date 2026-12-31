#!/usr/bin/env bash
# Faction-rule ablation census: for one faction, a paired census of "control" against each of the
# faction's rules switched off (legatum-sim --rule-off), using six-player random full-roster Normal
# games (`--players 6 --random-all-factions --difficulty hard`, no forced or excluded civilizations)
# with the same seeds and seat assignments in every arm, then a report.
#
#   tools/sim/ablate.sh <faction> [--games 4096] [--seed 9311003] [--rules a,b] [--threads N]
#                       [--no-build] [--control-dir RUN] [--out-runs DIR] [--dry-run] [--date YYYY-MM-DD]
#
# <faction>     any faction in the `faction_rules!` table of crates/core/src/experiments.rs
#               (`python3 -I tools/sim/ablate_report.py rules <faction>` lists its rules).
# --rules       only these rules (snake_case names, comma-separated); default every rule of the faction.
# --threads     threads passed to legatum-sim (default 4).
# --no-build    use the binary already in ${CARGO_TARGET_DIR:-target}/release/legatum-sim.
# --control-dir reuse a compatible control run (`--players 6 --random-all-factions --difficulty hard`,
#               clean checkout provenance matching current full HEAD, same seeds and games; validated
#               before any arm runs; `meta.source` records run-time git status, not binary identity).
# --out-runs    directory for per-arm sim outputs (default a temporary directory removed on exit;
#               must be outside the repository or gitignored so outputs do not dirty checkout status).
# --dry-run     build nothing and run no games: print each arm's legatum-sim command and stop.
#
# Report: docs/sim-results/faction-ablation/<faction>-<date>/README.md (tools/sim/ablate_report.py).
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$root"

faction=""; games=4096; seed=9311003; rules=""; threads=4; build=1; control_dir=""; out_runs=""; dry=0; date="$(date +%F)"
while [ $# -gt 0 ]; do
  case "$1" in
    --games) games="${2:?}"; shift 2;;
    --seed) seed="${2:?}"; shift 2;;
    --rules) rules="${2:?}"; shift 2;;
    --threads) threads="${2:?}"; shift 2;;
    --no-build) build=0; shift;;
    --control-dir) control_dir="${2:?}"; shift 2;;
    --out-runs) out_runs="${2:?}"; shift 2;;
    --dry-run) dry=1; shift;;
    --date) date="${2:?}"; shift 2;;
    -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d;s/^# \{0,1\}//'; exit 0;;
    -*) echo "ablate: unknown option $1" >&2; exit 2;;
    *) [ -z "$faction" ] || { echo "ablate: unexpected argument $1" >&2; exit 2; }; faction="$1"; shift;;
  esac
done
[ -n "$faction" ] || { echo "usage: tools/sim/ablate.sh <faction> [options] (see --help)" >&2; exit 2; }
case "$games" in ''|*[!0-9]*|0) echo "ablate: --games must be a positive integer" >&2; exit 2;; esac
case "$seed" in ''|*[!0-9]*) echo "ablate: --seed must be a non-negative integer" >&2; exit 2;; esac
faction="$(printf '%s' "$faction" | tr 'A-Z' 'a-z')"

table="$(python3 -I tools/sim/ablate_report.py rules "$faction")"   # exits with the valid factions on a typo
names=""
for n in $(printf '%s\n' "$table" | awk '{print $1}'); do
  if [ -z "$rules" ]; then names="$names $n"; else
    case ",$rules," in *",$n,"*) names="$names $n";; esac
  fi
done
if [ -n "$rules" ]; then
  for want in $(printf '%s' "$rules" | tr ',' ' '); do
    printf '%s\n' "$table" | awk '{print $1}' | grep -qx "$want" \
      || { echo "ablate: $want is not a $faction rule. Valid:" >&2; printf '%s\n' "$table" | awk '{print "  " $1}' >&2; exit 2; }
  done
fi
[ -n "$names" ] || { echo "ablate: no rules selected" >&2; exit 2; }

if [ -n "$out_runs" ]; then
  python3 -I - "$root" "$out_runs" <<'PY'
import os, subprocess, sys
root = os.path.realpath(sys.argv[1])
target = os.path.realpath(os.path.join(root, sys.argv[2]))
if os.path.commonpath([root, target]) == root:
    rel = os.path.relpath(target, root)
    probe = "slice-0/out/probe.json" if rel == "." else os.path.join(rel, "slice-0", "out", "probe.json")
    if subprocess.run(["git", "check-ignore", "-q", "--no-index", probe], cwd=root).returncode != 0:
        sys.exit(
            f"ablate: --out-runs ({sys.argv[2]}) is inside the repo and not gitignored; "
            "arm outputs would dirty git status between runs. Use an external or gitignored path."
        )
PY
fi

full_commit="$(git rev-parse HEAD)"
if [ -n "$control_dir" ]; then
  python3 -I tools/sim/ablate_report.py validate --control "$control_dir" \
    --commit "$full_commit" --seed "$seed" --games "$games"
fi
if [ "$dry" = 0 ] && [ -n "$(git status --porcelain --untracked-files=normal)" ]; then
  echo "ablate: checkout is dirty; commit or clean untracked files before running ablations" >&2
  exit 1
fi
echo "ablate: $faction: control + $(echo $names | wc -w | tr -d ' ') rules:$names"

target_dir="${CARGO_TARGET_DIR:-target}"
sim_bin="$target_dir/release/legatum-sim"
if [ "$build" = 1 ] && [ "$dry" = 0 ]; then
  tools/sim/build-slot.sh -- cargo build --release -p legatum-sim --bin legatum-sim
elif [ "$dry" = 0 ]; then
  [ -x "$sim_bin" ] || { echo "ablate: no binary at $sim_bin (drop --no-build)" >&2; exit 1; }
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
runs_root="${out_runs:-$tmp/runs}"
if [ "$dry" = 0 ]; then
  mkdir -p "$runs_root"
fi

# run_arm <arm> [sim args...]: write arm results under $runs_root/<arm>/slice-0/out/.
run_arm() {
  local arm="$1"; shift
  local label="ablate-$faction-$arm"
  local arm_dir="$runs_root/$arm"
  local slice_out="$arm_dir/slice-0/out"
  local cmd=("$sim_bin" --players 6 --random-all-factions --difficulty hard --games "$games" --seed "$seed"
    --threads "$threads" --label "$label" --out-dir "$slice_out" "$@")
  if [ "$dry" = 1 ]; then
    printf 'dry-run %s: %s\n' "$arm" "${cmd[*]}"
    return 0
  fi
  [ ! -e "$slice_out" ] || { echo "ablate: $slice_out already exists; choose a fresh --out-runs directory" >&2; return 1; }
  mkdir -p "$slice_out"
  "${cmd[@]}" > "$tmp/$arm.log" 2>&1 || {
    echo "ablate: $arm FAILED; see $tmp/$arm.log" >&2
    cat "$tmp/$arm.log" >&2
    return 1
  }
  printf '%s\n' "$arm_dir" > "$tmp/$arm.dir"
  echo "ablate: $arm done: $arm_dir"
}

if [ -z "$control_dir" ]; then run_arm control; fi
for n in $names; do run_arm "$n" --rule-off "$n"; done
[ "$dry" = 0 ] || { echo "ablate: dry run, no report"; exit 0; }

[ -n "$control_dir" ] || control_dir="$(cat "$tmp/control.dir")"
out="docs/sim-results/faction-ablation/$faction-$date"
mkdir -p "$out"
args=()
for n in $names; do args+=(--arm "$n=$(cat "$tmp/$n.dir")"); done
python3 -I tools/sim/ablate_report.py report --faction "$faction" --control "$control_dir" "${args[@]}" \
  --out "$out/README.md" --commit "$full_commit" --seed "$seed" --games "$games" --date "$date"
python3 tools/sim/freshness.py stamp --commit "$full_commit" "$out/README.md"
echo "ablate: wrote $out/README.md"
