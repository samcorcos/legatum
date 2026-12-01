# The Walls of Constantinople need a bar table per level, not a multiplier

Rules 81 replaces Byzantium's Heir with the Walls of Constantinople ([#487](https://github.com/samcorcos/legatum/issues/487); the Heir is archived in `docs/archive/byzantine-heir.md`). The approved direction asks a strong contemporary army to breach them in about 3 to 5 turns in every era.

**A single multiplier on ordinary Walls misses the target at both ends.** The first draft scaled the ordinary bar (100 + 50 per level) by one percentage. At 300% to 400%, a Classical army needed about 9 turns and a Future army 2. The bar grows linearly with the level, but army damage grows faster with each era. The shipped bar is a table by level (`combat::CONSTANTINOPLE_WALLS_HP`: 300, 350, 450, 550, 900, 1250, 1750, 2300, 2800), set from measured damage per turn. A future change to unit strength by era needs this table checked again.

**The breach harness runs through `rules::resolve_turn`, not a damage formula.** `crates/core/src/constantinople_walls_tests.rs::siege` places 3 ranged units 2 tiles out and 3 melee units adjacent, all with Siege, against a population-8 Byzantine capital with no garrison. It reports the mean turns to breach over 16 seeds. A siege that fails counts as 16: the army breaks, or 15 turns pass. Two setup faults made every first run fail. The attacker had no city, so it was eliminated before its first shot. Unpaid upkeep then disbanded its units. The harness now gives the attacker a city and 100,000 Gold.

| Byzantium's era | Strong 3+3 | Weak 2+1 | One era behind | One era ahead | Big 6+6 |
| --- | --- | --- | --- | --- | --- |
| Classical | 4.5 | all fail | all fail | 2.0 | 2.0 |
| Medieval | 4.2 | all fail | 12.3 (9 fail) | 2.0 | 2.0 |
| Renaissance | 4.1 | all fail | 15.6 (15 fail) | 1.0 | 2.0 |
| Industrial | 4.0 | all fail | all fail | 1.2 | 2.0 |
| Machine Age | 3.8 | all fail | 7.3 | 1.1 | 1.5 |
| World War | 3.7 | 15.1 (14 fail) | 8.7 | 2.0 | 1.5 |
| Modern | 4.0 | 10.0 (1 fail) | 9.0 | 2.0 | 2.0 |
| Future | 3.0 | 6.0 | all fail | n/a | 2.0 |

The strong army meets the target in every era. A small or outdated army mostly cannot breach them at all. This is the turtle edge, and it stays open for review (see the PR).

**An era change must not repair the bar.** When the owner's era rises, the level rises too. An untouched bar (`walls_damage == 0`) stays full. A damaged bar keeps its current strength: the added levels arrive as damage, so the era change repairs nothing (`rules/cities.rs::constantinople_walls_turn`). Recovery is separate. Once 2 turns pass with no damaging hit on the city (`City::last_attacked_turn`), the bar mends 10% of its full size each turn. Breached Walls rise again at 10%.

**`UnitKind::ALL` indices are pinned.** Removing `HeirToTheThrone` from `UnitKind::ALL` shifted every later unit's index and failed `eras_tests::identifiers_renamed_in_rules_52...`. The variant stays in the enum, available to no faction. `crates/ai/tests/ui_rules.rs::ui_units` leaves it out of the UI rules, so the app has no Heir. A retired unit can leave a typed enum only through a save migration.

**Use your own git worktree when sibling agents share a checkout.** Another agent switched `/home/user/legatum` to its own branch between two commands. Two of this change's commits landed on that branch, and one was pushed. A separate `git worktree` with its own `CARGO_TARGET_DIR` avoided further collisions.
