## 2027-01-02 A threatened city no longer lends its own soldier to a mission (#5444)

A mission takes only soldiers that no threatened city nearby needs. The check counted the soldier itself in the city's defence. Beside the city, the city looked safe and the soldier left. At the mission's place it no longer counted, so it was called back. In one recorded game an Aztec Pikeman walked this way for 12 turns, and the mission's garrison count started again each time.

`crates/ai/src/missions.rs::mission_soldiers` now lets a soldier leave only when every city it could help is safe without it. It decides one soldier at a time, so two can't both leave because each counts on the other. A soldier its city needs can still serve a mission at the place where it stands, but no other mission takes it.

In 17 recorded games, 13 had an AI soldier that went back and forth for 6 turns or more (33 cases). Most have other causes, so this change removes only the ones tied to a mission.

### Paired human benchmark (`tools/sim/human_bench.py`, the three modes run separately)

Master `3c4215fee4` with and without the change (`c3e22090b7`). **Each part: `Gate: PASS`.**

| Part | Master | With the change |
| --- | ---: | ---: |
| Proxy: Normal stops the scripted human | 16 of 16 | 16 of 16 |
| Proxy: the scripted human survives | 3 of 16 | 2 of 16 |
| Checkpoints held or won | 99 of 224 | 114 of 224 (16 gained, 1 lost) |
| of these, held-out checkpoints | 16 of 48 | 16 of 48 |
| Recorded games, `storm`: the attacker takes a city by the recorded turn (pooled, lower is better) | 59.0% | 59.0% |
| Recorded games, `race`: cities at turn 100 (pooled) | 4.8 | 4.8 |

All 16 gains are in one checkpoint, `war-sparta-next-door-t101` (0 of 16 to 16 of 16). The lost run is in `war-hollow-swiss-t76` (3 of 16 to 2 of 16). One position is not evidence of a stronger AI, so no general gain is claimed.
