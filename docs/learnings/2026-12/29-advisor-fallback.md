## 2026-12-29: Check the advisor where it will land (#3896)

- At 720×600 on turn 117, an ordinary city margin ruled out the free edge for Report. Retrying without that margin can make the card move every frame if the centre is judged at a height calculated for the edge. Choose the height in the destination column, including when End turn shifts that column.
- The promotion picker had room for a card below it in isolation. The selected tile ruled out that height, so the actual fallback covered Siegecraft. Test the final rectangle against the ringed control.
- A trial click can scroll the picker clear. Hit-test both centres before any locator action and click by coordinates. For the map, sample after the 400 ms movement grace period and check a full second of frames. A single clear frame can occur mid-glide.
