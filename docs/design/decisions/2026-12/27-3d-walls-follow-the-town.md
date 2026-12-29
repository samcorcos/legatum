# On the 3D map a town's Walls follow the town (2026-12-27)

**Decision (user).** The second half of issue #3443: "ground and layout together, then walls". The perfect ring goes, for the same
reason as the disc under it: "this is not what cities or towns look like".

**What it means (lead).**

- **The line.** Six straight stretches with a tower on each corner. Every town has its own outline, wide in some directions and
  narrow in others. It leaves room for the widest stage of the Walls of Constantinople before the river and the next hex. It is drawn in round the buildings as closely as its gates allow.
- **Gates** open where roads enter. A new road opens a gate and moves no wall.
- **The ground inside** is the hex's own grass, sand or snow, worn only round the buildings, along the lanes and at the foot of the
  wall. It is no longer brown all over.
- **The same stone.** Every piece of the old ring stays, bent to the new line by the game. So the Walls being built, and the Walls
  of Constantinople and their stages, follow the same line. Walls stay to scale (`23-3d-city-walls-are-modelled.md`).
- **Fuller towns.** Inside Walls no room is kept for later, except a second place for the greatest building. Small houses fill the
  gaps, some of them alike. Where a road strikes a building out, small houses take what it leaves of its own ground. So a new road
  still changes only the ground of what it runs through.
- **How full.** Over 16 dry hexes and 12 looks, counting houses against those the look has: with two roads a walled town shows from
  63% up on average, by look, and the emptiest one 33% (62% and 46% with the ring). Nine of the looks show more than their full
  count. The largest cities pay for an uneven outline: given all the ground they could use, they show from 85% up, but then every
  one has the same regular hexagon, which only turns the disc into a tile. The greatest building stands in about 86% of them (83%
  with the ring), and in the largest Machine Age cities, where it is a station, in 28%.
- **What it costs.** The houses of a walled town came to 15,483 triangles near and 4,154 far at the most, over 60 dry hexes, the 12
  looks and eight sets of roads. That is a sample, not a budget the game enforces; the test fails above 16,500 and 4,300.

**Replaces in part** `27-3d-towns-stand-in-the-land.md`: its price for full walled cities, and its ring.

**Changed in part** by `28-3d-houses-are-one-size.md`: Walls of large cities now stand in the next hexes. The counts of houses, the triangles
and the test's limits above are those of 27 December; that decision has the new ones.
