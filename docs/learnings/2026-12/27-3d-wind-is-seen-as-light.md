## 2026-12-27: A slow 3D wind is judged in pixels, and seen as light

- The first wind on the 3D map bent treetops by 8.5% of their height. On films at the page's 8 Hz it was smooth, with no step over 0.6
  of a pixel, but at normal zoom a crown moved only about one pixel in ten seconds. Nobody would have seen it. It now bends 14%, up to
  7 device pixels close up, where larger steps would show at 8 Hz.
- At normal zoom a gust shows more as light than as movement. Each plant's leaves turn slightly paler while the gust is over it, so a
  soft pale band crosses the wood. This costs one sum for each corner and no texture.
- Measure an ambient effect from a run of frames, not a still: divide each block's change in brightness by its horizontal slope to get
  its movement in pixels. The travel says whether it can be seen, and the largest step between two frames says whether it stutters.
- Skip the first frame of a film that starts with the clock at 0. Zero means "hold still", so everything snaps from there.
- A test that compares a moving board with a stopped one now also sees the plants. `small_board` in the board tests installs every
  pack by itself, so installing only one pack after it leaves nothing out. Start from `bare_board` instead, as
  `a_ruin_gleams_only_in_sight` does, and run the test before calling it fixed.
