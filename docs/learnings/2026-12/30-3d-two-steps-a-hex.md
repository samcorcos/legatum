## 2026-12-30: 3D units: two shorter steps a hex (Refs #3745)

- **The step count is pack data.** `gait.cycles` 1 means two steps a hex. A pack with `passes` needs no renderer change for it.
- **Only a whole round a hex ends in the stance.** With an odd number of steps in a move, the wrong foot is in front at the end and
  the feet slide back to rest: up to 10 units for the Scout, against 3.7 with two steps a hex. So one and a half steps is no middle way.
- **Legs keep an even pace, only the stone eases** (`unitPoses.ts`: `walk.elapsed` for the feet, `glideEase` for the ground). Two steps a hex are
  240 a minute all the way, and 300 on a move of five hexes or more. Easing both in a calculation gives false peaks.
- **The rim of the stone sets how far he can step.** A foot that rolls from heel to toe covers 14 to 15 units of the 31 in a step, against 7 to 11 for one
  that stays flat, with the hips at standing height. Share of the way the foot slides over the ground, on two hexes: Spearman 90% to 62%, Scout 100% to 61%,
  Settler 100% to 59%. Longer moves reach 55 to 57%.
- **Judge a walk from the front as well.** Blind judges liked the first version from the side, and not the Scout or the Spearman walking towards the camera:
  they seemed to squat. The feet stood as wide as at rest, and the Scout's knee followed his splayed toes 7 units aside and spread his skirt. Now the
  ankles go 1.85 either side of the middle, the knees point ahead whatever the toes do, and the hips stay at standing height with one rise a step.
- **A foot that turns far from where it stands shrinks as he sets off or stops**, because the renderer mixes the two poses. Keep most of his toes' own
  direction, and bring the heel up only after the first eighth of the swing (`SPLAY` and `HOLD` in `walk.py`).
- **Cloth that answers each step flaps four times a second.** Let it give against the rise of the body, and sway once in two steps.
- **Check the soles of the far copies too.** `tuck` pulls their corners inward and pushed one of the Scout's into the stone.
- **A knee solved from the hip's own axis flips when the leg is nearly straight.** Solve it in a frame that points the way he goes, and leave
  the leg a little slack (`bent` and `ROOM` in `walk.py`).
- **A gown follows the leg on its side, by less than half.** Given to whichever leg was nearer where she stands, front and back closed on each other when
  the feet changed places. Given by left and right, the hem swings ahead on one side and back on the other. Hung on the hips alone, the figure glides.
  Look at it in the running game: the first gown, whose hem lay near the stone and reached past the toes, hid every step. A hem 1.8 higher and 1.6 narrower
  in front shows a foot at each one. The fall then needs its feet brought together, or a leg sticks out.
- Near the ground, count a heel that is up by 3 degrees as flat. Otherwise the foot rocks from one row to the next and floats between them.
- **The game draws the middle copy of a figure, even at the closest zoom.** Check a new walk in that copy, not only in the near one. A longer step
  carried a loose triangle of the Settler's old skirt out through her new one, at the front, and only the middle copy had it. The old walk
  had hidden it. Ask a depth test which triangle is drawn at the bad spot before reshaping the cloth: three new gowns did nothing.
