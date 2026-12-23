# 2026-12-23: a hover card weighs what it covers by count, so lit tiles need their own, lighter weight

PR 2702 (issue 2701), the Rust map behind `?rustmap=1`.

- `placeCard` (`app/src/map/placeCard.ts`) scores a spot by how many boxes of each kind it touches, not by area. Passing
  a tile picker's lit tiles in as `banners` (weight 50 each) would make a card covering three tiles cost more than one
  covering a panel (100), so it would sooner hide the panel. They go in as `picks` (20 each): kept clear of when
  anything else fits, but several are covered before a panel.
- The lit tiles of the air picker are worked out in Rust (`air::picker_tiles`), so the page cannot list them itself:
  the worker sends every tile where a click picks (`Marks::pick_tiles`) after each `turn`, as it sends the banners
  after each frame.
- A ring label's old fallback (`clearSpot` in `airOverlay.ts`) clamps the first bearing's point onto the screen. With
  the base off a corner, that point lands in the corner, 150 px off the ring, though the ring crosses the screen
  elsewhere. Scoring candidates by their distance from the ring, not from the first bearing, keeps the label by its ring.
