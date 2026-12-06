#!/usr/bin/env bash
# Prove an AI change is behaviour-identical: play the same games on two builds of
# legatum-sim and compare every per-turn state hash in their order tapes.
# Covers all eleven factions, every seat, and Easy/Normal/Hard (difficulty rotation),
# plus Hard (experimental) seats.
# Usage: tools/ai-prune/identity.sh BASE_SIM CAND_SIM [GAMES_PER_ARM=88]
set -euo pipefail
base=$1; cand=$2; n=${3:-88}
out=$(mktemp -d)
run() { # bin dir args...
  local bin=$1 dir=$2; shift 2
  mkdir -p "$dir"
  "$bin" --players 8 --all-factions --games "$n" --tape-out "$dir" --label identity "$@" >"$dir.log" 2>&1 || { tail -5 "$dir.log"; exit 1; }
}
arms=("--difficulty-rotation 0" "--difficulty-rotation 1" "--difficulty-rotation 2" "--difficulty hard --search k=0,jt,vf,wp")
i=0
for a in "${arms[@]}"; do
  # shellcheck disable=SC2086
  run "$base" "$out/base/$i" --seed $((9001 + i * 1000)) $a
  # shellcheck disable=SC2086
  run "$cand" "$out/cand/$i" --seed $((9001 + i * 1000)) $a
  i=$((i + 1))
done
rm -f docs/sim-results/*-identity.md docs/sim-results/*-identity.json
if diff -rq "$out/base" "$out/cand" >/dev/null; then
  echo "IDENTICAL: $(find "$out/base" -type f | wc -l) games, every turn hash matches"
else
  echo "DIFFERENT:"; diff -rq "$out/base" "$out/cand" | head -20; exit 1
fi
