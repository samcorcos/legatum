## 2026-12-27: Cliffs and falling water on the 3D tabletop

- **A cliff has to be a model; the ground can't be one.** The board samples its ground one map unit apart, so a drop of 15 units in
  the height field comes out as a ramp several units wide with its paint smeared down it. That was Victoria Falls until now. The cliff's
  face is a ribbon of triangles along a line; the ground is lowered by about 1.5 units all along behind it, and a strip of the
  land's own paint (`extra.z` at 255) covers that gap from the brow back.
- **Moving water in a model needs no textures.** `extra.x` says how a corner is painted (falling or flowing), its texture place
  becomes its place on the strip, and the row that gives a town its fires marks the whole model as water (`wonders::WATER`). A remembered
  or paused wonder gets a clock of 0, so it stands still but looks the same.
- **No `fwidth` inside a branch that depends on the corner.** WGSL refuses derivatives in non-uniform control flow. The size of a pixel
  comes from `clip.w` and `board.reach.w` instead.
- **Soft puffs need no soft-depth pass.** Give the whole quad the depth of one place a little nearer than its middle. Then rock behind
  it never cuts it with a straight line, and rock in front still hides it.
- **A wonder can be rebuilt without rebuilding its pack.** `wonder_kit.Pack` reads the published pack, replaces one wonder and
  writes the rest back unchanged. A taller paint sheet rescales the others' texture places to within rounding.
