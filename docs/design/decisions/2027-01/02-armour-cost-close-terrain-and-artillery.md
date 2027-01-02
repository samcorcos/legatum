# 2027-01-02 — Armour cost, close-terrain attack penalty, mounted vs. ranged, and Artillery range

Sam noticed that once the unit triangle ended at the Electronic Age (2026-10-20), tanks became strictly better than infantry per Production: they cost only ~28% more, moved faster (5–6 vs. 2–3), fought stronger, received full Hills/Fortify defense, paid no city-assault penalty, and cost less Gold upkeep. Equal-Production `crates/core` simulations confirmed that tanks beat infantry across open ground, rough terrain, chokepoints, fortified Hills defense, and city assaults — and also revealed that shutting off `+40% Mounted against ranged` stopped tanks from one-shotting Artillery and Rocket Artillery.

This decision supersedes the 2026-10-20 rule that removed all class bonuses at the Electronic Age and replaces it with four coordinated changes (#5321):

1. **Higher Production costs for post-triangle armour (~1.50× same-era infantry):** Tank `514 → 600`, Main Battle Tank `600 → 705`, and Autonomous Armour `700 → 830`.
2. **Armour close-terrain attack penalty (`−25%`):** All armour (`EarlyTank`, `Tank`, `MainBattleTank`, `AutonomousArmour`) loses 25% of base strength (rounded down, once per attack) when attacking in melee into a city (whether hitting city HP or a garrison in a fallen city), Hills, or Forest. Early Tank is included so upgrading Early Tank → Tank remains strictly monotonic (`44 → 48` in close terrain rather than `58 → 48`). Does not apply when defending, in meeting engagements, or to ranged shots.
3. **Mounted against ranged (`+40%` in melee) applies in every era:** Only the melee-against-mounted leg ends at the Electronic Age (`TRIANGLE_END_ERA_TIER = 6`). Mounted and armour units keep `+40%` when charging ranged units (still 0 under ranged fire), so Tanks one-shot Artillery in open ground (`132` damage) while Hills, Forest, or a city still shield guns from a one-shot.
4. **Artillery attack range `2 → 3`:** Electronic Age Artillery shoots 3 tiles (matching Rocket Artillery's range 3, with Rocket Artillery differentiated by its full era strength step), letting Artillery bombard cities from outside city-strike range and rewarding infantry screens and tank flank charges.

Future-era Combat Drone dynamics are deferred for a dedicated late-game pass once more games reach Future.
