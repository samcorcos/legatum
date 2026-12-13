#!/bin/sh
# Replays the measurement from the exact source it was run on, then checks the raw rows.
#
# Usage, from the repo root: docs/sim-results/ai-quality/trailing-science/run.sh [OUT_DIR]
#
# The measured source is engine commit ENGINE plus the runner in this directory's PR
# (crates/sim/examples/trailing_science.rs with the SHA-256 below; the whole tree is commit
# 0ad64e2fb147ee17ec3bbec8bd69837a0c4d5eb5). Every run checks ENGINE out into a new, empty
# directory outside this checkout, so no earlier worktree, local engine edit or Cargo
# configuration under this checkout can reach the build. It never reuses or touches an existing
# worktree. It extracts the measured runner from commit 0ad64e2fb147ee17ec3bbec8bd69837a0c4d5eb5
# into the new tree, refuses to go on unless the new tree is exactly ENGINE plus
# the measured runner, builds there, and ends by checking the raw files against the committed
# raw.sha256. The new tree is removed when the script ends.
set -eu
ENGINE=d85c40ab0dedc8a746e8a0c70afb56a53e360fa7
RUNNER_COMMIT=0ad64e2fb147ee17ec3bbec8bd69837a0c4d5eb5
RUNNER=crates/sim/examples/trailing_science.rs
RUNNER_SHA256=a377b2d5a7acbd14db2c65cf140370da835431e490a7ef71a4bc78da5f66e145
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(git -C "$HERE" rev-parse --show-toplevel)
OUT=${1:-raw}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)

if ! git -C "$ROOT" cat-file -e "$RUNNER_COMMIT:$RUNNER" 2>/dev/null; then
  echo "Measured runner commit $RUNNER_COMMIT is not in this clone." >&2
  echo "Fetch it first: git fetch origin refs/pull/575/head" >&2
  exit 1
fi
ACTUAL_SHA256=$(git -C "$ROOT" show "$RUNNER_COMMIT:$RUNNER" | sha256sum | awk '{print $1}')
if [ "$ACTUAL_SHA256" != "$RUNNER_SHA256" ]; then
  echo "$RUNNER_COMMIT:$RUNNER does not match expected SHA-256 $RUNNER_SHA256." >&2
  exit 1
fi
TREE=$(mktemp -d "${TMPDIR:-/tmp}/trailing-science-src.XXXXXX")
trap 'git -C "$ROOT" worktree remove --force "$TREE" 2>/dev/null; rm -rf "$TREE"' EXIT
trap 'exit 1' HUP INT TERM
git -C "$ROOT" worktree add --detach "$TREE" "$ENGINE"
git -C "$ROOT" show "$RUNNER_COMMIT:$RUNNER" > "$TREE/$RUNNER"
echo "$RUNNER_SHA256  $TREE/$RUNNER" | sha256sum -c --quiet -
[ "$(git -C "$TREE" rev-parse HEAD)" = "$ENGINE" ] &&
  [ "$(git -C "$TREE" status --porcelain --ignored --untracked-files=all)" = " M $RUNNER" ] ||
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
  cargo build --release --locked -p legatum-sim --example trailing_science
BIN=target/release/examples/trailing_science
for block in primary:67001 heldout:167001; do
  name=${block%%:*}; seed=${block##*:}
  $BIN --arm off --arm on:trailing_science_focus=1 --games 300 --seed "$seed" \
    --out "$OUT/seat-$name.jsonl" > "$OUT/seat-$name.log"
  $BIN --arm off --arm on:trailing_science_focus=1 --games 300 --seed "$seed" --all-seats \
    --out "$OUT/all-$name.jsonl" > "$OUT/all-$name.log"
done
cd "$OUT"
sha256sum -c "$HERE/raw.sha256"
