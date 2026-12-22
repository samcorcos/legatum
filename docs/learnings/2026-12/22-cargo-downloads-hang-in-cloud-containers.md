# Cargo downloads can hang in a cloud container

**Date:** 2026-12-22. **Found in:** a heartbeat run building WASM for #2579.

`scripts/build-wasm.sh` sat for nine minutes with no output and no CPU use. `cargo metadata`, then `cargo fetch`, stalled partway through the crate downloads behind the container's proxy. Killing cargo and retrying got a few more crates each time.

**What worked:** `export CARGO_HTTP_MULTIPLEXING=false CARGO_HTTP_TIMEOUT=20` before the build. The rest of the downloads, `wasm-bindgen-cli` and the build then took under three minutes. Multiplexing is the likely cause; it was not tested on its own.

**How to spot it:** the log stays empty and `uptime` shows a load near 0. Check after a minute instead of waiting.
