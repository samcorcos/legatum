# Biplanes that can't upgrade counted as guard Fighters

**2026-12-31, [#4418](https://github.com/samcorcos/legatum/issues/4418).** Hard builds up to 5 guard Fighters against enemy aircraft. Biplanes counted, because they were expected to upgrade soon. After Jet Engines a Biplane upgrades straight to a Jet Fighter, which needs Microchips. In two games on the live rules, 54 of 67 Biplanes that could have been upgraded waited more than 3 turns (median 27), mostly for Microchips. On 271 of 690 turns they hid a missing Fighter, with Machines to build one on every such turn.

**The change.** A Biplane stops counting when a city can build a better Fighter and the empire lacks the materials to upgrade the Biplane (`production.rs::guard_fighters_missing`).

**The result:** more real Fighters, no measured change in strength. [Run 52950847433](https://github.com/samcorcos/legatum/actions/runs/52950847433), 1,600 paired Hard games with 6 random peoples. Each seat played each seed once with the change and once without.

| | With | Without |
| --- | --- | --- |
| Wins | 1,608 of 9,600 | 1,592 of 9,600 (p = 0.62) |
| VP share per seat | 16.67% | 16.66% (p = 0.83) |
| Turns with a Biplane that can't upgrade and fewer than 5 real Fighters, of the turns when a city met every requirement for a Fighter except perhaps the materials | 9.3% | 13.2% |
| Average real Fighters on those turns | 2.80 | 2.59 |

- **The change failed its first test.** On three recorded human Bomber games, the rule set beforehand was no increase in strikes landed. They went from 15.4 to 15.6 a game over 96 paired runs (standard error 0.16). These games run without Industry, so they can't show the shortage of Microchips. The Byzantium and Inca runs were identical, but 9 of 32 Germany runs differed, and we didn't trace why. The hosted run is a separate test of strength on the live rules. It doesn't overturn this result. Check that a recording can reach a fault before using it as the test.
- **Known limit: each Biplane is checked alone.** Ten Microchips pay for one upgrade, but keep every Biplane counted. The hosted run measured this version, and its rule allowed no tuning afterwards, so it stays.
- **The target stays at 5.** It is a target for production, not a cap: later upgrades can take an empire above it. In December's paired tests, 5 Fighters let the bomber seat win 5 and 3 of 192, and 6 Fighters let it win 2 and 6 of 192.
- **To test an AI change that has no parameter,** switch it on for half the peoples in one commit and for the other half in the next, and compare the two (`legatum-ai-bench`, section 5). Wins with and without the change then come from the same games.
