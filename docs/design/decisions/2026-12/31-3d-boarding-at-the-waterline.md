# 2026-12-31: A unit boards its boat at the water's edge on the 3D map (#4464)

**Problem.** A unit that went aboard was a rider in one frame and a rowing boat in the next. The boat appeared with its middle on the water's edge, so half of its stone base lay on the beach. A boat that attacked the shore ran up the beach too.

**Decision.**

- The boat waits in the water just off the beach. The unit walks to it across the water's edge and fades out as it reaches the boat, which has faded in by then. Then the boat rows on.
- Landing is the same in reverse: the boat stops off the beach, the unit steps out and walks ashore, and the boat fades out behind it.
- Both follow only from how far the unit has gone on its way, so a move takes as long as before and can be stopped on any frame.
- A unit that wins a landing attack strikes from the water's edge on foot or on horseback, with its boat behind it.
- A boat whose attack does not take the tile stays off the beach, with its bow to the enemy.
- The health bar and badge pass between the unit and the boat over the water half of the step.

**Unchanged.**

- The 2D map.
- With Map animations off or reduced motion nobody is drawn on the way, so there is no half-boarded unit.
- Where only one of the two tiles is in sight, the unit is drawn as one piece, as before.
- The stone bases stay (#4521 replaces them), and every unit still uses the same rowing boat.

**Not chosen.** New models or a boarding animation for each unit: the walk they have already carries them aboard.
