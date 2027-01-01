## 2027-01-01: Playback in two parts needs a hand-over rule for tiles

- **Cause:** the player's own fights play one after another, after every other move. A unit that marched and then fought was held back whole, march included, while a rival who entered its old tile later in the turn walked there with the other moves. Both stood on one tile until the fight's turn came (#5030).
- **Evidence:** the 130 recorded views in `recordedFights.test.ts` had 9 such meetings on the 3D map and 11 on the 2D map. Now neither map has one where two units stand on the same tile.
- **What changed:** `combatFx.ts::handOver` splits a march between the two parts. Steps that free a tile play with the other moves. A follower onto a tile whose holder fell in a queued fight walks up to it, waits, and enters after the fight.
- **Cost:** the queue never ends later in any recorded view. In three of them one follower walks on for up to 0.5 seconds after it.
- **Skipping:** a skip starts every waiting fight at once, so a unit whose march is split had both halves playing together and jumped a hex. `skipQueue` now holds such a fight until its units' first half is over. A test that looks only at units standing still cannot see this: check that each march starts after the one before it has ended.
