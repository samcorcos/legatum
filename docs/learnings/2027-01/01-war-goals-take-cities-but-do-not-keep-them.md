## 2027-01-01: War goals take more cities than Campaigns, but don't keep them in a hard war

Issue #4845, step 1: one goal ("take these cities") for the whole land army, planned by the AI empires' own army planner. Test A was written before the code. It failed items 3 and 7 after its one round of fixes, so nothing was merged. Campaigns (Beta) was [removed the same day](../../design/decisions/2027-01/01-campaigns-removed.md).

| Test A item | Result | |
| --- | --- | --- |
| 1. Never enters or attacks a city nobody named, never spends or promotes | 0 breaches in 105 games; the Allahabad army stays | Pass |
| 2. Against repaired Campaigns, 34 positions, 3 seeds | holds 36 named cities against 28, loses 70 cities against 76 and 519 units against 664 | Pass |
| 3. Germany, turn 242: holds 2 of 3 named cities at turn 265 | 0, 0 and 0 | **Fail** |
| 4. The seven attack battles | 7 of 7 | Pass |
| 5. Hills and rivers at twice the strength | 64.2% and 59.0%, against 63.6% and 57.7% | Pass |
| 6. Holds and asks once; direct orders win | tests pass | Pass |
| 7. Preview matches the host; planning no longer than one AI empire's turn | matches, also after a reload; median 9 ms against 3 ms in WASM, at most 49 ms (best of 4 calls) and 140 ms on the first call | **Fail** on time |

On the 16 positions nobody tuned on, it held 13 named cities against 7. It lost 37 cities there, against 35.

What we learned:

- **Attacking harder and keeping cities pull against each other.** Three changes made the army attack better: units left waiting join in when the army is twice as strong, rear units march to the front, and they gather five or six tiles out first. Each was tried with and without rules for keeping cities. No version that met item 2's bar on the tuning positions also held two German cities on every seed.
- **Captured cities fell with no friend near.** Often no friend was within two tiles, and the log listed no visible enemy unit within three. It left out aircraft and anything farther away, so it does not show that the player couldn't see the attackers (corrected 2027-01-01, #4919). The trial's seat also could not offer or accept Peace, so its wars rarely ended. Keeping a relief unit beside each city, sending one only when the garrison is hurt, and gathering the army there when nothing is left to take did not fix it. Stopping the attack while an occupied city was in danger worked best alone: at least two of the three cities held in 12 of 18 games. Alone it failed item 2 on the tuning positions (22 named cities held against 36) and failed hills and rivers; with the other changes it stopped working.
- **One position is not a measure.** Seeds barely change the German war. A version that held all three cities on every seed held two in only 8 of 18 games once the same cities were named in other orders. Vary the position before believing a fix.
- **Pinning the target is not enough.** `press_strike` still followed the planner's own strike target. That is the Allahabad bug (`../2026-12/12-campaign-leash-scatter.md`) again.
- **Checking an order's destination does not keep a unit out of a city.** A move can be routed through the city. A chase follows its target in once the city has fallen to 0 health. Only a check in `movement.rs::movement_round_cached` closes both.

Code, log and every variant tried: `git fetch origin refs/evidence/4845`, then read `evidence/README.md`.
