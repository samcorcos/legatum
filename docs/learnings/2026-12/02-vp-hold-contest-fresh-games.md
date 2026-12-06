# VP-hold city contestation acts in fresh all-Hard games and breaks more holds

The #453 candidate (Hard strikes the at-war cities whose held points sustain a rival's VP hold) does act in fresh games, unlike the recorded designer-seat cells where master already scores 100. Setup: 720 paired all-Hard games (8 seats, 48x32, default lobby, seeds 4530001-4530720), master 719cad89 (Rules 85) against the PR head 0258f95e with that master merged in locally, so the arms differ only by the PR. Both arms replayed through `crates/sim/examples/hold_contest_probe.rs`. A city "breaks" a hold when the holder's points in it exceed its margin over the target.

| Per 720 games | master | candidate |
| --- | --- | --- |
| Holds started / broken | 1175 / 277 | 1201 / 311 |
| Games with any hold broken | 165 | 194 |
| Strikes on hold-breaking cities | 368 | 582 |
| Hold-breaking cities taken | 38 | 66 |
| Holds broken on the turn such a city fell | 35 | 60 |
| Games won by VP hold | 720 | 719 (one capital win) |
| Mean length, turns | 200.6 | 201.1 |

Paired: 48 games broke a hold only with the candidate and 19 only on master (exact sign p = 0.0005). Per pair, more holds broken in 69 against 39 (p = 0.005), breaking cities taken in 32 against 14 (p = 0.011). 549 pairs were identical; the winner changed in 68. A temporary local log showed the city branch sending a force in 393 of 720 games (1,846 seat-turns, turns 120-311); every one of the 171 diverging pairs had one.

"Hold completed" cannot discriminate in all-Hard games: every game but one ends by VP hold in both arms (discordant 1 against 0). The candidate resets holds; it does not stop the eventual hold win, and games run about half a turn longer. Use broken holds and breaking-city captures as the outcome, and judge whether it stops a human leader in the hybrid gate.
