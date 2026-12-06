#!/usr/bin/env bash
# Re-run the whole measurement from the measured commit and compare with the committed inputs.
#
# Usage: git fetch --no-tags origin refs/pull/714/head
#        docs/sim-results/ai-quality/vp-hold-contain-coalition/replay.sh [OUT_DIR]
# The measured commit is an ancestor of the pull request's head, not of master (squash merge), so
# it has to be fetched from samcorcos/legatum first.
# Every run checks the measured commit out into a fresh temporary worktree, confirms the tree is
# clean and the runner source matches, builds the runner there, plays all four sets, compacts the
# rows and ends with `sha256sum -c` against the committed manifest. No script rewrites SHA256SUMS.
set -euo pipefail

MEASURED=8912418a25c7f296adcc0cce04cfad5c924c41ea
RUNNER_SHA256=d38d52629c643c1734885ae85caa1fbfb57b5ab5beb5351081c662a247bc6a9e
RULES_VERSION=84
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(git -C "$HERE" rev-parse --show-toplevel)"
OUT="${1:-$(mktemp -d)}"
mkdir -p "$OUT"
OUT="$(cd "$OUT" && pwd)"
TREE="$(mktemp -d)/measured"

if ! git -C "$REPO" cat-file -e "$MEASURED^{commit}" 2>/dev/null; then
  echo "measured commit $MEASURED is not in this repository; run first:" >&2
  echo "  git fetch --no-tags origin refs/pull/714/head" >&2
  exit 1
fi

git -C "$REPO" worktree add --detach "$TREE" "$MEASURED" >/dev/null
trap 'git -C "$REPO" worktree remove --force "$TREE"' EXIT
test "$(git -C "$TREE" rev-parse HEAD)" = "$MEASURED"
test -z "$(git -C "$TREE" status --porcelain)"
grep -q "pub const RULES_VERSION: u32 = $RULES_VERSION;" "$TREE/crates/core/src/lib.rs"
echo "$RUNNER_SHA256  $TREE/crates/sim/examples/vp_hold_ladder.rs" | sha256sum -c -

(cd "$TREE" && cargo build --release --locked -p legatum-sim --example vp_hold_ladder)
test -z "$(git -C "$TREE" status --porcelain)"
BIN="$TREE/target/release/examples/vp_hold_ladder"

play() { # scope range first-seed
  "$BIN" --arm off:vp_hold_contain_coalition=0 --arm on:vp_hold_contain_coalition=1 \
    --scope "$1" --players 6 --games 300 --seed "$3" --turns 700 \
    --out "$OUT/$1-$2.raw.jsonl" 2> "$OUT/$1-$2.stderr.txt"
  python3 "$HERE/compact.py" "$OUT/$1-$2.raw.jsonl" "$OUT/games-$1-$2.jsonl.gz"
}
play all public 7301
play all heldout 9301
play seat public 7301
play seat heldout 9301

cp "$HERE/SHA256SUMS" "$OUT/SHA256SUMS"
(cd "$OUT" && sha256sum -c SHA256SUMS)
python3 "$HERE/analyze.py" "$OUT" "$OUT"
echo "replayed rows and summary are in $OUT"
