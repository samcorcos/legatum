# 2026-12-28: The `ci-test` profile fails `caravans.rs` with a false divide-by-zero on a Mac

- On an Apple Silicon Mac, `cargo nextest run --cargo-profile ci-test` panics at `crates/core/src/caravans.rs:194` ("attempt to divide by zero") in `rules49_upgrade`, `rules50_upgrade` and `scenario_play_is_deterministic`. The divisor is the sum of `-c.2` over cities picked because `c.2 < 0`, so it cannot be zero when that line runs.
- The two upgrade tests pass with the ordinary test profile on the same Mac and the same source, and 300 release-build simulator games did not hit it. The likely cause is the compiler's output at `opt-level = 1` (rustc 1.98.1); that was not traced further.
- What to do: on a Mac, rerun a `ci-test` failure at that line with plain `cargo test` before looking for a rule bug.
