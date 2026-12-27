## 2026-12-27: Farms on the 3D map that join up

- **Cause of the strips:** `farmed()` in `crates/render/src/board/ground.wgsl` laid the same eleven plots round every farm's own middle and faded them out near all six sides, whatever lay beyond. A pattern that starts from a hex's middle always shows the grid; one laid over the whole map does not.
- **A hex's look now depends on its neighbours, so a change must repaint and replant them too.** `update_improvements` repaints 90 units round a changed field (a plot's middle can lie 26 units outside the hex, and belongs to the nearest farm) and replants the hexes about it. `farms_join_over_a_shared_edge` in `crates/render/tests/board.rs` compares a board that grew with a fresh one after each such change.
- **Paint and hedges are two programs.** The shader and `growth.rs` each work out the plots, from the same constants and the same `toss`. `the_paint_and_the_hedges_share_their_plots` compares the constants; look at a close picture after any change to either.
- **Hedges used to miss border lines only because they stopped short of the hex's sides.** Whatever may now reach a side has to ask for roads, rivers and border lines itself.
- `from` is a reserved word in WGSL. The renderer's Rust tests, which hosted CI does not run, are what catches a shader that does not compile.
- **`ground.wgsl` is also joined in front of `models.wgsl`, so the two share their names.** A merge that brought `PLOT` into both had no conflict in Git, and no shader compiled. Give a new constant in either file a name the other does not use.
