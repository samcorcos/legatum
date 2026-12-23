# 2026-12-23: a hover card weighs what it covers by count, so lit tiles need their own, lighter weight

PR 2702 (issue 2701), the Rust map behind `?rustmap=1`.

- `placeCard` (`app/src/map/placeCard.ts`) scores a spot by how many boxes of each kind it touches, not by area. Passing
  a tile picker's lit tiles in as `banners` (weight 50 each) would make a card covering three tiles cost more than one
  covering a panel (100), so it would sooner hide the panel. They go in as `picks` (20 each): kept clear of when
  anything else fits, but several are covered before a panel.
- The hover cards keep off the lit tiles the Rust map itself marked: the worker sends every tile where a click picks (`Marks::pick_tiles`; the air picker's come from `air::picker_tiles`) after each `turn`, as it sends the banners after each frame, so the page does not work the list out a second time.
- A ring label's old fallback (`clearSpot` in `airOverlay.ts`) clamps the first bearing's point onto the screen. With
  the base off a corner, that point lands in the corner, 150 px off the ring, though the ring crosses the screen
  elsewhere. Scoring candidates by their distance from the ring, not from the first bearing, keeps the label by its ring.
- Counts alone threw the card across the map: with five lit tiles round a hex (5 x 20 = a panel), a far spot covering
  nothing beat one beside the hex. With lit tiles, distance from the hex costs 0.4 per px (`NEAR`); without, nothing
  changes. The other half of the cause: `.game .panel` matches the whole `.seatbar` box, a tall column down the right
  that is mostly open map. The Rust map samples the seat bar's children instead (MapCanvas's Settle inspector already
  does), which also gave the Fighter ring's label back its room at 1000x600 (UI review of #2702).
- Since the minimap and its lens bar stand on the Rust map (#2684), at 1000x600 the panels round a city (the purchase
  panel, the ribbon, This Turn, the lens bar) leave no spot beside about half its tiles that covers no panel, and the
  card stands 130 to 270 px off. The minimap and lens bar are faded and cannot be clicked during a purchase, yet they
  still count as panels here. Without the lit tiles (master's placement) it was usually as far or farther, and at
  1440x900 up to 530 px off; with them every 1440x900 gap is 52 px or less.
- The flaky double tap in `rustmap.spec.ts` ("a first tap opens the touch card…") is not a late handler stamping the
  tap: in a failing run the two `pointerup` events' own `timeStamp`s were 510 ms apart. The first tap's handling is one
  long task (76 to 221 ms in passing runs, a `longtask` observer), and Playwright's `touchscreen.tap` waits for the page,
  so the second tap is made late. Stamping taps with `e.timeStamp` would not fix it; the first tap's work would.
