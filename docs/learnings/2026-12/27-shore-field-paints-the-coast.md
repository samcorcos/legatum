# The coast is painted from the shore field alone (2026-12-27)

`crates/render/src/board/water.wgsl` (#3479) paints the 3D map's beach, sea and surf from the shore texture that the page
sends (`app/src/map/shoreField.ts`): distance inland and the share of shallow sea.

- The depth has its own, wider blur (`SHELF_SIGMA`) than the shoreline. With one blur for both, the edge between shallow and
  deep repeated the hexes. A wider blur reaches further, so the rectangle that is repainted for a new hex has to grow with it.
- A page stores its paint once, with the share of water in the alpha. The surf runs up the beach, where that share is nought,
  so a page marks the sand in reach with a share of .02. Without it a frame skips that sand and the waves stop at a line.
- The surf takes the way along the shore from texels one unit apart. A longer step would read land the seat does not know.
- Smooth noise on a square grid shows square patches once a threshold is put on it. Bend and turn the place first.
- River bits in the seat view run anticlockwise from the east, while the sides in `grid.ts` run clockwise: bit `d` is side
  `(6 - d) % 6`. A made-up test map that mixes them up shows rivers in broken pieces.
