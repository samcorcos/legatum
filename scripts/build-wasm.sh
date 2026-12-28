#!/usr/bin/env bash
# Build the WASM API for the web UI into app/src/wasm-pkg (git-ignored).
# Usage: scripts/build-wasm.sh [--dev]
# Set LEGATUM_WASM_NO_OPT=1 when the host cannot execute wasm-opt.
# Set LEGATUM_PLAYTEST_PROFILE=1 for the faster thin-LTO playtest profile (wasm-playtest);
# set LEGATUM_CI_PROFILE=1 for the no-LTO CI profile (wasm-ci); the default stays wasm-release.
# Set LEGATUM_WASM_CACHE_DIR=DIR for exact-input caching (computed by scripts/wasm-cache-key.py);
# set LEGATUM_WASM_CACHE_PRUNE=1 to remove stale engine entries from DIR after populating.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"

profile_args=(--profile wasm-release)
if [ "${LEGATUM_PLAYTEST_PROFILE:-0}" = 1 ]; then profile_args=(--profile wasm-playtest); fi
if [ "${LEGATUM_CI_PROFILE:-0}" = 1 ]; then
  profile_args=(--profile wasm-ci)
  # wasm-ci strips symbols (including target_features), so wasm-opt must stay disabled.
  export LEGATUM_WASM_NO_OPT=1
fi
if [ "${1:-}" = "--dev" ]; then profile_args=(--dev); fi

out_dir=app/src/wasm-pkg
cache_dir="${LEGATUM_WASM_CACHE_DIR:-}"
cache_key=""
cache_entry=""

# A curated source export has no .git metadata to enumerate exact cache inputs.
if [ -n "$cache_dir" ] && ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "WASM exact-input cache disabled: no Git metadata" >&2
  cache_dir=""
fi

cache_manifest() {
  if command -v sha256sum >/dev/null 2>&1; then
    ( cd "$1" && find . -type f -print0 | sort -z | xargs -0 sha256sum )
  else
    ( cd "$1" && find . -type f -print0 | sort -z | xargs -0 shasum -a 256 )
  fi
}

prune_cache() {
  [ "${LEGATUM_WASM_CACHE_PRUNE:-0}" = 1 ] || return 0
  [ -n "$cache_dir" ] && [ -n "$cache_key" ] || return 0
  local entry name
  for entry in "$cache_dir"/engine-*; do
    [ -e "$entry" ] || continue
    name="$(basename "$entry")"
    case "$name" in
      "engine-$cache_key"|"engine-$cache_key.lock") ;;
      *) rm -rf "$entry" ;;
    esac
  done
}

if [ -n "$cache_dir" ]; then
  mkdir -p "$cache_dir"
  # Standalone assignment ensures `set -e` aborts if key computation fails.
  cache_key="$(python3 scripts/wasm-cache-key.py \
    --crate legatum-wasm \
    --profile-args="${profile_args[*]}" \
    --no-opt="${LEGATUM_WASM_NO_OPT:-0}" \
    --script scripts/build-wasm.sh)"
  [ -n "$cache_key" ] || { echo "WASM cache key was empty" >&2; exit 1; }
  cache_entry="$cache_dir/engine-$cache_key"
  if command -v flock >/dev/null 2>&1; then
    exec 9>"$cache_dir/engine-$cache_key.lock"
    flock 9
  fi
fi

if [ -n "$cache_entry" ] && [ -d "$cache_entry/pkg" ] && [ -f "$cache_entry/manifest" ]; then
  if cache_manifest "$cache_entry/pkg" | cmp -s "$cache_entry/manifest" -; then
    rm -rf "$out_dir"
    mkdir -p "$out_dir"
    cp -a "$cache_entry/pkg/." "$out_dir/"
    prune_cache
    echo "restored WASM package from exact-input cache ($cache_key)"
    exit 0
  fi
  echo "ignoring invalid WASM cache entry ($cache_key); publish will replace under lock" >&2
fi

rm -rf "$out_dir"
mkdir -p "$out_dir"
# --out-dir is relative to the crate directory.
if [ "${LEGATUM_WASM_NO_OPT:-0}" = 1 ]; then
  wasm-pack build crates/wasm --target web "${profile_args[@]}" --no-opt --out-dir ../../app/src/wasm-pkg --out-name legatum
else
  wasm-pack build crates/wasm --target web "${profile_args[@]}" --out-dir ../../app/src/wasm-pkg --out-name legatum
fi

if [ -n "$cache_entry" ]; then
  cache_tmp="$(mktemp -d "$cache_dir/.tmp-engine-$cache_key.XXXXXX")"
  mkdir -p "$cache_tmp/pkg"
  cp -a "$out_dir/." "$cache_tmp/pkg/"
  cache_manifest "$cache_tmp/pkg" > "$cache_tmp/manifest"
  printf '%s\n' "$cache_key" > "$cache_tmp/key"
  python3 scripts/wasm-cache-key.py --publish "$cache_tmp" "$cache_entry"
  prune_cache
fi

echo "built app/src/wasm-pkg (import init, { Game } from './wasm-pkg/legatum.js')"
