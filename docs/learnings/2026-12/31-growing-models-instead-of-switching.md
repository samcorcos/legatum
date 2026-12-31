## 2026-12-31: A finer 3D model that grows out of the lighter one (#4543)

- Laying each fine corner on the coarse surface is not enough on meshes made apart from each other. On the unit packs, 22% of the triangles
  had no clean place to start, and filling the gaps more than doubled the corners. What works: draw the coarser copy along with the finer
  one while it grows. The finer one starts 0.04 units under it, and the coarser one ends 0.04 units under the finer one (`grow.py`).
- That alone leaves a small jump as the coarser copy goes: its flat triangles show wherever the finer surface dips. Pushing it further into
  the figure made the jump larger, because it came out on the far side of thin parts. What works: move the copy that hides back from the
  eye, in depth only (`HIDES` in `models.wgsl`), and inward by at most 0.4 of the thickness where it stands out past the outline.
- Only one of the two copies may go back at a time. The first try had both of them half way back in the middle of the growth, and the back
  of the shield and the inside of the tunic came out in front as dark marks for a few frames.
- A unit has to grow all at once. Some of its corners first began later than others, in a slow wave. The corners of one large triangle were
  then at different stages, and the two copies came apart at a bent elbow and at the hem.
- A triangle whose corners start on parts that lie apart grows out of a point, and leaves a hole until it is there. It has to be done by
  the middle, while the coarser copy still shows, and what shrinks into a point may begin only there (`growth_of_unit`). `grow.py` marks
  such corners, so a pack written before that has to be written again.
- The two copies must never lie at one depth: a unit that fades then shows both, and is twice as solid for a moment (`APART`).
- The contact shade reads the depth picture. While bits of both copies show side by side, it takes the steps between them for hollows and
  makes grey dots. Turning that shade off in a test showed it was the cause. What works: the hidden copy goes back four times as steeply,
  so that bits of both show for fewer frames.
- At a hard edge two faces meet in one place, and a corner there may start with the light of the wrong one. The whole edge then went dark
  half way. `grow.py` now takes the direction from the face that looks the same way.
- Corners that meet have to go the same way at the same time, also where a triangle that shrinks into a point meets one that moves on. Else
  the copy that shows opens there by up to 4 pixels. The contact shade takes the depth behind the gap for a hollow, and its smoothing makes
  a soft dark dot of it, far larger than the gap. `grow.py` gives all corners in one place one timing and one depth, and `close_check.py`
  measures the gaps.
- Tests that only looked at the start of each level passed all of this. `nothing_strange_shows_while_a_unit_grows` looks at every frame,
  in bent poses too, for colours that none of the copies has near there.
- A shadow from the lighter copy puts dark spots on the finer one wherever that lies a little lower: 10 to 15% of its sunlit surface has the
  lighter one within 0.3 units over it. So a grown unit takes its light from one unit nearer to the sun (`CLEAR` in `models.wgsl`).
- The mean change of a whole picture did not show that jump, because the moving ground is most of the picture. Compare two pictures of one
  view, just before and just after the change, and count the pixels that differ.
- A figure made of many small parts was split at nearly every corner, because the triangles of one part took their starting paint from many
  neighbours. The chariot has 966 parts: 31,932 corners became 57,622. With as few source parts as possible for each part, and a paint
  border that may shift by 0.3 units, they became 35,678.
- WebGPU promises 16 inputs to a vertex shader. A bending, growing corner uses all 16.
- `precompileHeavyShaders` in `mapSurface.ts` holds a second copy of the model layouts by hand. Change it with `models.rs`, or those
  pipelines are built twice before the first picture.
- A test must not compare the triangles of two views at different zooms: the scenery in view changes by thousands. Compare with a second
  board at the same zoom. A small test window also has a strong perspective, so a unit shows larger there than its zoom says.
