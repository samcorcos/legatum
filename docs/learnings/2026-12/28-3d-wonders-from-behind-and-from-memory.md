## 2026-12-28: 3D natural wonders, seen from behind and on remembered land

- **A round foot still showed the hex.** The backs of the two falls came down at an even distance from the hex's sides, which reads
  as a hexagon from any height. Coves (`wonder_kit.py::coves`) now draw the foot in, unevenly, while the top stays where it is for the
  piece that stands there. Spurs past the hex's side were not built: a wonder keeps to its own hex.
- **Draw in the foot, not the whole slope.** Moving the slope in by the same amount cut into the ledge a piece stands on, and opened
  the ground behind the brow, so the falling water showed from the back. Coves fade out before the brow.
- **Where the foot draws in, the wonder's paint must end too,** or its own grass fills the cove and draws the hex again. The paint's
  cover now follows the foot (`wonder_kit.py::scree`).
- **Remembered land loses most of its contrast** (`washed` in `light.wgsl` mixes in 40% paper), so fine detail turns to grey at the
  normal zoom. What survives is a few large shapes that differ in lightness: a broad reef wall round a pale lagoon, a wide red rim round
  the Canyon. The remedy is in the wonder's own paint; `washed` stays the same for all land.
