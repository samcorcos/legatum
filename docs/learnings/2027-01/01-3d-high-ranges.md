## 2027-01-01: Scanned rock on the 3D map's high ranges

- **A scan gives rock that noise did not.** Cracks and flat faces cut by formula still looked like lumps at 2.4x. The slopes of a real cliff,
  laid on from the sides and added to the sun's light, look like stone. The same scan also has to move the ground, or the outline stays smooth.
- **Pages are painted flat, so a texel on a steep face covers a long strip of it.** Anything painted by its place on the map alone is drawn
  out there. Use the height as one direction, and give the picture's reads the true change across a texel (`scanned` in crag.wgsl).
- **River sand and grass must stop at a steep wall.** They go by how far the water is, seen from above, so they ran up the wall as streaks.
- **In the land's rock channel, 127 is whole bare rock and more than that is snow.** The boulders where a river springs were written as 255, so
  on a mountain they were a pale streak of snow low on its side. Code that only wants stone stops at `STONE` in land.rs.
- **A shader may read 16 pictures on WebGPU, and the ground's already does.** Count them before adding one. What only the page paint reads goes
  in a group of its own (`rock` in ground.rs).
- **`precompileHeavyShaders` in mapSurface.ts holds a copy of the pipeline layouts of `Ground::new`.** With the new group missing there, the
  browser refused the two page pipelines without a word, and a first visit stood still for 7 to 8 s while they compiled. A warm shader
  cache hides this: time a start with an empty `MESA_SHADER_CACHE_DIR`. `board/warmed.rs` now
  fails when a shader of that list reads something its layout leaves out.
- **`HIGHEST` in view.rs also fitted the sun's picture.** Raising it moved the edge of every shadow on the map by a fraction of a texel. The sun
  now has its own number, `FITTED` in light.rs. A pixel comparison with master found this; drawing is repeatable, so any difference is real.
- **Count a rule for looks on generated maps before fixing its numbers.** `mapgen::generate` makes 150 maps in a second. Only 9% of ranges
  touch Tundra, so a kind "for cold country" by Tundra would almost never show. The row of the map does it.
- **The middle of the hex behind a range lies between two summits,** so a range 20% taller hid nothing there at the usual lean.
