# 2026-12-27: nightly air-wing and replay-export failures (issue 2462)

- **A cast on a hand-made view hides invalid data until a parser gets strict.** `replay-export.spec.ts` injected a chronicle
  with no `Era.first` and a `Captured` with `player` for `by`, behind `as ...['chronicle']`. #3296 moved the post-game report
  into Rust, which parses the view strictly, so the report page stopped drawing ("missing field `first`"). Type injected
  view data with an annotation, not a cast, so `tsc` catches it.
- #3367 made F on a Fighter Air Superiority (`airHeld.asleep`), not a one-turn hold (`airHeld.planes`).
- On this Mac, toolchain 1.98.1's `rust-lld` aborts on a missing `@rpath/libLLVM.dylib` when linking WASM. Without touching
  the toolchain: set `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER` to a script named `rust-lld` that sets
  `DYLD_LIBRARY_PATH="$(rustc --print sysroot)/lib"` and execs the real one.
