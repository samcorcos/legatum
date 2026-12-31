# 2026-12-31: cutting the videos from the recorded clips

From cutting the five videos with `docs/media/src/video.mjs` (#4417).

- **Do not zoom into interface shots a little.** A slow zoom of 4% cuts off the edges of the panels: the ledger read "core ledger". Show the whole screen, or crop in far enough (about 2x) that no panel is left in the picture.
- **Keep captions on interface shots short.** The minimap and the End turn button take the lower corners. About 15 characters fit between them in a wide video.
- **ffmpeg marks colour only partly.** `-color_primaries` and `-color_trc` were ignored because the filtered frames said "unknown". End the filter chain with `setparams` for all four values.
- **Put the start quality of an output near its size limit in the storyboard.** Going over `maxMB` encodes every shot a second time.
- **One shot can be replaced in a finished video without encoding the rest.** Every shot starts on a key frame, so copy the parts before and after it and join them with the new shot. Give `-ss` the exact time of the cut: 40.001 instead of 40 moved everything after the join one frame early. Compare the packet checksums and timestamps with the old file to prove that nothing else changed.
