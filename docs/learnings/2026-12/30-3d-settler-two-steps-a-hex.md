## 2026-12-30: The Settler takes two steps a hex (Refs #3745)

- **What two blind panels said.** New walk against master's, at play size, in three headings. The Settler won all three with both judges. The Spearman and the Scout
  lost some comparisons in that trial, so only the Settler changed then. The Spearman and Scout later gained
  [two passing steps per hex](31-3d-foot-soldiers-two-steps.md) with a different walk.
- **A real stride gains a lot from the side. Shield, cape and tunic decide the other headings.** The Spearman's swinging shield seemed to pump and flip at the stop, and
  from behind his tunic hid the stride. The Scout's cape, blown aside to show his feet, stood out like a board and dropped at the stop. Hold the shield steady, and
  let cloth hang.
- **The step count is pack data.** The Settler swings each foot once per round and takes a full round per hex (`gait.cycles` 1).
- **Only a whole round a hex ends in the stance.** With an odd number of steps in a move, the wrong foot is in front at the end and the feet slide back to rest, up to
  10 units. So one and a half steps is no middle way.
- **Legs keep an even pace, only the stone eases** (`unitPoses.ts`: `walk.elapsed` for the feet, `glideEase` for the ground). Two steps a hex are 240 a minute all
  the way, and 300 on a move of five hexes or more. No judge called that scurrying.
- **The rim of the stone sets how far a figure can step.** A foot that rolls from heel to toe covers about 14 units of the 31 in a step, against 11 for one that stays
  nearly flat, with the hips at standing height. The Settler's foot now slides over 59% of the way on two hexes, against 100% before.
- **From the front, splayed feet and knees look like a squat.** Ankles close to the middle, knees ahead whatever the toes do, hips at standing height with one rise a step.
- **A foot that turns far from where it stands shrinks as the figure sets off or stops**, because the renderer mixes the two poses. Keep most of the toes' own direction,
  and bring the heel up only after the first eighth of the swing (`SPLAY` and `HOLD` in `walk.py`).
- **A knee solved from the hip's own axis flips when the leg is nearly straight.** Solve it in a frame that points the way the figure goes, and leave the leg a little
  slack (`bent` and `ROOM` in `walk.py`).
- **A gown follows the leg on its side, by less than half.** Given to whichever leg was nearer where she stands, front and back closed on each other when the feet
  changed places. Given by left and right, the hem swings ahead on one side and back on the other. Hung on the hips alone, she glides. Look at it in the running
  game: a hem near the stone that reaches past the toes hides every step. The fall then needs her feet brought together, or a leg sticks out.
- **The game draws the middle copy of a figure, even at the closest zoom.** Check a new walk in that copy. A longer step carried a loose triangle of the Settler's old
  skirt out through her new one, and only the middle copy had it. Ask a depth test which triangle is drawn at the bad spot before reshaping the cloth: three new gowns
  did nothing.
