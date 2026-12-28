#!/usr/bin/env bash
# Build the optional 3D map (crates/map-web) beside the engine it was built with, in app/src/wasm-pkg/map.
# scripts/build-wasm.sh builds the engine alone and clears that folder, so run this after it (or build in parallel
# with --map-only and run --write-receipt once both artifacts are unpacked into app/src/wasm-pkg).
# Usage: scripts/build-map-web.sh                  build it and write map.sha256 receipt
#        scripts/build-map-web.sh --map-only       build app/src/wasm-pkg/map without requiring the engine yet
#        scripts/build-map-web.sh --write-receipt  write app/src/wasm-pkg/map.sha256 for unpacked engine + map
#        scripts/build-map-web.sh --stage          hand it to the web build (app/src/map-gpu-pkg) with its models
#                                                  (app/public/map-gpu), if it matches the engine
# LEGATUM_PLAYTEST_PROFILE=1, LEGATUM_CI_PROFILE=1, LEGATUM_WASM_NO_OPT=1, LEGATUM_WASM_CACHE_DIR, and
# LEGATUM_WASM_CACHE_PRUNE=1 work as in scripts/build-wasm.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
pkg=app/src/wasm-pkg
staged=app/src/map-gpu-pkg

# macOS ships shasum, Linux sha256sum.
receipt() (
  cd "$pkg"
  files=(legatum.js legatum_bg.wasm map/legatum_map.js map/legatum_map_bg.wasm)
  for file in "${files[@]}"; do
    [ -s "$file" ] || { echo "Missing $pkg/$file" >&2; exit 1; }
  done
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "${files[@]}"; else shasum -a 256 "${files[@]}"; fi
)

map_only=0
case "${1:-}" in
  --stage)
    rm -rf "$staged"
    if ! receipt | cmp -s "$pkg/map.sha256" -; then
      echo "The 3D map and the engine are not from one build. Run scripts/build-wasm.sh, then scripts/build-map-web.sh." >&2
      exit 1
    fi
    mkdir -p "$staged"
    cp "$pkg"/map/legatum_map{.js,_bg.wasm} "$staged/"
    # The page asks for its solid models under map-gpu/board/. An ordinary build doesn't have them.
    rm -rf app/public/map-gpu
    mkdir -p app/public/map-gpu
    cp -R assets/tabletop app/public/map-gpu/board
    exit 0 ;;
  --write-receipt)
    receipt > "$pkg/map.sha256"
    exit 0 ;;
  --map-only)
    map_only=1 ;;
  "") ;;
  *) echo "usage: scripts/build-map-web.sh [--map-only|--write-receipt|--stage]" >&2; exit 2 ;;
esac

args=(--profile wasm-release)
if [ "${LEGATUM_PLAYTEST_PROFILE:-0}" = 1 ]; then args=(--profile wasm-playtest); fi
if [ "${LEGATUM_CI_PROFILE:-0}" = 1 ]; then
  args=(--profile wasm-ci)
  # wasm-ci strips symbols (including target_features), so wasm-opt must stay disabled.
  export LEGATUM_WASM_NO_OPT=1
fi
if [ "${LEGATUM_WASM_NO_OPT:-0}" = 1 ]; then args+=(--no-opt); fi

cache_dir="${LEGATUM_WASM_CACHE_DIR:-}"
cache_key=""
cache_entry=""

if [ -n "$cache_dir" ] && ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "3D map WASM exact-input cache disabled: no Git metadata" >&2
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
  for entry in "$cache_dir"/map-*; do
    [ -e "$entry" ] || continue
    name="$(basename "$entry")"
    case "$name" in
      "map-$cache_key"|"map-$cache_key.lock") ;;
      *) rm -rf "$entry" ;;
    esac
  done
}

if [ -n "$cache_dir" ]; then
  mkdir -p "$cache_dir"
  # Standalone assignment ensures `set -e` aborts if key computation fails.
  cache_key="$(python3 scripts/wasm-cache-key.py \
    --crate legatum-map-web \
    --profile-args="${args[*]}" \
    --no-opt="${LEGATUM_WASM_NO_OPT:-0}" \
    --script scripts/build-map-web.sh)"
  [ -n "$cache_key" ] || { echo "3D map WASM cache key was empty" >&2; exit 1; }
  cache_entry="$cache_dir/map-$cache_key"
  if command -v flock >/dev/null 2>&1; then
    exec 9>"$cache_dir/map-$cache_key.lock"
    flock 9
  fi
fi

rm -rf "$pkg/map" "$pkg/map.sha256"
if [ -n "$cache_entry" ] && [ -d "$cache_entry/pkg" ] && [ -f "$cache_entry/manifest" ]; then
  if cache_manifest "$cache_entry/pkg" | cmp -s "$cache_entry/manifest" -; then
    mkdir -p "$pkg/map"
    cp -a "$cache_entry/pkg/." "$pkg/map/"
    prune_cache
    if [ "$map_only" = 0 ]; then receipt > "$pkg/map.sha256"; fi
    echo "restored 3D map WASM package from exact-input cache ($cache_key)"
    exit 0
  fi
  echo "ignoring invalid 3D map WASM cache entry ($cache_key); publish will replace under lock" >&2
fi

mkdir -p "$pkg"
wasm-pack build crates/map-web --target web --out-dir "../../$pkg/map" --out-name legatum_map "${args[@]}"
if [ -n "$cache_entry" ]; then
  cache_tmp="$(mktemp -d "$cache_dir/.tmp-map-$cache_key.XXXXXX")"
  mkdir -p "$cache_tmp/pkg"
  cp -a "$pkg/map/." "$cache_tmp/pkg/"
  cache_manifest "$cache_tmp/pkg" > "$cache_tmp/manifest"
  printf '%s\n' "$cache_key" > "$cache_tmp/key"
  python3 scripts/wasm-cache-key.py --publish "$cache_tmp" "$cache_entry"
  prune_cache
fi
if [ "$map_only" = 0 ]; then receipt > "$pkg/map.sha256"; fi
