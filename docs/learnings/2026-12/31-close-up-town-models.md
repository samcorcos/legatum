## 2026-12-31: What made a 3D town look rich from close by (#4454)

- **Geometry did it, not finer paint.** At 4.8x the old houses were boxes of about 40 triangles. Painting them at a higher resolution
  still gave flat boxes. Real openings, beam ends, parapets, stairs and things standing on the roofs carry the finish, because each one
  throws its own shadow.
- **A planner repeats itself.** In a large city one shrine stood 30 times and one flat-roofed house 22 times. At play zoom nobody sees it.
  Close up it is the first thing seen. The close pack holds other shapes of the repeated houses, and all keep the outline of the first.
- **Shade is stored per corner, so a flat roof with corners only inside its parapet comes out dark all over.** Add a ring of corners a
  little in from the edge (`floor()` in `close_kit.py`).
- **A time-based fade stands still where the clock is stopped.** The shared picture scripts stop the clock. The rise of the small things
  therefore also moves a small fixed amount with each picture drawn.
- **Hand-made scenes for `tests/board.rs` carry a land format number.** With an old number the renderer draws no picture and says little
  about why. Copy the number from `packets.rs`.
- **The board draws both sides of every face.** A thin cloth made of two faces back to back lies in one place twice, and the dark
  underside can win. One face does. Faces that look straight down are never seen, so `close_kit.py` leaves them out.
- **A pack file may have at most 2 MB (`hygiene` gate), and most of the first one was repeats.** The same awnings, yards and palms
  were stored under many names. `pack.py` now keeps models that are the same to the last byte once. With corners shared on round shapes,
  the file went from 3.2 MB to 2.0 MB and looks the same.
- **To swap a coarse model for a fine one without a visible moment, keep the coarse one drawn and start the fine one inside it.** Two
  meshes made apart never have quite the same silhouette, so changing one for the other always shows. A fine corner that starts just
  under the coarse surface shows nothing, whatever its shape (`out_of_light.py`). Its paint and light must follow later than its place, or
  a wall in the same plane as the old one changes shade in the one frame in which it comes through.
- **The owner's colour lies over the ground of a town too.** Close up it turned trodden earth back into something like grass.
- **The coarse copy hides more than its own finer twin.** An awning may stand where the coarse house is solid. When the coarse copy then
  goes down into the ground, every such thing comes into sight in the same moment. It has to start down early and go slowly at first. A
  slow zoom does not show this well. The late arrival does, since there everything grows at once: compare each frame's change with the
  frames beside it (`a_town_never_changes_all_at_once`).
- **Fine stairs turn into a grid from further off.** Steps under about two pixels, light on top and dark in front, run together into a
  lattice. Fewer, larger steps with softer fronts hold at every zoom.
- **The board paints its ground in pages, each for a range of zooms, so nothing that should come gradually may be painted there.** The
  trodden look of a town's ground was, and it changed at one blow where a page of the next fineness took over. It also showed at play zoom
  on a sharp screen. What goes by zoom is laid over the kept paint in each frame (`lived_in` in `ground.wgsl`).
- **Compare play zoom with the last build of master, not with a switch in the new one.** The switch turned the finer models off and left the
  new ground on, so "0 pixels differ" said nothing about the ground. Compare a leaning view too: its near side is half as near again.
- **The board draws another frame only while it says something still moves.** A model that starts hidden shows nothing in its first frame, so
  "something visible still rises" is false there, and a late pack stopped before it began.
- **Two copies of a town have to agree on which houses are new.** The lighter mesh keeps the houses a town had apart from those it has just
  built. The finer copy worked that out by itself, differently for a pack that came late, and the new houses were missing for a moment.
- **The page has its own copy of the renderer's vertex layouts.** `precompileHeavyShaders` in `app/src/map/mapSurface.ts` warms the
  pipelines before the renderer asks for them. If a layout in `gpu.rs` or the size of `Uniform` changes and that one does not, nothing
  breaks, but the browser reports a pipeline error and the warm-up is lost. A test now compares the size.
- **The ground's pages keep the square root of a colour.** The first near look of the ground was mixed in without it, so it came out far
  darker than its numbers say, and it was liked like that. Square what is read from a page, and take the root of what is laid over it.
- **A large town reaches into several of the next hexes, and "how far is the road" answers for its own.** `plan::from_roads` ends where
  the hex does, so ground on the road beyond it counted as free, and a well stood behind the gate where the caravans walk. A straight
  strip in line with the road was not enough either: in the next hex a road strays and bends. Measure from the road that is
  drawn there (`scatter::from_road` of that hex), and lay the town out again when that road changes. The houses still
  keep off a straight strip only (`stretches`).
- **A number that picks a thing's look must not depend on what was left out before it.** Skipping one small piece in a gap renumbered
  the others that fill gaps, and with that their tint and the zoom at which each one rises. (What belongs to a house goes by the
  house's number and stayed.) Set everything out, number it, and only then take pieces away.
- **Time the first load by its longest picture.** The first Mac timing warmed every scene up for 10 s before it measured, and even a 60 s
  p99 has room for 70 slow pictures. Both hid that the game stood still for half a second (487 and 526 ms on an M3 Max) when the finer
  pack came in: it laid out some seven towns in that one picture. Time a fresh page from its first picture, and report the longest
  picture beside the percentiles.
- **What fills the gaps cost 30 ms a large town on a test server, and up to 72, because every try asked every house.** Asking only what lies near (`Blocks` in
  `plan/fill.rs`) makes it four times as fast with the same result, compared over 360 town sites. The rest is spread: a frame does one
  step for one town (`close_up` in `close.rs`; filling the gaps is itself several steps, `Filling::go_on`), and none in the frame that takes in a pack, nor before the shaders of towns are ready (`warm_close` in `close_units.rs`). Only a town that changes while it is in
  view is laid out in one frame, or it would fall back to its lighter look; one that changed while it was away comes in steps too. `Board::close_work` counts it for the test
  `towns_that_come_near_are_laid_out_bit_by_bit`. The page turns this on with `Board::spread`; drawing tests of single pictures leave it off.
- **A browser without a window can show a freeze and compare two builds. It can't show that a speed limit holds.** On a Mac, the full
  Chromium started headless (`channel: 'chromium'` in Playwright) draws on Apple's own chip, with graphics timestamps. The small headless
  browser may draw without it, so `tools/perf/close-up-frames.mjs` stops unless the chip is Apple's. But it makes 60 pictures a second
  where the window made 120, and unevenly: an empty page has a p95 of 18.6 ms, so a limit of 17 ms between pictures means nothing there.
  One skipped picture is already 33 ms: master had 6 of them in 10 s of zooming. And master's graphics time in that scene had a p95 of
  18.4 ms where a window gave about 6. Trust a freeze that stands far out
  and the page's own time. What a change costs the chip needs `--flat-out` ([timing the parts of a picture](31-timing-parts-of-a-picture.md)).
- **What is made for each town needs its own limit.** The pack counted against the memory budget of the finer packs, but the Walls that are
  joined for each town did not, at 1.2 to 1.4 MB a town. Every town ever visited kept them while one town of that style was near: 39 MB
  after 32 towns, more than the pack. Now the eight towns out of view that were seen last stay, and a test pans past twelve.
- **A merge without a conflict can still leave a town out of step with its land.** #4814 made land fade softly out of sight. The near look of a
  town's ground had its own copy of the old rule, all or nothing for each hex, and Git saw no conflict. Both now call one function
  (`remembered` in `ground.wgsl`), and `a_near_town_goes_out_of_sight_as_its_land_does` compares the two looks.
