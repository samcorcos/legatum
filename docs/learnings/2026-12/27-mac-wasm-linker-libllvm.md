## 2026-12-27: On the Mac, `rust-lld` can fail to find `libLLVM.dylib` in a WASM build

- A playtest build from `scripts/deploy-preview.sh` stopped with `linking with rust-lld failed: SIGABRT`, `Library not loaded: @rpath/libLLVM.dylib` (Rust 1.98.1). The library is in the toolchain's `lib/`, but `rust-lld` looks in `lib/rustlib/<host>/lib/`. The same build had linked that morning; why it changed is not known.
- Fix without touching the toolchain: set `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER` to a small script named `rust-lld` that exports `DYLD_FALLBACK_LIBRARY_PATH=<toolchain>/lib` and runs the real one.
- A background job that ends in `echo` or `tail` reports exit 0 even when the deploy failed. Exit with the deploy's own status, and open the published address before saying it is live.
