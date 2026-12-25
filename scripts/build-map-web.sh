#!/usr/bin/env bash
# Build the optional 3D map (crates/map-web) beside the engine it was built with, in app/src/wasm-pkg/map.
# scripts/build-wasm.sh builds the engine alone and clears that folder, so run this after it.
# Usage: scripts/build-map-web.sh            build it
#        scripts/build-map-web.sh --stage    hand it to the web build (app/src/map-gpu-pkg) with its models (app/public/map-gpu),
#                                           if it matches the engine
# LEGATUM_PLAYTEST_PROFILE=1 and LEGATUM_WASM_NO_OPT=1 work as in scripts/build-wasm.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
pkg=app/src/wasm-pkg
staged=app/src/map-gpu-pkg

# macOS ships shasum, Linux sha256sum.
receipt() (
  cd "$pkg"
  files=(legatum.js legatum_bg.wasm map/legatum_map.js map/legatum_map_bg.wasm)
  for file in "${files[@]}"; do
    [ -s "$file" ] || { echo "Missing $pkg/$file" >&2; exit 1; }
  done
  if command -v sha256sum >/dev/null; then sha256sum "${files[@]}"; else shasum -a 256 "${files[@]}"; fi
)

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
  "") ;;
  *) echo "usage: scripts/build-map-web.sh [--stage]" >&2; exit 2 ;;
esac

args=(--profile wasm-release)
if [ "${LEGATUM_PLAYTEST_PROFILE:-0}" = 1 ]; then args=(--profile wasm-playtest); fi
if [ "${LEGATUM_WASM_NO_OPT:-0}" = 1 ]; then args+=(--no-opt); fi
rm -rf "$pkg/map" "$pkg/map.sha256"
wasm-pack build crates/map-web --target web --out-dir "../../$pkg/map" --out-name legatum_map "${args[@]}"
receipt > "$pkg/map.sha256"
