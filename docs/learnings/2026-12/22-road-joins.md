# Road joins: the "gaps" were towns, the ring was a round line cap

Date: 2026-12-22 (`app/src/map/roadArt.ts`, `crates/render/src/terrain/overlay/roads.rs`, issue 2322).

- **The gaps and loose road ends in the overlay goldens are towns.** Those pictures leave the land out, and a road
  stops at a town drawn with the land. Paint the chunk with its land (`paint_layers(.., true, true)`) before calling a
  road broken. Every link in the fixture is on both of its tiles, as `roads::link` lays them.
- **The one real flaw was a ring across the road where seen land meets remembered land.** Seen and remembered roads are
  two strokes, and each ended in a round, inked cap over the other. Ends are now flat. A junction needs a round join
  at its centre, so its first two links are one stroke there.
- **The golden test could not see it.** Web and native drew the same ring, and the test only holds native to web. Flat
  ends moved the fixture's blocks by at most 3 of 255, mostly by 1. Look at the chunk.
