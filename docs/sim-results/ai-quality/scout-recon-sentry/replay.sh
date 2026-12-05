#!/usr/bin/env bash
# Re-run the whole measurement from the measured commit and compare with the committed inputs.
#
# Usage: docs/sim-results/ai-quality/scout-recon-sentry/replay.sh [OUT_DIR]
# Every run checks the measured commit out into a fresh temporary worktree, confirms the tree is
# clean, builds the runner there, plays both seed sets, compacts the rows and ends with
# `sha256sum -c` against the committed manifest before any analysis. No script rewrites SHA256SUMS.
set -euo pipefail

MEASURED=c92c4d4c5003901e851351fba8104c764c0fc963
RULES_VERSION=85
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(git -C "$HERE" rev-parse --show-toplevel)"
OUT="${1:-$(mktemp -d)}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
TREE="$(mktemp -d)/measured"

if ! git -C "$REPO" cat-file -e "$MEASURED^{commit}" 2>/dev/null; then
  echo "measured commit $MEASURED is not in this checkout; run:" >&2
  echo "  git fetch --no-tags origin refs/pull/760/head" >&2
  exit 1
fi
git -C "$REPO" worktree add --detach "$TREE" "$MEASURED" >/dev/null
trap 'git -C "$REPO" worktree remove --force "$TREE"' EXIT
test "$(git -C "$TREE" rev-parse HEAD)" = "$MEASURED"
test -z "$(git -C "$TREE" status --porcelain)"
grep -q "pub const RULES_VERSION: u32 = $RULES_VERSION;" "$TREE/crates/core/src/lib.rs"

(cd "$TREE" && cargo build --release --locked -p legatum-sim --example scout_sentry)
test -z "$(git -C "$TREE" status --porcelain)"
BIN="$TREE/target/release/examples/scout_sentry"
echo "runner sha256 (differs by build path and toolchain): $(sha256sum "$BIN" | cut -d' ' -f1)"

play() { # name first-seed
  "$BIN" --arm off --arm on:scout_recon_before_passive_sentry=1 \
    --players 6 --games 300 --seed "$2" --out "$OUT/$1.raw.jsonl" 2> "$OUT/$1.stderr.txt"
  python3 "$HERE/compact.py" "$OUT/$1.raw.jsonl" "$OUT/games-$1.jsonl.gz"
}
play public 52401
play heldout 152401

cp "$HERE/SHA256SUMS" "$OUT/SHA256SUMS"
(cd "$OUT" && sha256sum -c SHA256SUMS)
python3 "$HERE/analyze.py" "$OUT" "$OUT"
cmp "$OUT/summary.json" "$HERE/summary.json"
echo "replayed rows and summary match; they are in $OUT"
