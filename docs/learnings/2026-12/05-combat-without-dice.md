# Combat without dice: what assumed the roll

The 80-120% damage roll was in the first engine commit (2026-09-26), copied from Civ 6, and no decision ever revisited it. Rules 103 sets `combat::ROLL_MIN = ROLL_MAX = 100` and drops the RNG draws in `rules/battle.rs` (fight rolls and the city shot). The roll constants and the `roll_pct` parameter of `combat::damage` stay for now so the forecast and AI loops compile unchanged (each loop now runs once); a later cleanup can remove them.

- **Forecast means moved up by about 1.** The old expected damage was the integer mean of `base * roll / 100` over 41 rolls, each rounded down, so it sat about 1 below the base damage. Hand-checked forecast tests moved by exactly 1 (29 to 30 for even Spearmen).
- **AI margins built for the roll.** `door.rs` `DOOR_KILL_MARGIN` (115% of the target's HP in expected damage) was a margin against low rolls; with exact damage it blocked a certain kill (a 30-damage Archer shot on a 30-HP Spearman), so it is now 100. AI code that reads `ROLL_MAX` as the worst case now reads the exact damage, with no edit.
- **Tests tuned to seeded rolls.** Scenario tests whose story depended on a particular roll (a relief unit that "holds on 5 HP") needed new HP values; tests of "a possible kill" become tests of a certain kill.
- **Disk:** a debug and a release workspace build together pass 50 GB; use one profile (release) for the full suite and repin.
