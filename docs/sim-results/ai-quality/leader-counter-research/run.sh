#!/bin/sh
# Replays the measurement from the exact source it was run on, then checks the raw rows.
#
# Usage, from the repo root: docs/sim-results/ai-quality/leader-counter-research/run.sh [OUT_DIR]
#
# The measured source is commit ENGINE, an unmodified commit of master (rules 71): the engine and
# the runner crates/sim/examples/trailing_science.rs exactly as that commit has them. Every run
# checks ENGINE out into a new, empty directory outside this checkout, so no earlier worktree,
# local edit or Cargo configuration under this checkout can reach the build. It never reuses or
# touches an existing worktree. It refuses to go on unless the new tree is exactly ENGINE with no
# changed, untracked or ignored file, builds there, and ends by checking the raw files against
# the committed raw.sha256, which it never writes. The new tree is removed when the script ends.
set -eu
ENGINE=732b49b05a8da97ae6411edea3a7c9edca1167cb
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
OUT=${1:-raw}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

TREE=$(mktemp -d "${TMPDIR:-/tmp}/leader-counter-src.XXXXXX")
trap 'git -C "$ROOT" worktree remove --force "$TREE" 2>/dev/null; rm -rf "$TREE"' EXIT
trap 'exit 1' HUP INT TERM
git -C "$ROOT" worktree add --detach "$TREE" "$ENGINE"
[ "$(git -C "$TREE" rev-parse HEAD)" = "$ENGINE" ] &&
  [ -z "$(git -C "$TREE" status --porcelain --ignored --untracked-files=all)" ] ||
  { echo "$TREE is not a clean checkout of $ENGINE" >&2; exit 1; }
# Cargo also reads configuration from every directory above the one it runs in.
dir=$TREE
while [ "$dir" != / ]; do
  dir=$(dirname "$dir")
  [ "$dir" = "${CARGO_HOME:-$HOME/.cargo}" ] && continue
  if [ -e "$dir/.cargo/config.toml" ] || [ -e "$dir/.cargo/config" ]; then
    echo "Cargo configuration in $dir/.cargo would apply to the build; set TMPDIR elsewhere" >&2
    exit 1
  fi
done
cd "$TREE"
env -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_BUILD_RUSTFLAGS -u RUSTC_WRAPPER \
  -u RUSTC_WORKSPACE_WRAPPER -u RUSTC -u CARGO_BUILD_TARGET CARGO_TARGET_DIR="$TREE/target" \
  cargo build --release --locked -p legatum-sim --example trailing_science
BIN=target/release/examples/trailing_science
for block in primary:71001 heldout:171001; do
  name=${block%%:*}; seed=${block##*:}
  $BIN --arm off --arm on:leader_counter_research=1 --games 300 --seed "$seed" \
    --out "$OUT/seat-$name.jsonl" > "$OUT/seat-$name.log"
  $BIN --arm off --arm on:leader_counter_research=1 --games 300 --seed "$seed" --all-seats \
    --out "$OUT/all-$name.jsonl" > "$OUT/all-$name.log"
done
cd "$OUT"
sha256sum -c "$HERE/raw.sha256"
