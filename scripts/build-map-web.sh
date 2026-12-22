#!/usr/bin/env bash
# Local opt-in WebGPU experiment. The normal 2D build needs no renderer package.
set -euo pipefail
cd "$(dirname "$0")/.."
wasm-pack build crates/map-web --target web --out-dir ../../app/public/map-gpu \
  --out-name legatum_map --profile wasm-playtest --no-opt
