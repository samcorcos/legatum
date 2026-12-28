## 2026-12-28: paint alone did not stop a turned hill reading as a pit

- **Symptom.** With the view turned by about 45 or 90 degrees, a hill on the 3D map still looked like a dent (#3422), although its paint was
  already pale on top and dark round the foot (`27-hills-that-read-as-pits.md`).
- **Measured.** One hill alone on flat land at zoom 1.25, eight turns, brightness of its far side minus its near side, out of 255. Below zero
  the far side is darker, as in a hollow lit from above. Before: -52, -82 and -60 on Desert at 0, 45 and 90 degrees; -34, -62 and -50 on
  Grassland.
- **Cause.** Two things from the same sun. The slopes take its light, and that outweighs the paint. The hill also throws its own shadow on its
  far rim, which leaves a black crescent there even when the slope light is weakened.
- **What changed.** Only where the sun shines from below on the screen, soft slopes lean the other way in the light and are lifted out of the
  hill's own shadow (`eased` in `ground.wgsl`). Now -27, -14 and -12 on Desert; -10, +2 and -5 on Grassland. Rock keeps its light, and the
  sides where the sun comes from above are as they were.
- **Weakening the slope light by three quarters was not enough.** At 45 degrees Desert only came to -57. Leaning much further, by 1.5, laid a grey smudge on Desert.
- **Held by** `a_lone_hill_reads_as_a_hill_from_every_side`, which fails without the change.
