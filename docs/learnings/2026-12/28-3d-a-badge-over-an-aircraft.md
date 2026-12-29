## 2026-12-28: 3D units: an aircraft's badge hangs over its reach, not over one height

- An aircraft on its rod reaches 20 units out and only 31 up. How high that shows depends on the view: from above, its tail or wingtip comes far higher
  up the screen than its cabin does. One height for its badge (41) left it 3 to 30 px under the badge low on the screen at zoom 1.25 to 4.8, and up to 47 px from straight above (#3728).
- The badge now clears the highest of three rings round the rod (`AIRCRAFT_REACH` in `tableMarks.ts`), as it already did for the men on the War Elephant. The
  rings are the same on every side, so the badge doesn't move as the aircraft turns.
- With the table turned so that one hex lies straight behind another, any piece's badge covers part of whoever stands there: up to 43% of a man at zoom 1.25, for a man's
  badge as for an aircraft's. That is the whole badge, so a test that allows
  as much as a man's worst allows everything: hold one known case to a number instead (the aircraft behind two units, table at -30: under 20%).
- The Drone Swarm flies on a rod too, but had the badge height of a tank.
- `tableMarks.test.ts` measures every aircraft pack against the rings, so a larger model says that it needs a larger ring.
