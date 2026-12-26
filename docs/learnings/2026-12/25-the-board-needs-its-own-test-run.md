## 2026-12-25: The 3D board is tested only with `--features landscape`

- The board sits behind the `landscape` feature of `legatum-render`, so the 2D game never carries it. A plain `cargo test -p legatum-render` or `cargo clippy -p legatum-render` leaves the board out and still passes.
- Check the renderer twice: plain (dead code in the 2D build) and with `--features landscape` (the board).
- The tests that draw need a graphics card and say "skipped" without one, so a green run on a hosted machine says nothing about the pictures. The hosted 3D tests skip on Linux for the same reason: Chromium's software adapter loses the device on its second frame.
