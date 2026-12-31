# 3D map: the Settler's belt ends and the lining of the gown (2026-12-31, #3745)

Seen close up, the two loose belt ends hung about half a unit below their straps, and dark patches came through the hem of the gown.

- Both faults were in the model, not in the skin weights: the gap was there in the rest pose.
- The lining followed each fold of the hem, so where the cloth bends between two folds the lining was outside it. The lining now hangs
  inside the nearest folds, 0.10 or more inside the gown in every row of every clip (least on the march, 0.108 at row 27).
- In the finest copy the belt ends meet their straps in every row. In the middle copy the ends part from their straps by up to 0.03 during
  the fall. That copy is drawn from farther away, where the gap can't be seen, so it was left.
- `tidy()` in `civil_modern.py` makes these corrections last. Made any earlier, `tuck()` fits the coarser copies to the corrected finest
  copy and moves corners by up to one unit in places that have nothing to do with the hem.
- Only positions changed: 214 corners in all copies, no triangle, normal, picture or skin weight. The close-up copy is built from this
  mesh, so it has to be built again after a change here.
