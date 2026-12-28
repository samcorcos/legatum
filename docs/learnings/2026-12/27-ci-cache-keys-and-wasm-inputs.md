# CI Cache Keys, Cross-OS Cache Paths, and Non-Crate WASM Inputs

Captured while optimizing `.github/workflows/ci.yml` (Refs #3414, PRs #3415 and #3416).

## `actions/cache` hashes the literal `path` string
- `actions/cache` includes the configured `path` string in its internal cache version hash.
- Using `${{ runner.temp }}/webp-cache` resolves to different absolute paths on Linux and macOS runners, so macOS jobs (`map-3d`) cannot restore an OS-independent WebP cache saved by a Linux job (`e2e-smoke`).
- **Rule:** When sharing an OS-independent cache across Linux and macOS jobs, use the same workspace-relative git-ignored path in `actions/cache` (e.g. `app/.webp-cache`) and pass the absolute path (`${{ github.workspace }}/app/.webp-cache`) to the build script.

## `Swatinem/rust-cache` appends the job ID to `key:` and hashes visible `RUST*` / `CARGO*` env vars
- `Swatinem/rust-cache` mixes the GitHub Actions job ID into `key:`. Two workflows with different job IDs (e.g. `wasm-engine` in `ci.yml` vs `wasm` in `e2e-nightly.yml`) will never share a cache if they use `key:`.
- **Rule:** Use `shared-key:` whenever two jobs or workflows are meant to share a Rust build cache, and keep `CARGO_*` environment variables (such as `CARGO_TERM_COLOR` and `CARGO_INCREMENTAL`) identical across both workflows because `Swatinem/rust-cache` hashes all `CARGO*` env vars into the key.
- **Rule:** Set `RUSTFLAGS` (such as `-C link-arg=-fuse-ld=mold`) at the **job** `env:` level, never only on a later build/test step. `Swatinem/rust-cache` only hashes `RUST*` env vars present when the action runs; a step-only `RUSTFLAGS` change still hits the old exact primary key (`Cache up-to-date.`), never saves a refreshed cache on `master`, and forces Cargo to recompile all third-party crates from scratch on every run.
- Also note: `strip = "symbols"` in `[profile.wasm-ci]` strips the WASM `target_features` custom section that `wasm-opt` inspects, so `LEGATUM_CI_PROFILE=1` must always be paired with `LEGATUM_WASM_NO_OPT=1` (`--no-opt`).
- Also avoid `cache-workspace-crates: true` on fresh CI checkouts: Cargo compares source mtimes against cached artifacts, so fresh checkouts recompile workspace crates anyway while bloating the 10 GB Actions cache quota.

## Non-crate inputs embedded in WASM builds
- `legatum-render` (a dependency of `legatum-map-web`) embeds `app/src/map/cityScale.json` and `app/src/map/worldScale.json` via `include_str!`.
- Any exact-input WASM cache key must scan `include_str!`/`include_bytes!` targets in the crate closure (handled centrally by `scripts/wasm-cache-key.py`), and workflows should invoke that single helper rather than duplicating `hashFiles(...)` globs.
- Always assign key-generator output in a standalone `key="$(...)"` command under `set -e` rather than piping `{ ...; } | sha256sum`, so a key-generation failure aborts instead of hashing an empty string.
