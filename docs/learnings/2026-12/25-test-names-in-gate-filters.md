# Renaming a Rust test can silently drop it from the gate filters

**2026-12-25 (issue 3163, PR 3208).** `.config/nextest.toml` and `tools/astra/extended-rust-tests.txt` pick slow tests by name. After a rename the old name just stops matching: nothing fails, and the fast profile starts running the slow test. Before renaming or deleting a test, run `rg` for its name across the repo.
