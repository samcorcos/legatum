#!/usr/bin/env bash
# Re-run the whole measurement from the measured commit and compare with the committed inputs.
#
# Usage: docs/sim-results/ai-quality/imminent-city-defense/replay.sh [OUT_DIR]
# Every run checks the measured commit out into a fresh temporary worktree, confirms the tree is
# clean, builds the runner there, plays both seed sets, compacts the rows and ends with
# `sha256sum -c` against the committed manifest. No script rewrites SHA256SUMS.
set -euo pipefail

MEASURED=fbc333b1f5dc5af297597ad6507b9a044babdfdc
RULES_VERSION=72
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(git -C "$HERE" rev-parse --show-toplevel)"
OUT="${1:-$(mktemp -d)}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
TREE="$(mktemp -d)/measured"

git -C "$REPO" worktree add --detach "$TREE" "$MEASURED" >/dev/null
trap 'git -C "$REPO" worktree remove --force "$TREE"' EXIT
test "$(git -C "$TREE" rev-parse HEAD)" = "$MEASURED"
test -z "$(git -C "$TREE" status --porcelain)"
grep -q "pub const RULES_VERSION: u32 = $RULES_VERSION;" "$TREE/crates/core/src/lib.rs"

(cd "$TREE" && cargo build --release --locked -p legatum-sim --example rush_ladder)
test -z "$(git -C "$TREE" status --porcelain)"
BIN="$TREE/target/release/examples/rush_ladder"
echo "runner sha256 (differs by build path and toolchain): $(sha256sum "$BIN" | cut -d' ' -f1)"

play() { # name first-seed
  "$BIN" --arm off:imminent_city_defense=0 --arm on:imminent_city_defense=1 \
    --mode duel --players 6 --games 300 --seed "$2" --turns 700 --report-from 1 \
    --out "$OUT/$1.raw.jsonl" 2> "$OUT/$1.stderr.txt"
  python3 "$HERE/compact.py" "$OUT/$1.raw.jsonl" "$OUT/games-$1.jsonl.gz"
}
play public 7101
play heldout 9101

cp "$HERE/SHA256SUMS" "$OUT/SHA256SUMS"
(cd "$OUT" && sha256sum -c SHA256SUMS)
python3 "$HERE/analyze.py" "$OUT" "$OUT"
echo "replayed rows and summary are in $OUT"
