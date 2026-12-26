#!/usr/bin/env bash
# Decision audit of a recorded game, in one command: what Hard (or any decision source) would have
# ordered in his seat each turn, how that differs from what he did, and what the difference is worth.
#
#   tools/decision-audit/run.sh --out DIR [--engine COMMIT|here] [--local] SAVE [LATER_SAVE ...] [-- AUDIT_OPTIONS]
#
# SAVEs are the saves of one game, oldest first (a game the app reloaded mid-way spans two archives;
# the later one's AI memory restore is applied automatically). The engine defaults to the last save's
# `engine_commit`: tapes replay exactly only on the rules that recorded them, and its Hard is the AI he
# played. `--engine here` uses this checkout (for a candidate gene, or a newer Hard on a tape that still
# replays: check `hash_mismatches` and `ai_strategic_order_mismatches` in DIR/fidelity.json).
# AUDIT_OPTIONS go to `crates/sim/examples/decision_audit.rs` (see its header): `--alt params:FILE`
# for a candidate gene, `--alt orders:FILE.jsonl` for any other player, `--every`, `--turns`, `--salts`,
# `--horizons`, `--dice fixed`, `--diff-only`, `--continue hard,params:FILE,...`, `--memory-reset`.
# `--event-windows K` values event-selected category windows. `--rival --seat N --target-seat H
# --top 8` values alternatives from rival N's own view against human H. `--fixture-turns` exports
# hash-verified state and AI memory for ignored decisive-turn regression tests.
# Files named in them are shipped if given as local paths
# under DIR's inputs (pass them with `--ship FILE`, then refer to them as `audit-in/<basename>`).
# Example: --ship tools/decision-audit/continuations/economic.json \
#   --ship tools/decision-audit/continuations/conquest.json SAVE -- \
#   --continue hard,params:audit-in/economic.json,params:audit-in/conquest.json --memory-reset
# Runs locally (`--local` is accepted for backwards compatibility).
# DIR gets diff.jsonl, value.jsonl, fidelity.json, tape-info.json and report.md.
set -euo pipefail
root="$(cd "$(dirname "$0")/../.." && pwd)"
die() { echo "decision-audit: $*" >&2; exit 2; }
out=""; engine=""; local_run=0; saves=(); ship=(); label="decision-audit"
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="${2:?}"; shift 2;;
    --engine) engine="${2:?}"; shift 2;;
    --local) local_run=1; shift;;
    --ship) ship+=("${2:?}"); shift 2;;
    --label) label="${2:?}"; shift 2;;
    --) shift; break;;
    -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d;s/^# \{0,1\}//'; exit 0;;
    -*) die "unknown option $1";;
    *) saves+=("$1"); shift;;
  esac
done
[ -n "$out" ] || die "--out DIR is required"
[ ${#saves[@]} -gt 0 ] || die "give at least one save"
mkdir -p "$out"; out="$(cd "$out" && pwd)"
tmp="$(mktemp -d)"
lock_dir="$out/.decision-audit.lock"
lock_held=0
cleanup() {
  [ "$lock_held" -eq 1 ] && rmdir "$lock_dir" >/dev/null 2>&1 || true
  [ -d "$tmp/eng" ] && git -C "$root" worktree remove --force "$tmp/eng" >/dev/null 2>&1 || true
  rm -rf "$tmp"
}
trap cleanup EXIT
mkdir "$lock_dir" 2>/dev/null || die "output directory is already in use: $out"
lock_held=1
python3 "$root/tools/decision-audit/build_tape.py" "$tmp/in" "${saves[@]}" > /dev/null
for f in "${ship[@]+"${ship[@]}"}"; do cp "$f" "$tmp/in/"; done
if [ -z "$engine" ]; then
  engine="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["saves"][-1]["engine_commit"])' "$tmp/in/tape-info.json")"
fi
if [ "$engine" = here ]; then
  src="$root"
else
  git -C "$root" cat-file -e "$engine^{commit}" 2>/dev/null || die "engine commit $engine is not in this repository"
  git -C "$root" worktree add --detach "$tmp/eng" "$engine" >/dev/null
  if git -C "$root" cat-file -e "$engine:crates/sim/examples/decision_audit.rs" 2>/dev/null; then
    cp "$root/crates/sim/examples/decision_audit.rs" "$tmp/eng/crates/sim/examples/decision_audit.rs"
  else
    python3 "$root/tools/decision-audit/legacy_adapter.py" \
      "$root/crates/sim/examples/decision_audit.rs" "$tmp/eng/crates/sim/examples/decision_audit.rs" "$root" "$engine"
  fi
  python3 "$root/tools/decision-audit/patch_recording_engine.py" "$tmp/eng"
  src="$tmp/eng"
fi
mkdir -p "$tmp/run/audit-out"
ln -s "$tmp/in" "$tmp/run/audit-in"
run_args=(--tape audit-in/tape.json --out audit-out)
if [ -f "$tmp/in/initial-state.json" ]; then
  run_args+=(--initial-state audit-in/initial-state.json)
fi
for m in "$tmp/in"/memory-T*.json; do
  [ -e "$m" ] || continue
  t="$(basename "$m" .json)"; t="${t#memory-T}"
  run_args+=(--memory "$t=audit-in/$(basename "$m")")
done
# A recorded engine builds in its own worktree's target: the caller's CARGO_TARGET_DIR holds crates
# of the same name and version built from other code, which cargo would reuse.
keep_target=(); [ "$engine" = here ] || keep_target=(-u CARGO_TARGET_DIR)
target_dir="$src/target"
if [ "$engine" = here ] && [ -n "${CARGO_TARGET_DIR:-}" ]; then
  case "$CARGO_TARGET_DIR" in
    /*) target_dir="$CARGO_TARGET_DIR" ;;
    *) target_dir="$src/$CARGO_TARGET_DIR" ;;
  esac
fi
echo "decision-audit: engine $engine; building decision_audit in $src"
(cd "$src" && env ${keep_target[@]+"${keep_target[@]}"} CARGO_BUILD_JOBS=4 \
  "$root/tools/sim/build-slot.sh" -- cargo build --release -q -p legatum-sim --example decision_audit)
bin="$target_dir/release/examples/decision_audit"
(cd "$tmp/run" && "$bin" "${run_args[@]}" ${1+"$@"})
gen=()
for entry in "$tmp/run/audit-out"/*; do
  [ -e "$entry" ] || continue
  gen+=("$entry")
done
[ ! -e "$out/tape-info.json" ] || die "refusing to overwrite existing output: $out/tape-info.json"
[ ! -e "$out/report.md" ] || die "refusing to overwrite existing output: $out/report.md"
for entry in ${gen[@]+"${gen[@]}"}; do
  base="$(basename "$entry")"
  [ ! -e "$out/$base" ] || die "refusing to overwrite existing output: $out/$base"
done
cp "$tmp/in/tape-info.json" "$out/tape-info.json"
for entry in ${gen[@]+"${gen[@]}"}; do
  cp -R "$entry" "$out/$(basename "$entry")"
done
python3 "$root/tools/decision-audit/report.py" "$out" > "$out/report.md" || echo "decision-audit: report.py failed; raw data in $out" >&2
echo "decision-audit: results in $out (report.md)"
