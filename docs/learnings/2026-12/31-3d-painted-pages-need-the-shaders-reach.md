## 2026-12-31: A shader that looks at neighbouring hexes needs a wider repaint (#4766)

The 3D ground is painted once into pages. When a hex goes in or out of sight, `Board::update` repaints only the ground within a
set distance of it. When `painted()` in `ground.wgsl` starts to look further than that distance, old paint is left beside the
hex, and only after a turn, so a fresh picture looks right. `SIGHT_REACH` in `board.rs` must match the reach of `in_sight` in
`ground.wgsl`.

A test that compares an updated board with a new one can still miss it. Round a lone hex the paint hardly changes past 40 units,
and pages are painted whole, so a page that was too far away was usually painted anyway.
`no_old_paint_is_left_far_from_a_hex_that_goes_out_of_sight` puts the hex where land in sight meets remembered land, at a zoom
and place where a page begins just past the old distance. Set the distance back to 40 and it fails.

A wider fade into the fog looked better in the pictures and still failed: it takes the most from what is smallest. Known hexes
alone in the fog shrank and grew paler, land under a resource medallion on an edge hex sank below its limit
(`a_known_edge_hex_shows_its_land_under_its_medallion`), and remembered sea was taken for fog. Before changing how the fog
fades, measure how much of the lone hexes can still be seen, at the normal zoom and from far off.
