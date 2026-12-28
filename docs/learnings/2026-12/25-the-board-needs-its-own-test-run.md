## 2026-12-25: The 3D board is tested only with `--features landscape`

- Plain `cargo test` and `cargo clippy` leave the board out and still pass (`docs/learnings/2026-12/23-3d-map-behind-a-build-switch.md` has the commands). Run the plain check too: it finds dead code in the 2D build.
- The tests that draw need a graphics card and say "skipped" without one, so a green run on a hosted machine says nothing about the pictures. The hosted 3D tests skip on Linux for the same reason: Chromium's software adapter loses the device on its second frame.
