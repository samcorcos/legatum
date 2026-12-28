## 2026-12-28: On the 3D map a road frays out where it ends, and a beach does not reach a road

- **Seen:** a town's only road ended on its square in a round stub, like a finger laid on the grass. A road that ends in open land already gave out into the grass.
- **Changed:** `course` in `ground.wgsl` lets a road in a town end the same way, over 9 units instead of 15, so that it still reaches in among the houses. The tint of a country follows, because it reads the same `course`.
- **Checked and left alone:** a beach's sand is painted after the roads and does not leave them out. Staged on Grassland one hex wide between two waters, the nearest a road comes to a shore, the sand still stops short of it: keeping it off changed fewer than 0.1% of the pixels, and nothing you can see. A road needs no rule for beaches.
