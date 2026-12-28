## 2026-12-28: an old wasm-pack fails the engine build with cargo's usage text

- `scripts/build-wasm.sh` calls `wasm-pack build --profile …`. wasm-pack 0.13.1 (still on the shared Linux host) does not know `--profile` and hands it, and `--out-dir`, to `cargo build`, which prints only "Usage: cargo build [OPTIONS]". `app/src/wasm-pkg` is left empty, and every app test then fails with "Cannot find module wasm-pkg/legatum.js".
- Use the version CI pins (0.15.0, `.github/workflows/ci.yml`). A prebuilt binary from its GitHub release, first on `PATH`, is enough.
- `scripts/build-wasm.sh; ls app/src/wasm-pkg` reports success either way: check the script's own exit code.
