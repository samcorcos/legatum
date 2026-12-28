# sccache cross-worktree Rust caching: `CARGO_TARGET_DIR` and `OUT_DIR`

Date: 2026-12-27

## Finding

`sccache` (v0.19.0+) showed a **1.79% Rust hit rate** (vs 97.96% C/C++) across concurrent Legatum worktrees on macOS, even for unmodified third-party crates from `~/.cargo/registry/src/`.

Isolated probes against `sccache::compiler::rust::generate_hash_key` confirmed three separate causes:

1. **`CARGO_TARGET_DIR` is hashed.** `sccache` hashes nearly every `CARGO_*` environment variable, and `CARGO_TARGET_DIR` / `CARGO_BUILD_TARGET_DIR` are not on its exclusion list. Any two worktrees exporting distinct `CARGO_TARGET_DIR` values miss 100% of Rust crates.
2. **Registry `OUT_DIR` paths cascade misses.** Crates with build scripts that `include!` generated files from `OUT_DIR` (including `serde`, `serde_core`, `serde_json`, and `wgpu` dependencies) hash their per-worktree `OUT_DIR` path, invalidating themselves and every downstream crate that depends on their `.rmeta`/`.rlib`.
3. **Working directory (`cwd`) is hashed.** Registry crates compile in their shared `~/.cargo/registry/src/<crate>` directory (so fixing (1) and (2) restores cross-worktree hits for third-party dependencies), whereas workspace crates still hash their worktree `cwd`.

## Fix & Measured Result

A thin `rustc-wrapper` (`~/.cargo/bin/sccache-wrap`) that:
- `unset CARGO_TARGET_DIR CARGO_BUILD_TARGET_DIR` before invoking `sccache`, and
- copies `OUT_DIR` for `*/registry/src/*` crates into a content-addressed directory (`~/.cache/cargo-outdirs/<pkg>-<sha256>`) with race-safe atomic `mv`

lifted second-worktree `legatum-core` (`--profile ci-test`, distinct worktree and distinct `CARGO_TARGET_DIR`) Rust cache hits from **0 / 13 (0%)** to **11 / 13 (85% — 100% of third-party dependencies)**.

`scripts/wasm-cache-key.py` had the same `CARGO_TARGET_DIR` / `CARGO_BUILD_JOBS` / `RUST_TEST_THREADS` env-var fragmentation in its `ENV_KEEP` regex; excluding those orchestration variables in `ENV_SKIP` allows `LEGATUM_WASM_CACHE_DIR` to hit across worktrees. For `RUSTC_WRAPPER` and `RUSTC_WORKSPACE_WRAPPER`, only empty values and verified native `sccache` executables (non-`#!` binaries reporting `sccache <ver>`) are normalized out, while custom wrapper scripts—including the local `OUT_DIR` wrapper script above—stay in the cache key together with their SHA-256 content hash so a flag-altering wrapper can never collide with an unwrapped build.
