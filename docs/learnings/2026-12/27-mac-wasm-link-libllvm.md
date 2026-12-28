# 2026-12-27: a Mac WASM build that dies in `rust-lld` with "Library not loaded: libLLVM.dylib"

`scripts/build-wasm.sh` failed on the maintainer's Mac with `linking with rust-lld failed: signal: 6`. It reads like memory
pressure and isn't: the 1.98.1 toolchain keeps `libLLVM.dylib` in `lib/`, and `rust-lld` looks for it in
`lib/rustlib/aarch64-apple-darwin/lib`. A `DYLD_*` variable exported in the shell doesn't reach the linker through this build.
Why it starts is not known: on one Mac the same build had linked that morning.

Without touching the shared toolchain, give the build a copy of the linker with the library beside it:

```sh
T=$(rustc --print sysroot)
mkdir -p target/lld/bin target/lld/lib
cp "$T/lib/rustlib/aarch64-apple-darwin/bin/rust-lld" target/lld/bin/
ln -sf "$T/lib/libLLVM.dylib" target/lld/lib/libLLVM.dylib
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER=$PWD/target/lld/bin/rust-lld scripts/build-wasm.sh
```

A wrapper works too: point the same setting at a script named `rust-lld` that sets `DYLD_FALLBACK_LIBRARY_PATH=<toolchain>/lib`
itself and then runs the real one.

The failure is easy to miss. A background job that ends in `echo` or `tail` reports exit 0 even when `scripts/deploy-preview.sh`
failed: exit with the deploy's own status, and open the published address before saying it is live.
