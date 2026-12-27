## 2026-12-27: Two 3D pull requests passed on their own and broke the build together

- Wind in the woods (#3506) and mineral deposits (#3419) merged ten minutes apart, each with a green `ci-ok`, and `legatum-render` with `--features landscape` stopped compiling on master (E0499). Wind's `grow` closure holds `stand` from the trees to the tufts; the deposits called `stand` in between. Git saw no conflict.
- `ci-ok` tests a pull request on the master of the moment its run started. While several 3D branches land within an hour, compile the branch on the newest master before merging it: `cargo clippy -p legatum-render --features landscape --all-targets`.
- In `Board::crowd`, anything that calls `stand` itself goes before `grow` is made, or through `grow`.
