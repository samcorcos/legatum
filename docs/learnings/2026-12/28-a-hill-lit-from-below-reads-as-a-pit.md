## 2026-12-28: paint alone did not stop a turned hill reading as a pit

- **Symptom.** With the view turned by about 45 or 90 degrees, a hill on the 3D map still looked like a dent (#3422), although its paint was
  already pale on top and dark round the foot (`27-hills-that-read-as-pits.md`).
- **Measured.** One hill alone on flat land at zoom 1.25, eight turns, brightness of its far side minus its near side, out of 255. Below zero
  the far side is darker, as in a hollow lit from above. Before: -82 and -60 on Desert at 45 and 90 degrees; -62 and -50 on Grassland.
- **Cause.** Two things from the same sun. The slopes take its light, and that outweighs the paint. The hill also throws its own shadow on its
  far rim, which leaves a black crescent there even when the slope light is weakened.
- **What changed.** Only where the sun shines from below on the screen, soft slopes lean the other way in the light and are lifted out of the
  hill's own shadow (`eased` in `ground.wgsl`). Now +3 and 0 on Desert, +15 and +5 on Grassland. Rock keeps its light.
- **Shade on the sunny side of sand looked like grey rock.** That side is painted pale for warm light, and the light in the shade is bluish. Its
  paint now takes a little brown there, as the hill's other side has. A tint of 1.10, .97, .80 was orange; 1.06, .985, .89 matches.
- **One hill on its own hid a fault.** An earlier version also softened the unturned view, and its lone-hill numbers were better. In a real
  game it flattened whole ranges of hills in the view people use most. The light now stays exactly as it was at 0, 135 and 225 degrees.
  Judge a light change on a range of hills in a real game, not on the lone hill alone.
- **Check the angle in a picture script.** When we tested these hills, `live.sh` used drag pixels for the turn. Since #3822, the Linux
  launcher takes an absolute angle in degrees and checks it against `window.legatumMap.camera.table.turn`. The Mac launcher may still
  use drag pixels. Check the camera angle before comparing pictures across platforms.
- **Held by** `a_lone_hill_reads_as_a_hill_from_every_side`, which fails without the change.
