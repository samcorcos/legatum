## 2026-12-30: 3D units move at the pace their animation shows (#4152)

**Problem (the maintainer, playing on the 3D map).** Units crossed the map too fast. Their steps and attacks did not match what they were
doing on the board, and it was easy to miss what happened. Playback should still be fast.

**Cause.** The 2D map's timing drove the 3D figures: 280 ms a hex, and an attacker that was home again 370 ms after its blow. A soldier
takes one step a hex, so it ran at over 200 steps a minute, and slid home in the middle of its swing.

**Decision.** The two maps have their own pace, both defined at the top of `app/src/map/combatFx.ts`. The 2D map keeps its own exactly.

| | 2D (`FLAT_PACE`) | 3D (`SOLID_PACE`) |
| --- | --- | --- |
| A hex | 280 ms | 500 ms (120 steps a minute, a brisk march) |
| All the moves of a fight fit in | 1.4 s | 2.0 s |
| Shortest time for a hex | none | 400 ms (150 steps a minute, a quick march) |
| An attacker goes in, stays, goes home | 118, 0 and 252 ms | 210, 100 and 550 ms |

- A move of up to four hexes goes at the full 500 ms. Longer moves speed up gently, and never pass 400 ms a hex.
- Moves with no fight use the same pace. Each unit takes its own time, so a two-hex move no longer stretches to match a longer one.
- An attacker stays at the enemy through the follow-through and is home as its swing ends.
- The pace is chosen when a turn's playback starts. Switching maps halfway keeps it, so sounds, notices and the camera stay in step. Replay
  uses it again.
- Orders never wait for playback, as before. The engagement queue keeps its own 8 second limit.

**Why not slower everywhere.** The floor and the budget keep long marches brisk, so a busy turn grows by about a second and not by its
longest march.
