# A move by nothing is not nothing on the 3D map

`map-3d (1 of 3)` failed now and then on "cancel an in-flight import and preserve fog, selection and anchors across retries": back in 2D the
camera stood at 1242.0000000000002 instead of 1242. The map checks 420 ms after a selection, or after a panel changes size, whether the city
is still clear of the panels. In 2D a city that is clear gives a move of exactly 0. On the 3D map the camera's new place comes from two looks
through the view, so the same city gives a move of one last digit, and a check for exactly 0 let it through as a glide. The test saw it
whenever the check fell between its two snapshots.

A check for "no move" on the 3D map needs a size (`MapCanvas.tsx`: a thousandth of a pixel). The test stays strict.
