# 2026-12-27: how advisor specs go stale in the nightly (Refs #2462)

Nightly 52087412124, the advisor and diplomacy specs. None was an app bug.

- **A price read after a turn is the AI's, not the fixture's.** `advisor-treaties.spec.ts` plays one turn and then reads what an AI asks for Peace. #3337 (live Hard AI searches deeper) changed that turn, so the price moved from 125 to 50 Gold with no rules change. The quote itself was identical: both engine builds gave the same price for the same post-turn state. Pin the relation (the queued offer pays what the tip named), not the number.
- **A new one-time lesson goes in every "already seen" list.** A spec that leaves one lesson unseen fails when new lessons queue ahead of it (`phone-race.spec.ts`; #3438 added the missing IDs).
- **Bisecting an engine change without rebuilding:** CI keeps `wasm-pkg` artifacts per commit (`gh api 'repos/<repo>/actions/artifacts?name=wasm-pkg'`). Load two in Node with `initSync` and play the same save through each.
- **macOS, Rust 1.98.1:** if `rust-lld` aborts with "Library not loaded: @rpath/libLLVM.dylib", set `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER` to a script named `rust-lld` that sets `DYLD_FALLBACK_LIBRARY_PATH=<toolchain>/lib` and runs the real one. Exporting the variable in the shell does not reach the linker.
