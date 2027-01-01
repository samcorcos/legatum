# `CARGO_BIN_EXE_legatum-sim` is not defined when simulator tests build on Hetzner

`cargo test -p legatum-sim` can fail on Hetzner with "environment variable `CARGO_BIN_EXE_legatum-sim` not defined at compile time", while the same command passes on EC2 and in CI. The compile-cache wrapper there is a `/bin/sh` script, and that shell does not pass on variables whose names contain a hyphen. Run the command with `RUSTC_WRAPPER=` (empty) in front.
