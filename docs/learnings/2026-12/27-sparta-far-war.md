## 2026-12-27: Hard Sparta declared on a colony it had no army near (#3584)

- **What happened.** In a playtest, Sparta declared on Rome over a new size-1 colony nine hexes from Sparta's nearest city, never attacked it, and signed Peace five turns later. Rome's ally was drawn into the war.
- **Cause.** Hard Sparta plays Hard Rome's second-war routine (`rome_second_war.rs`). It takes the softest open city with one fit melee unit within ten hexes and replaces the priced plan with a Campaign worth 0. `rome_second_declaration` runs after every other war check in `plan_diplomacy` and pushes its own order, so the first-third staging gate there cannot stop it. Its own staging check (two fit melee within four hexes) applied only to Rome, because #423 kept Sparta as it was. In the traced game nobody stood within four hexes, the campaign forecast refused the city, and the priced plan was Peace on another front.
- **Why it gave up.** The second-war routine still refused Peace. `win_plan.rs` (`dogpile_peace`) accepted Rome's offer because Sparta was by then in more than one war; with that layer off, the replay refuses the offer.
- **Change.** The staging check applies to every people that plays the routine. The army marches up at Peace and declares when two fit melee are there. No new gene.
- **Evidence.** 2,048 paired six-player games with Sparta seated, on rules 179 (runs 52203693350 and 52203697058). A phantom war is one the declarer ends without an attack, a stolen Settler, a pillaged tile or a captured city. Sparta, wars declared on turns 25 to 100:

  | | Before | After | Change (95% interval) |
  | --- | ---: | ---: | --- |
  | Wars declared | 3,366 | 2,975 | -12% (-13 to -10) |
  | Phantom wars | 335 | 167 | -50% (-58 to -42) |
  | Phantom wars with no unit within four hexes of an enemy city | 150 | 20 | -87% (-92 to -81) |
  | Wars that took a city | 1,998 | 2,001 | 0% (-2 to +3) |

  Sparta won 374 games before and 401 after (+1.3 points, -0.3 to +2.9), so no strength change is shown. `human_bench.py` on merged master: `Gate: PASS`.
- **Other peoples.** In 1,024 games with random peoples (run 52203700166), the 12 others declared 5,417 wars by turn 100. 86 (1.6%) were phantom wars with nobody within four hexes, and 27 (0.5%) had the nearest fighting unit eight or more hexes away. They do often declare from far away (1,282 wars), but 1,061 of those are `snipe` plans to steal a Settler, and 97% of them strike.
- **Not covered.** The check does not weigh the victim's allies or our other wars. Two units within four hexes can still arrive after new Walls: the same game had such a war on turn 62, and the fix leaves it.
- **Method.** `WarRecord.attacks` in the `legatum-sim` seat report counts the attacks, stolen Settlers and pillaged tiles in each war the seat declared. Captured cities are counted apart, in `captures`, because a unit can walk into a city already at 0 health without a battle. A phantom war has both at 0, so any benchmark shows them. The first version counted battles only. It called every stolen Settler a phantom war, which put the other peoples at 16% instead of 1.6%. Replaying the recorded game with warm AI memory (`p881_trace`) reproduced every strategic order. Print the planner's own plan before and after each override: the final plan alone hides which routine chose the war.
