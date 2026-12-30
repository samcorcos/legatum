# 2026-12-28: The `ci-test` profile fails `caravans.rs` with a false divide-by-zero on a Mac

- On an Apple Silicon Mac, `cargo nextest run --cargo-profile ci-test` panics at `crates/core/src/caravans.rs:194` ("attempt to divide by zero") in `rules49_upgrade`, `rules50_upgrade` and `scenario_play_is_deterministic`. The divisor is the sum of `-c.2` over cities picked because `c.2 < 0`, so it cannot be zero when that line runs.
- The two upgrade tests pass with the ordinary test profile on the same Mac and the same source, and 300 release-build simulator games did not hit it. The cause is a compiler bug in Rust 1.98.1, traced in `30-arm64-sums-of-negated-values.md`; #4170 fixed this line.
- What to do: if a sum of negated values looks wrong only on a Mac, read that entry before looking for a rule bug.
