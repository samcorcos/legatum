## 2026-12-31: Which part of a picture costs the most depends on the chip (#4454)

- **Take a picture apart on the chip that has the limit.** Close to a town, the test server's built-in Intel chip spent about half of the
  extra time on the trodden earth (a shader that works on every pixel) and about half on the houses. On an M3 Max the same ground cost next to
  nothing, and the houses nearly all of it. A saving found on one chip says little about the other.
- **A graphics chip with time to spare slows down, and the less there is to draw the more.** At 60 pictures a second in a browser without a
  window an M3 Max ran at four speeds or more, up to 2.2 times apart, and changed between them within a second. A town with less detail even took
  longer than the same town with more (10.4 against 9.1 ms). So the graphics time of such a run says little about what a change costs.
  `tools/perf/close-up-frames.mjs --flat-out` measures that: it lifts the limit of 60, gives the chip work until the next picture is ready, and
  times one fixed sum after each picture (`gauge`) to know the chip's speed. Hold back the page's own frames until the sum is done, or
  one measured picture holds several. What a player sees, such as skipped pictures, still comes from the normal run.
- **Don't count skipped pictures with a limit of 33 ms.** One picture skipped at 60 a second is 33.3 ms, so such a limit counts it or not by
  chance: 45 against 31 pictures became 63 against 59 with a limit of 25 ms, and nearly all of them came where the map repaints a page of ground.
- **Work that is too long for one picture is easier to split than to make fast.** What fills a large town's gaps took 20 to 24 ms of page
  script on an M3 Max, one slow picture for each town. `Filling::go_on` in `plan/fill.rs` now does a fixed number of tries for each picture. Every try depends only on its own
  number and on what stands already, so the result is the same however the tries are parted (compared over 480 town sites).
