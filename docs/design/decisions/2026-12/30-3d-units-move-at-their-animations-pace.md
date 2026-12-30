## 2026-12-30: 3D units move at the pace their animation shows (#4152)

**Problem (the maintainer, playing on the 3D map).** Units crossed the map too fast. Their steps and attacks did not match what they were
doing on the board, and it was easy to miss what happened. Playback should still be fast.

**Cause.** The 2D map's timing drove the 3D figures: 280 ms a hex, and an attacker that was home again 252 ms after its blow. A soldier
takes one step a hex, so it ran at over 200 steps a minute, and slid home in the middle of its swing.

**Decision.** The two maps have their own pace, both defined at the top of `app/src/map/combatFx.ts`. The 2D map keeps its own exactly.

| | 2D (`FLAT_PACE`) | 3D (`SOLID_PACE`) |
| --- | --- | --- |
| A hex | 280 ms | 500 ms (120 steps a minute, a brisk march) |
| Time all the moves aim to fit in | 1.4 s | 2.0 s, longer when the shortest time for a hex needs it |
| Shortest time for a hex | none | 400 ms (150 steps a minute, a quick march) |
| An attacker goes in, stays, goes home | 118, 0 and 252 ms | 210, 100 and 550 ms |

- The longest move sets the time a hex for every unit moving with it. Without a fight that is the longest path of the turn. In a fight it
  is the number of movement rounds, and each queued engagement counts its own.
- Up to four hexes or rounds, everyone takes the full 500 ms a hex. Beyond that all speed up to fit in 2.0 s, but never go under 400 ms.
  So six take 2.4 s and eight take 3.2 s, and a one-hex move beside an eight-hex march also takes 400 ms.
- Moves with no fight use the same pace. Each unit stops after its own hexes, so a two-hex move no longer
  stretches to last as long as a longer one.
- An attacker stays at the enemy through the follow-through and is home as its swing ends.
- The pace is chosen when a turn's playback starts. Switching maps halfway keeps it, so sounds, notices and the camera stay in step. Replay
  uses it again.
- Orders never wait for playback, as before. The engagement queue keeps its own 8 second limit.

**What it costs.** Playback of 20 real fight turns, from five saves between turns 119 and 212:

| A hex | Middle turn | Longest turn | Middle growth | Largest growth |
| --- | --- | --- | --- | --- |
| 280 ms (before) | 3.9 s | 6.1 s | | |
| 420 ms | 4.3 s | 6.6 s | 0.4 s | 0.7 s |
| **500 ms** | **4.5 s** | **6.9 s** | **0.7 s** | **1.1 s** |
| 580 ms | 4.7 s | 7.1 s | 1.0 s | 1.5 s |

580 ms costs up to 1.5 s a turn. 420 ms is 143 steps a minute, still a hurry for an ordinary march.
