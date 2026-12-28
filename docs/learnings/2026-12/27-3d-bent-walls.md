## 2026-12-27 — Bending a round wall onto a straight-sided one

`crates/render/src/board/walls.rs` lays the round ring's sides along any six-cornered line when a town is built into its mesh. No
model had to be made again. What to know before changing it:

- Turn a corner of the mesh into how far round the ring and how far out from it, then lay both along the straight side. Stretch
  only what is beyond the gate, or its opening changes width.
- The tower at the start of each side must turn as one piece onto the corner. Bent like the wall, it shears.
- At a corner, shift each side along itself by its distance out times the tangent of half the turn, or the outer ring gapes.
- A lot's `half` is its walls alone. Its bushes, fences and chimneys go up to 6 units further, and stuck out through the town wall.
  `Lot::reach` holds the furthest points in 16 directions. A box round them is too loose: the Machine Age station then had no
  place clear of a road. Take both meshes: the far one reaches past the near one here and there.
- Shrink-wrapping alone gives every full town the same regular hexagon, because houses fill whatever they are given. Draw an uneven
  outline first, then place the houses, then draw it in.
- Keeping second places for all houses left walled towns hollow. Letting small houses build on the ground of a struck one fills
  them, and still changes nothing outside what the road ran through.
- Keep the outermost ring off the water and the next hex, not the line itself. A corner that grows sharper pushes that ring further
  out, so ask again at every step that draws the line in.
- A town's meshes go by its hex (`city-<tile>`, `walls-<tile>`), so another seat's town can inherit them. Let go of both when the
  seat changes.
- Fill only ground where a building really stood. The greatest building's reserved second place looked just as struck to a new road,
  and ten houses sprang up there while the cathedral had not moved. A test that asks "near the road" lets that through; ask whether
  a building that stood on that very ground is gone.
- The ground is level only 30.5 units round a town, and comes down to a river's bank inside that. A town is drawn at the height of
  its middle, so a wide ring hung 1.4 units over the side of a hill. `reach_down` in `models.rs` lowers the feet of walls and
  houses to the land, and `Board::lay` puts a town together once the land has settled, and again when the land under it changes. Do it before and after,
  and a new view makes every town twice. Look at towns on hills too.
