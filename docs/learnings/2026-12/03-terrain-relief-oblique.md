# Terrain relief must share the towns' oblique view (2026-12-03)

- A top-down hillshade (lit from the north-west, seen from straight above) looks wrong beside town art drawn at an angle: the map reads as two perspectives. `relief.ts` builds the height field top-down, then `project()` stands it up: each pixel rises by its height, nearer ground hides what is behind it (front-to-back column scan), and steep faces blend between the two pixels they join (filling with one colour left vertical streaks).
- Evenly spaced sine spurs around a peak read as a starburst or umbrella. Ridged noise sampled along the crest and stretched down the slope gives irregular, branching spurs.
- A relief patch takes tens to hundreds of ms (about 1.2 s for a 45-highland test map at 2 px per world px), so patches build in a worker (`reliefJobs.ts`, `relief.worker.ts`); old patches stay drawn until their replacements arrive.
- Forests read as forests only when each wood is one type (spruce-fir, pine, oak-beech, Mediterranean, scrub) picked from the land within two hexes; a per-tree species shuffle reads as a garden centre. Trees are sized against the town houses (about twice a house).
