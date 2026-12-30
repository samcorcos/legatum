## 2026-12-30: 3D units: two shorter steps a hex (Refs #3745)

- **The step count is pack data.** `gait.cycles` 1 means two steps a hex. A pack with `passes` needs no renderer change for it.
- **Only a whole round a hex ends in the stance.** With an odd number of steps in a move, the wrong foot is in front at the end and
  the feet slide back to rest: up to 10 units for the Scout, against 3.7 with two steps a hex. So one and a half steps is no middle way.
- **Legs keep an even pace, only the stone eases** (`unitPoses.ts`: `walk.elapsed` for the feet, `glideEase` for the ground). Two steps a hex are
  240 a minute all the way, and 300 on a move of five hexes or more. Easing both in a calculation gives false peaks.
- **The foot still slides over the ground, only less.** Share of the way, on two hexes: Spearman 92% to 80%, Scout 100% to 72%, Settler 101% to
  70%. A shorter step more often covers more ground than a long step once.
- **Bound a foot's reach by its own stance.** The Scout stands with a foot 10.4 out from the middle of the stone. A fixed bound of 9.5 for a
  bearing foot refuses a walk that stays inside where he stands.
- **Check the soles of the far copies too.** `tuck` pulls their corners inward and pushed one of the Scout's into the stone.
- **A knee solved from the hip's own axis flips when the leg is nearly straight.** Solve it in a frame that points the way he goes, and leave
  the leg a little slack (`bent` and `ROOM` in `walk.py`).
- **A gown can't follow both legs of a real walk.** Hung on each leg, it tears between them. Hung mostly on the hips, it sways and the feet
  show at the hem. Hung on the hips alone, the figure glides. Look at it in the running game: from that height the first gown, whose hem lay
  near the stone and reached past the toes, hid every step. A hem 1.8 higher and 1.6 narrower in front shows a foot at each one. The fall then needs its feet brought together, or a leg sticks out.
- Near the ground, count a heel that is up by 3 degrees as flat. Otherwise the foot rocks from one row to the next and floats between them.
- **The game draws the middle copy of a figure, even at the closest zoom.** Check a new walk in that copy, not only in the near one. A longer step
  carried a loose triangle of the Settler's old skirt out through her new one, at the front, and only the middle copy had it. The old walk
  had hidden it. Ask a depth test which triangle is drawn at the bad spot before reshaping the cloth: three new gowns did nothing.
