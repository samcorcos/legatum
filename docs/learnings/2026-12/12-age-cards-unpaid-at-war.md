# Hard AI left ready Age cards unpaid for 50 turns because it was always at war

Date: 2026-12-12. Source: a recorded human Byzantium win on Hard (rules 139, turn 191, 12 of 10 VP, five Hard AIs), replayed with 0 hash mismatches on its own engine.

## What the human did

- Never declared war before turn 179. The smallest army on the map from turn 50 to 90 while founding 10 cities by turn 100 (the Hard AIs had 3 to 7).
- Banked Gold (about 1,800 at turn 150 against under 700 for any AI), then bought Bombers.
- A points burst: 5 VP at turn 170, 12 by turn 184. It paid four open Age cards (Emigration, Triumph, Levy, Treatise) one a turn and took India's capital and faction goal from the Mongols, who had conquered them.

## What the AI missed

A per-seat probe of `objective_progress` (`ready`, `blocker`) every 10 turns showed the strongest rival, the Mongols, holding a ready Levy from turn 130 to 180, a ready Emigration from 161 and a ready Triumph from 170, and paying none; Egypt held two ready cards the same way. `age_cards.rs` paid a Levy and an Emigration only at strict peace (or, for Emigration and Triumph, with an army 150% of every reachable neighbour's), and the Mongols were at war with someone on almost every turn. With those three cards they would have been near 9 VP before the human's burst, and the coalition (which formed only at turn 181, at the human's 10 VP) would have had a real race to read.

`city_threatened()` alone is too strict a war test for a large empire: some enemy unit is within the threat radius of some city on most war turns (the Mongols had 1 to 5 of 8 to 11 cities "threatened" from turn 149 on). Summed enemy threat against our own military power separates a skirmish from a siege.

## Fix and measurements

Hard pays a ready Emigration, a Triumph whose veterans are at most 10% of its military power, and a Levy that idles at most 35% of its soldiers, at war, during a war with a neighbour (no neighbour at peace massing at its border; at peace the old checks apply), while summed enemy threat near its cities is at most 25% of its military power (`age_card_war_share`, `levy_war_share`, `WAR_PAY_THREAT_PERCENT`).

- The human's own orders, replayed (`hill_suite --mode hybrid`) from turns 130, 150 and 170 against the fix, 64 runs each: AI VP up at every branch (Aztecs +1.5, Egypt +1.0 to +2.0, Mongols +1.6 from turn 130), AI wins 8 to 16 of 192. The stand-in for the human never reproduces the burst, so the human seat wins none in either arm.
- First version (`!city_threatened()` as the war test) raised the smaller AIs but not the Mongols: their cities were always "threatened".
- Held out (not traced): the recorded human Inca win (turn 182) replayed from turns 120, 140 and 160: neutral to slightly up for the AIs (India +0.7 VP from turn 120), human wins unchanged (35 of 64 from turn 160).
- Peer review: the first cut's war test never checked that a war existed, so at peace a massing neighbour (not counted by `city_threatened`) no longer blocked a Levy. Now the exception needs a war with a neighbour and no massing. Re-measured: AI wins against the human's replayed orders stay 16 of 192 (the turn-130 Mongols gain shrinks); see the PR for the gate and census.
