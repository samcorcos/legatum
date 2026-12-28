## 2026-12-27: the 3D map's contact shade drew a black line round every hill

- **Symptom.** After the hills' own paint (#3521) and the contact shade (#3538) had both landed, joined hills had a nearly black outline and black folds.
  Each change had looked right on its own branch.
- **Cause.** Mostly the shade, not the paint. With the painted foot taken out, the line was nearly as dark. The pass darkens a place for anything that rises near it,
  so the bend where a hill meets the plain got a thin dark band all the way round.
- **What changed.** `contact()` in `finish.wgsl` also takes `.3 * distance` off what a place near by counts for. What rises gently hardly counts, what stands upright
  still does. The strength went from .45 to .6, so towns, bases and trees look as before. The painted foot stays on hills and is off on mountains.
- **Numbers.** Top against foot of a lone hill, in `a_hill_is_paler_on_top_than_round_its_foot`: 46.8 apart with the line, 10.7 with the new shade and no painted
  foot (too faint, and hills on snow get lost), 25.6 with the new shade and the paint. The limit is 24.
- **For next time.** Two changes that darken the same place need one picture with both in it before the second one lands.
