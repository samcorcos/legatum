#!/usr/bin/env bash
# Prove an AI change is behaviour-identical: play the same games on two builds of
# legatum-sim and compare every per-turn state hash in their order tapes.
# Covers every faction and seat on Very Easy/Easy/Normal (difficulty rotation), plus
# Normal (experimental). The default is one cycle of 8 seats for 13 factions.
# Pass an explicit cycle size when comparing older builds.
# Usage: tools/ai-prune/identity.sh BASE_SIM CAND_SIM [GAMES_PER_ARM=104]
set -euo pipefail
base=$1; cand=$2; n=${3:-104}
if [[ ! $n =~ ^[1-9][0-9]*$ ]]; then
  echo "GAMES_PER_ARM must be a positive integer" >&2
  exit 2
fi
out=$(mktemp -d)
echo "Identity artifacts: $out"
run() { # bin side arm args...
  local bin=$1 side=$2 arm=$3; shift 3
  local tapes="$out/tapes/$side/$arm" reports="$out/reports/$side/$arm"
  mkdir -p "$tapes" "$reports"
  "$bin" --players 8 --all-factions --games "$n" --tape-out "$tapes" --out-dir "$reports" --label identity "$@" \
    >"$reports/simulator.log" 2>&1 || { tail -5 "$reports/simulator.log" >&2; exit 1; }
  local count
  count=$(find "$tapes" -maxdepth 1 -type f -name 'game-*-seed-*.json' | wc -l)
  if [[ $count -ne $n ]]; then
    echo "$side arm $arm: expected $n tapes, found $count" >&2
    exit 1
  fi
}
arms=("--difficulty-rotation 0" "--difficulty-rotation 1" "--difficulty-rotation 2" "--difficulty hard --search k=0,jt,vf,wp")
i=0
for a in "${arms[@]}"; do
  # shellcheck disable=SC2086
  run "$base" base "$i" --seed $((9001 + i * 1000)) $a
  # shellcheck disable=SC2086
  run "$cand" cand "$i" --seed $((9001 + i * 1000)) $a
  i=$((i + 1))
done
if diff -rq "$out/tapes/base" "$out/tapes/cand" >"$out/diff.log"; then
  echo "IDENTICAL: $((i * n)) games, every turn hash matches"
else
  echo "DIFFERENT:"
  sed -n '1,20p' "$out/diff.log"
  exit 1
fi
