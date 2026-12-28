## 2026-12-28: 3D natural wonders, seen from behind and on remembered land

- **A piece's base needs all the ground under it.** A base stands level on the highest ground below it (`Land::under`), so where the
  ground drops, the base hangs in the air, although the stand itself has not moved. The first version of this change cut coves into the
  back of both falls and lowered the ground under a Scout's base (10.8 wide) by up to 12.5. Checking the stand's own height did not
  show it. Vehicles, elephants and chariots have a base of 20, which reaches past the back of the hex. Now the ground under the widest
  base is never lower than before (`wonder_kit.py::held`), and `the_ground_under_a_piece_never_drops` checks it for every wonder, with
  and without roads, against `crates/render/src/board/stands.txt`.
- **A road moves the ground beside it.** Round the back of a wonder it lies as high as the ground does up to 3.6 along it
  (`Shapes::with`), so ground has to stay a little way past the base as well.
- **A round foot still showed the hex.** The backs of the two falls came down at an even distance from the hex's sides, which reads
  as a hexagon from any height. What can break that up without lowering the ground: spurs of rock that stand out of the slope
  (`wonder_kit.py::coves`, used to raise), and between them the map's own grass, which runs up the slope where the wonder's paint ends
  early (`wonder_kit.py::scree`). Past the widest base the foot itself still draws in. Nothing is built past the hex's side: a wonder
  keeps to its own hex.
- **Remembered land loses most of its contrast** (`washed` in `light.wgsl` mixes in 40% paper), so fine detail turns to grey at the
  normal zoom. What survives is a few large shapes that differ in lightness: a broad reef wall round a pale lagoon, a wide red rim round
  the Canyon. The remedy is in the wonder's own paint; `washed` stays the same for all land.
