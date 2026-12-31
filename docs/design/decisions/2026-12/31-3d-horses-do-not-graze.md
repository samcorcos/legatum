# Ridden horses don't graze on the 3D map (2026-12-31)

**Decision (lead agent for the 3D map; the user leaves the 3D direction to the lead).** A horse that stands still keeps its head up. We
tried letting it lower its head and graze now and then (part 1 of #3404), and it did not win a blind comparison with today's map.

**The rule, set beforehand.** Two judges, one Codex and one Gemini, see both films at play size without knowing which is new. Both must
prefer the new one. After a split, one repeat with fresh judges and the sides swapped decides.

| Round | Codex | Gemini |
| --- | --- | --- |
| 1: face hanging straight down | grazing, by 2 of 5 | today, by 3 |
| 2: face reaching forward, less often, not the Knight | grazing, by 3 | today, by 3 and 4 |

**Why it split.** Seen from above, a lowered head is hidden by its own neck. In round 1 it became a dark lump. In round 2 a horse that
faced the player had a long pointed wedge for a neck. The reins hung straight through the air and the rider didn't react. Codex found
that the horses made the map feel inhabited.

**It was neither too small to see nor too slow.** A head dropped about 15 pixels at play zoom in a 1000x600 window. In a late-game scene
with 81 ridden horses it added 0.05% to a frame, less than the difference between two runs without it.

**Before trying again.** Bending the neck at two joints is not enough. It needs a neck with more bones, slack reins and a rider who
leans or lets the reins out. A horse without a rider would avoid the last two. The branch `claude/3d-horses-graze` keeps the code at
6c7ff379c8, and `refs/pictures/3404` the pictures and a film.
