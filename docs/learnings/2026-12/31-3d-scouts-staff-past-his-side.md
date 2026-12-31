# 3D map: the Scout's staff passes his side in his blow (2026-12-31, #3745)

In his blow the Scout's staff went through his back and came out of his cloak. It now comes down past his right side. The checker finds no
contact with him, his cloak or his belt bags in the blow. The fork is within 0.7 of where it was at the hit (row 22 of 64), and the timing
is the same.

- The change is made in `scout_staff()` in `civil_modern.py`, after `tuck()`. That step fits the two coarser copies to two rows of the blow.
  With the change made before it, it moved 2,686 of their corners, by up to 1.27, although only an arm and the staff had moved.
- With the hand past his shoulder, the shortest turn swings the elbow over: 120 degrees of the forearm in two rows. The elbow is told which
  way to point instead. The upper arm now turns at most 43 degrees in two rows (75 before) and the forearm 63 (82 before).
- When he is hit, the staff's foot dips into the top of the ground he stands on (rows 8 to 13 of the hit). That was so before and is unchanged.
