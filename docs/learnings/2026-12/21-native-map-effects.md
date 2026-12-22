## 2026-12-21: The native map plays a turn's fights (issue 2372)

- **A player's report holds events that are not whole events.** `events_by_player` blanks `from` or `to` of a move that
  is half out of sight, so it no longer reads as an `Event`. A strict read of the list would drop the whole turn's
  playback (or fail); `combat_fx::seen_events` reads event by event and leaves those out, as the web's plan does.
- **Never build a playback from `events`, only from `events_by_player`.** `events` is the whole turn, fog included.
  `the_map_plays_only_the_fights_the_player_saw` runs real turns and checks each fight was in sight.
- **The order of calls at End turn decides what waits.** The session publishes the turn, then selects the next unit
  (which asks the map to go there) before the map has drawn a frame of the new turn. The map compares turn numbers:
  a focus asked for before the new turn is on screen waits for the fights; one asked during them is the player's.
- **Canvas `textBaseline = 'middle'` is the middle of the em box**, not of the ascent and descent: Chromium scales the
  two to fill one em first. Libre Franklin's line is 1.21 em, so our lettering sat 6% of its size too low.
- **Per-frame health bars would repaint every unit every frame.** Pieces are painted sprites keyed by their look, so a
  draining bar moves in steps of 4 and ends on its true value.
- **Chromium's canvas kerns by default, and `ab_glyph` does not.** Our faces keep kerning in GPOS, and `ab_glyph` reads
  only the old `kern` table, so "Destroyed" at 18 px was 1.6 px wider than the web's (91.53 against 89.95; the browser
  gives 91.53 too with `fontKerning = 'none'`). `pieces/ink.rs` now reads GPOS pairs with `ttf-parser`. Text the web sets
  letter by letter (city names) stays unkerned.
- **No CI runner has a GPU adapter, so the golden tests say so and pass there.** Run them by hand with
  `mesa-vulkan-drivers` installed: `LEGATUM_REQUIRE_GPU=1 cargo test --release -p legatum-render --tests`.
- **"Painted once and kept" still paints on the drawing thread the first time.** Median frame figures hide it. A turn's
  lettering and aircraft are now painted ahead by playing the plan on a thread of its own (`Effects::warm`), so what is
  warmed cannot drift from what is drawn; `frame_cost_of_first_use` prints the dearest frame with and without it.
- **The golden moments passed while phones showed almost none of them.** The goldens draw at zoom 1.2, but the native map
  opened at `screen / 700`, so a tile on a 390 pt phone was 20 pt from its middle to a corner, under the 22 pt where the
  far marks take over. It now opens at the web's 0.9 on every screen. Judge map work at the zoom the app opens at.
- **"In the middle of the screen" is not "in sight" on a phone.** The unit tray and the summary cover up to half of a
  320x568 screen; the camera now aims for the part between the panels, whose heights Swift measures.
- A shared drawing fix undoes the workarounds others wrote against the bug. The Settle badges (#2394) moved their text up
  a sixteenth of an em to make up for the old middle baseline; once this branch corrected the baseline, they sat too high.
  Only the golden test on a machine with a graphics adapter showed it: CI has none, so it passes there either way.
- To photograph something that moves, stop it rather than time the camera: `mobile/ios/screens/FightPages.swift` pauses the
  map's display link when the fights have a set time left, and the tour takes its picture whenever it gets there.
