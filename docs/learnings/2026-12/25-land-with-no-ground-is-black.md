# A sliver of land in a sea hex was black on the 3D table

2026-12-25 (#2817, #2353).

- The colour of the ground at a place is mixed from the known land hexes among the four nearest (`grounds_at` in
  `ground.wgsl`). The shoreline can bring a little land into a sea hex while the land hex beside it is still unexplored.
  With no known land among the four, the mix was empty, and an empty mix is black.
- It gave nothing away: the mix and the shoreline both come from explored hexes only. Two of five saves had one such hex,
  about 5 by 5 units of it. The board's test map had a large one, because its shores do not ask which hexes are sea.
- Such land is now dry plains, whatever is there. The seat may not know that hex, so its real ground must not be asked for.
