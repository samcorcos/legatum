## 2026-12-27: Shaping the 3D map's mountains

- **Try a shape without the graphics card.** `board/peaks.rs` and `board/relief.rs` need only `noise` and a hex size. A
  small program that includes those files and shades their heights on the processor compiles and draws in seconds, while the
  board's own pictures wait for a build of the whole engine.
- **Two hexes must work out one height on the edge they share, from what each knows.** Each asks only about its own six
  neighbours. Four things broke that: a crest long enough to reach a hex that doesn't know its mountain (each set of crests now
  ends at a fixed distance), a distance to an edge that only one of the two can see (now capped at one hex side), and the
  direction to the nearest edge, which flips halfway between two (edges about as near are now blended) and is left to rounding on
  the edge itself (it now fades out there). The test that walks every edge of 40 random maps found all four, and none showed in
  a picture. For a while its limit was loosened to let the last one by: look for the cause first.
- **Gullies need the slope under them, not a noise of their own.** Stripes laid along the way down, in patches that melt into
  each other, fork like real ones. Noise that ignores the slope only looks rough.
- **A crest across a hex edge hides the border line painted there.** Counting sight lines on random maps showed it: at a lean of
  50 degrees the first ranges hid 31% of the line between two mountains, where the old cones hid 16%. Lower passes and valley
  floors that climb more brought it to 24%. Lower passes still would hide 18%, but the range then falls apart into cones.
  So the ground now shows a line it hides (`hidden_line` in `ground.wgsl`), by following the line of sight on behind it. That has
  to look where the sight comes out of the ground as well as where it goes in again, or the far face of a crest leaves gaps.
- **Time each part alone before making one cheaper.** The first ranges cost 1 ms a frame too much on a board full of them. The
  search for hidden borders and the finer ground beside mountains were blamed first, and a shorter search saved next to nothing.
  With the shader read from a file, one build timed seven versions, each with one part left out: the cost was the paint of the
  stone. A gap that grows as the camera moves faster points at the paint, since more pages are painted in a frame.
- **Paint only what shows.** Under bare rock the painter still mixed grass, sand and snow, laid a whole layer of strokes, blended
  the grounds a second time and read 17 heights for a Hill's crown. Leaving that out where rock covers all paid for the new stone.
- **Time on a graphics chip that nobody else is using.** Starts of one program differed by up to 3 ms on a Mac that also drew
  for other sessions, and by about 0.2 ms on a rented T4. The first cannot settle a limit of 1 ms, however many runs it takes.
