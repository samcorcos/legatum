#!/usr/bin/env bash
# Re-run the whole measurement from the measured commit and compare with the committed inputs.
#
# Usage: git fetch --no-tags origin refs/pull/905/head
#        docs/sim-results/ai-quality/coalition-pact-hold/replay.sh [OUT_DIR]
# The measured commit is an ancestor of the pull request's head, not of master (squash merge), so
# it has to be fetched from samcorcos/legatum first.
# Every run checks the measured commit out into a fresh temporary worktree, confirms the tree is
# clean, builds legatum-sim there, plays both arms on both seed ranges (about 35 minutes on 8
# cores), compacts the rows and ends with `sha256sum -c` against the committed manifest. No
# script rewrites SHA256SUMS.
set -euo pipefail

MEASURED=9fb4a97c5dc3c6357778404dd081135dcdfbd969
RULES_VERSION=97
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(git -C "$HERE" rev-parse --show-toplevel)"
OUT="${1:-$(mktemp -d)}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
TREE="$(mktemp -d)/measured"

if ! git -C "$REPO" cat-file -e "$MEASURED^{commit}" 2>/dev/null; then
  echo "measured commit $MEASURED is not in this repository; run first:" >&2
  echo "  git fetch --no-tags origin refs/pull/905/head" >&2
  exit 1
fi

git -C "$REPO" worktree add --detach "$TREE" "$MEASURED" >/dev/null
trap 'git -C "$REPO" worktree remove --force "$TREE"' EXIT
test "$(git -C "$TREE" rev-parse HEAD)" = "$MEASURED"
test -z "$(git -C "$TREE" status --porcelain)"
grep -q "pub const RULES_VERSION: u32 = $RULES_VERSION;" "$TREE/crates/core/src/lib.rs"

(cd "$TREE" && cargo build --release --locked -p legatum-sim)
BIN="$TREE/target/release/legatum-sim"

for gene in 0 1; do
  "$BIN" --print-ai-params | python3 -c "
import json, sys
p = json.load(sys.stdin)
p['decisions']['coalition_pact_hold'] = $gene
json.dump(p, open('$OUT/params-$gene.json', 'w'))"
done

play() { # name first-seed
  for gene in 0 1; do
    (cd "$TREE" && "$BIN" --difficulty hard --players 8 --all-factions --games 440 --seed "$2" \
      --ai-params "$OUT/params-$gene.json" --label "replay-$1-$gene" > "$OUT/$1-$gene.stdout.txt" 2>&1)
    mv "$TREE"/docs/sim-results/*-"replay-$1-$gene".json "$OUT/$1-$gene.json"
    rm "$TREE"/docs/sim-results/*-"replay-$1-$gene".md
  done
  python3 "$HERE/compact.py" "$OUT/$1-0.json" "$OUT/$1-1.json" "$OUT/games-$1.jsonl.gz"
}
play public 77000
play heldout 91000

cp "$HERE/SHA256SUMS" "$OUT/SHA256SUMS"
(cd "$OUT" && sha256sum -c SHA256SUMS)
python3 "$HERE/analyze.py" "$OUT" "$OUT"
echo "replayed rows and summary are in $OUT"
