# A frame counter must count submitted frames, not display refreshes

2026-12-20, PR #2299 (peer review by ChatGPT).

The first native-map readout counted every `CADisplayLink` callback as a frame. When the Rust renderer skipped a frame (no drawable: the surface was lost or out of date), it still counted. So a map presenting 30 frames a second with 33 ms gaps read "60 fps, slowest 17 ms". A frozen image could also read as smooth: if the game was closed, the last mesh kept being drawn.

The fix:
- `render` returns 0 only when nothing was submitted, and at least 1 µs otherwise.
- The counting moved into Rust (`FrameStats` in `crates/native/src/map.rs`), where Linux tests cover it:
  - only submissions count;
  - gaps are measured between submissions;
  - a skipped refresh still advances the one-second window, so a second of failures reads 0.
- When the shown game is gone, the screen hides the map and says so.

Apply the same rule to any performance probe: measure the thing you care about (frames handed to the display), not the loop that tries to make them.
