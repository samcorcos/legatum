## 2026-12-29: 3D units: a man on a moving stone walks by passing his own foot (Refs #3745)

- The Spearman lifted his feet and still seemed to shuffle: on the screen his left foot led all the time, by 2.4 to 4.1 units. His own clip had the feet pass each other only as the
  second foot came back, and the renderer, which holds each foot where it stands, took that away. Lift is no sign of a step. Measure which foot leads, after what the renderer does.
- The stone carries him, so a foot that bears weight keeps its place on it. What can be seen as a step is the free knee and foot going past, to 1.9 units ahead on the right and 5.7 on the
  left. The two differ because he stands with his left foot ahead, and a foot that comes down has to come down where it stood.
- **Turn the hips about the hip he stands on.** The renderer holds that whole leg in the resting pose, so hips that sway leave a gap there. This way the gap went from 1.2 units to 0.7, though
  his hips move more.
- **A knee that comes up goes through the skirt.** The first try crossed it in 26 of 64 half rows, and small pictures showed only a brown spot. Count the leg's edges against the skirt's
  triangles. Hips tucked under by 5 degrees and a slightly lower path cured it, without a change to the mesh.
- A foot pitched about its ball puts its toes or its heel into the stone. Lift it by as much as that end sinks (`TOE`, `HEEL` in `spears.py`). The renderer mixes poses in a straight line, so what
  is clear in each row stays clear between them.
- `gait` with lifts at 1/16 and 9/16 needs a number of rows that divides by 16. 32 rows in place of 48 saved 16 KB, and the fastest turn from one row to the next is 15 degrees as written, 22 once the board has planted his feet (before: 22 and 24).
