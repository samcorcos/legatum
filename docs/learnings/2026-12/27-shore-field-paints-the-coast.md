# The coast is painted from the shore field and known land (2026-12-27)

`crates/render/src/board/water.wgsl` (#3479) paints the 3D map's beach, sea and surf from the shore texture that the page
sends (`app/src/map/shoreField.ts`): distance inland and the share of shallow sea.

- The depth has its own, wider blur (`SHELF_SIGMA`) than the shoreline. With one blur for both, the edge between shallow and
  deep repeated the hexes. A wider blur reaches further, so the rectangle that is repainted for a new hex has to grow with it.
- A page stores its paint once, with the share of water in the alpha. The surf runs up the beach, where that share is nought,
  so a page marks the sand in reach with a share of .02. Without it a frame skips that sand and the waves stop at a line.
- The strokes of the sand and the sea run along the shore. They take that way from reads one map unit to each side (half a
  texel). A longer step would read land the seat does not know. The surf also checks nearby known land to keep the wash off cliffs and ice.
- What has to be painted again for a new hex follows from the samples the hex owns (`bounds` in `coastGrid`), not from its
  outline. At the map's edge it owns samples well past itself. A rectangle from its outline left the depth there a little
  different with the order of exploring.
- Smooth noise on a square grid shows square patches once a threshold is put on it. Bend and turn the place first.
- River bits in the seat view run anticlockwise from the east, while the sides in `grid.ts` run clockwise: bit `d` is side
  `(6 - d) % 6`. A made-up test map that mixes them up shows rivers in broken pieces.
