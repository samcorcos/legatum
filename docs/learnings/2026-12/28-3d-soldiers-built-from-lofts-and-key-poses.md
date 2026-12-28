## 2026-12-28: 3D soldiers built from lofts and key poses (#3745)

`tools/art/tabletop/units/pike_figure.py` makes a soldier's clothes, armour, hands and weapon as smooth tubes and shells round the old joints,
and his strike and fall from key poses. `pikes.py` uses it for four units. Faces, stone and walk stay from the old packs.

- **New shapes were smaller than repairs.** Torn plate and sleeves came from thinned-out sculpts, and paint could not hide them. Each part
  now has its own patch of paint, shared by all three copies. The packs went from 0.85 to 1.08 MB each down to 0.59 to 0.70 MB. Count them after
  `idle.py`, which adds rows.
- **An arm that can't reach spoils more than its own row.** `idle.py` finds each joint by fitting it over all the rows. One row with a hand
  0.1 short makes it fail with "has no joint". `pike_figure.py` lists every miss by clip and time, and refuses to save a final pack with one.
- **A model must not shoot its own arrow.** The map draws the shot. The Crossbowman's own bolt flew 157 units as well, so two were seen.
  Now the string pushes it on and it shrinks to nothing at its point. Hide a thing first and move it later: the map blends between rows, so
  one that shrinks and moves in the same step is seen flying back to his belt.
- **Work a tool out from what touches it.** The Crossbowman's hook hung 3 units behind the string he seemed to pull with it, which looked
  right from the front. Now the bow's lean, the string and how low he squats are worked out from the hook, row by row, and the builder
  stops if the string leaves it by more than 0.1. Look at such a contact from the side, and measure it.
- **Then measure what the tool passes through.** The first cure put the stock through his chest. Bending over a bow does that: he keeps his
  back straight, squats, and the hook hangs on a strap. Counting where the stock's edges cut the triangles of hood, coat and legs, and
  letting a small random search move the poses, found a clear way in minutes that hours of posing by eye did not.
  Count the **whole** tool against **everything**, at quarter rows too: with only the stock measured, the bow's limbs still cut his leg and
  the shield, and the stirrup dipped into the stone. Count the legs against the skirt in the same run, or the cure moves the hole there.
- **A bolt that waits in a belt case is not held.** In `idle.py` it goes with the parts that follow the body, not with the hand's.
- **Polished plate needs a painted reflection.** Shaded grey reads as clay under the map's light. A light sky, a dark band at the horizon
  and a glint, chosen by the way the metal faces, make it steel.
- **A knee needs to be told where forwards is.** `pike_figure.py` bent a leg towards where its knee stood at rest. With a foot far behind the
  hips or a body leaning back, that side turns over: legs bent backwards in all four walks and falls, and two reviews and many film sheets
  missed it. The key `ahead` bends knees the way the toes point. `app/src/map/tableStrike.test.ts` (no bone turns over 70 degrees in one row)
  found it, so run that test for every changed pack, not only `tableMarks.test.ts`.
- **Do the same count for every unit and every clip.** Only the crossbow's strike had been counted. The pikes went through a leg in the walk, the
  fall and on the way down, and the crossbow and shield through his legs in the walk. A shift of one unit cured each walk. A dropped shaft
  has to go out past the leg before the knee comes up. A bow has to be on the ground before a foot slides over it.
- **Count the legs against the skirt in every unit's fall too.** The Tagmatic Soldier's thighs came up through his lamellar skirt as he sat
  down, and stayed there. Three things cured it together: his feet slide forwards as he falls, the skirt follows the thighs from higher up
  (`drop` in `pike_figure.py`'s `shell`), and it stands a little further off them.
