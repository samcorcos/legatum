## 2026-12-31: A finer 3D model that grows out of the lighter one (#4543)

- Laying each fine corner on the coarse surface is not enough on meshes made apart from each other. On the unit packs, 22% of the triangles
  had no clean place to start, and filling the gaps more than doubled the corners. What works: draw the coarser copy along with the finer
  one while it grows. The finer one starts 0.04 units under it, and the coarser one ends 0.04 units under the finer one (`grow.py`).
- That alone leaves a small jump as the coarser copy goes: its flat triangles show wherever the finer surface dips. Pushing it further into
  the figure made the jump larger, because it came out on the far side of thin parts. What works: move the copy that hides back from the
  eye, in depth only (`HIDES` in `models.wgsl`), and inward by at most 0.4 of the thickness where it stands out past the outline.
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
