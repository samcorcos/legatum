## 2027-01-01: The page must ask the 3D renderer where a land work stands

- **Cause:** the page put a resource icon on the north corner of a tile with a mine, because the 2D paintings left that corner free. The 3D renderer turns each
  work by sixths to keep it off roads, water and towns, so a mine often stood exactly there (#5030).
- **What changed:** `Board::work_sides` gives the middle and reach of each work's ground. It is right only after the next frame's first step has set the works
  out, so `mapSurface.ts` reads it once `get_ready` is done, not when the packet is sent.
- **Also:** a darker empire colour needs paler ink on it. `--on-player` was one dark ink for all. `theme.ts::inkOn` now picks by the
  colour really behind it. A first test measured an empire's bright colour while the city panel paints its darker shade, and passed at 2.3:1. Measure what is drawn.
- **Order of steps:** whatever keeps a mark on its own tile must come last. An icon that grew for a big deposit after that step pointed at the next tile when the view leaned.
