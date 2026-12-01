#!/bin/sh
# Replays the measurement from the exact source it was run on, then checks the raw rows.
#
# Usage, from the repo root: docs/sim-results/ai-quality/byz-capital-defence/run.sh [OUT_DIR]
#
# The measured source is engine commit ENGINE plus the runner
# (crates/sim/examples/byz_capital.rs with the SHA-256 below; the whole tree is commit
# 0470eb44636ebfc07863f489445a8a3721d0dbda). Every run checks ENGINE out into a new, empty
# directory outside this checkout, so no earlier worktree, local engine edit or Cargo
# configuration under this checkout can reach the build. It never reuses or touches an existing
# worktree. It copies the runner in, refuses to go on unless the new tree is exactly ENGINE plus
# the measured runner, builds there, and ends by checking the raw files against the committed
# raw.sha256, which it never writes. The new tree is removed when the script ends.
set -eu
ENGINE=2d878ea25f4ad1a66b6385207ef8060ac7ad00b1
RUNNER=crates/sim/examples/byz_capital.rs
RUNNER_SHA256=ba0efbcb78c7057909d3bc3a1369cbffd1efef00331ab10bc919a90238b12b89
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
OUT=${1:-raw}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

if ! echo "$RUNNER_SHA256  $ROOT/$RUNNER" | sha256sum -c --quiet -; then
  echo "This checkout's $RUNNER is not the measured runner." >&2
  echo "Restore it first:" >&2
  echo "  git checkout 0470eb44636ebfc07863f489445a8a3721d0dbda -- $RUNNER" >&2
  exit 1
fi
TREE=$(mktemp -d "${TMPDIR:-/tmp}/byz-capital-src.XXXXXX")
trap 'git -C "$ROOT" worktree remove --force "$TREE" 2>/dev/null; rm -rf "$TREE"' EXIT
trap 'exit 1' HUP INT TERM
git -C "$ROOT" worktree add --detach "$TREE" "$ENGINE"
cp "$ROOT/$RUNNER" "$TREE/$RUNNER"
echo "$RUNNER_SHA256  $TREE/$RUNNER" | sha256sum -c --quiet -
[ "$(git -C "$TREE" rev-parse HEAD)" = "$ENGINE" ] &&
  [ "$(git -C "$TREE" status --porcelain --ignored --untracked-files=all)" = "?? $RUNNER" ] ||
  { echo "$TREE is not $ENGINE plus the measured runner" >&2; exit 1; }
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
  cargo build --release --locked -p legatum-sim --example byz_capital
BIN=target/release/examples/byz_capital
for block in primary:48201 heldout:148201; do
  name=${block%%:*}; seed=${block##*:}
  $BIN --arm off --arm on:byz_capital_existential=1 --games 300 --seed "$seed" \
    --out "$OUT/$name.jsonl" > "$OUT/$name.log"
done
cd "$OUT"
sha256sum -c "$HERE/raw.sha256"
