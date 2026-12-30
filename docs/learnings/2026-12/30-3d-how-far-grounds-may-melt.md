## 2026-12-30: How far one ground may melt into the next on the 3D map

- `grounds_at` in `ground.wgsl` weighs only the four hexes round a place. The falloff sets how wide the change is, and it cannot be much gentler than the `.0013` it has now: a hex that drops out of the four would still have a say, and its going would show as a straight step. At `.0013` the hex that drops out has about 1% of the colour. A wider change needs more hexes read for every place that is painted.
- A small step does nothing to see: `.0026` in place of `.0055` still traced the hexes at normal zoom.
- The ground's colours and the line round each hex are both in the stored paint. Changing their numbers costs nothing in a still view.
- What still shows hexes at normal zoom is the edge of what the seat can see now. That is information, and stays.
