# Check the bow from all six directions

In #3745 the Keshig held his bow across the horse on the march. From the southeast the bow was nearly end on. At the worst of the six headings, its tips appeared just 2.3 map units apart before perspective. Holding the bow forward and below the shoulder with less tilt keeps them at least 8.9 units apart through the 60 march poses. The right hand holds the reins, so the arrow stays in the quiver.

Check the join between a march and a shot on the skinned mesh. The last march row and the first strike row differ because one holds an undrawn bow and the other has an arrow on the string. At a completed move, `march::step` and `idle::kept` both give the standing pose full weight. An attack that interrupts a move can still switch poses mid-step.

The same camera can make a sabre or pistol appear to cross the horse's head even when the posed triangles miss. Lowering the head to separate the outlines made the neck almost horizontal at one point in the Cavalry cut. Both judges preferred the original cut close up. Check the whole action at play size before changing a pose to improve one frame.
