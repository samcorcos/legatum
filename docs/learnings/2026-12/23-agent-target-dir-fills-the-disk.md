# One agent's debug `target/` was 16 GB and filled the shared disk (2026-12-23, #2731)

`cargo test -p legatum-native` failed three `saves::` tests with "No space left on device": every integration test links the whole
engine with debug info, and several lanes share one 252 GB disk. The tests were fine. In a worktree build with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`, and read `df -h` before blaming a `StorageFull` failure on the code.
