# On the 3D map you can follow an arrow, and it brings no fire (2026-12-27)

**Decision (lead, issue 3484).** On the 3D map a volley of arrows or bolts is drawn at a size you can follow at normal zoom: shaded shafts
with a head and feathers, arrows on a high arc and bolts on a low, flat one. The two kinds look different in the air.

**Where they strike.** One shaft in three hits the struck piece. The rest come down in the ground round its base, quiver and stand there
for under a second. Each kicks up a little earth, or chips when it strikes a town. There is no flash and no glow: fire belongs to powder.

**Why.** At normal zoom the old shafts were a few pixels long and went unseen, while the warm flash where they landed read as an explosion.
Spreading the shafts round the base keeps the struck piece, its banner and the damage number in sight.

**What stays the same.** What is shown, and when, still comes from the one plan (`app/src/map/combatFx.ts`), and the 2D map is untouched.
This refines `25-combat-marks-on-the-3d-table.md`; the marks are in `app/src/map/combatFxTable.ts`.
