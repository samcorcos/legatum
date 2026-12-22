#!/usr/bin/env bash
# Build the Rust map renderer for the browser into app/src/rustmap-pkg (git-ignored), for the web app's ?rustmap=1 dev
# flag (plans/native-client.md, Phase 3). The next `npm run dev` or scripts/build-web.sh picks it up. Without it the
# flag shows the ordinary map.
# SIMD: every browser with WebGPU has it, and tiny-skia paints with it.
# Set LEGATUM_WASM_NO_OPT=1 where wasm-pack cannot download its own wasm-opt (a system one may be too old: see
# docs/learnings/2026-12/22-rustmap-taps-in-the-worker.md).
set -euo pipefail
cd "$(dirname "$0")/.."
no_opt=()
if [ "${LEGATUM_WASM_NO_OPT:-0}" = 1 ]; then no_opt=(--no-opt); fi
RUSTFLAGS="${RUSTFLAGS:-} -C target-feature=+simd128" wasm-pack build crates/painted-map-web --target web \
  --profile wasm-release ${no_opt[@]+"${no_opt[@]}"} --out-dir ../../app/src/rustmap-pkg --out-name legatum_rustmap
ls -l app/src/rustmap-pkg/legatum_rustmap_bg.wasm
