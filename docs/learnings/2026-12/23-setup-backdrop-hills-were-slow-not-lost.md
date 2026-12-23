## 2026-12-23: The setup backdrop's flat hills were slow, not lost

- The setup screens' backdrop sometimes showed flat brown and grey hexes after 9 seconds (#2840). The guess was a missed
  repaint. Timing the relief worker showed that every patch arrived and every load ended on the same picture, but only after
  10 to 14 seconds in a cloud container: ranges are built one at a time, from the top of the map down, and the largest
  (69 hexes) took over 4 seconds on its own. A screenshot at 9 seconds caught it part-way.
- The backdrop is painted at 0.3 pixels per world unit, but its relief was built at the game map's 2. It now asks for 0.5
  (`BACKDROP_RELIEF` in `app/src/map/WorldBackdrop.tsx`) and is finished about 2 seconds after it appears. The game map is unchanged.
- Tuning `buildReliefPatch` itself (skipping pixels that come out as zero, blurring row by row) kept every byte but saved
  only about 10%, so it was dropped: the cost is spread evenly over the pixels. Fewer pixels is what helps.
- Before fixing a "missing repaint", record when each piece arrives. One late screenshot can't tell lost from slow.
