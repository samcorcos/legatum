## 2026-12-31: A shader that looks at neighbouring hexes needs a wider repaint (#4766)

The 3D ground is painted once into pages. When a hex goes in or out of sight, `Board::update` repaints only the ground within a
set distance of it. When `painted()` in `ground.wgsl` starts to look further than that distance, old paint is left beside the
hex, and only after a turn, so a fresh picture looks right. `SIGHT_REACH` in `board.rs` must match the reach of `in_sight` in
`ground.wgsl`. `a_lone_remembered_hex_is_washed_and_its_neighbours_are_painted_with_it` compares an updated board with a new
one.

A wider fade into the fog also has two limits that a picture does not show: the land under a resource medallion on an edge hex
(`a_known_edge_hex_shows_its_land_under_its_medallion`), and the middle of a sea hex with the unknown all round
(`the_middle_of_a_known_hex_is_clear_of_fog`).
