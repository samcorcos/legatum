## 2026-12-27: On the 3D map a road is told from the ground by its dark banks, not by its colour

- **Seen:** a road of pale earth on its own is lost on dry ground and snow, and at zoom 0.6 it was gone everywhere. The 2D map's roads read at any zoom because they have a pale middle between two dark lines.
- **Changed:** `roaded` in `ground.wgsl` paints a pale bed between two dark earth banks. Neither is ever thinner than about a pixel. Wheel tracks and the grass between them show only near by (from 1.6 pixels a map unit).
- **A road bends with one place a hex.** `scatter::strays` says how far a hex's road is drawn aside in its middle, farthest on Hills. The shift fades out before the hex's edge, so the next hex's road, a town's gate and a bridge at the edge need to know nothing of it. The shader reads it from the byte that holds a town's square, which other hexes left empty.
- **One way, four readers:** `from_road` in `ground.wgsl` and in `scatter.rs`, `road_in` in `bridges.rs`, and a work's turn in `works.rs`. Change them together.
- **A clean text merge can still not compile.** Farms, and later mineral deposits, landed on master with new calls to `from_road` while this branch gave it another argument. Git merged both without a word. When a branch changes a function's arguments, search master for new callers before the merge.
