# Judge peace terms from a table of staged wars (2026-12-29, #4124)

- The AI's city treaties passed every test and looked sound in game totals. A table of staged wars (cities lost, turns at War, army of each side and of the neighbours, conquest points) showed five bad answers at once: a tired winner gave back its only conquest, a loser with 3.6 times the army signed three cities away on turn 4, a beaten empire signed its own end, a winner at 2 points gave everything back beside any neighbour, and neighbours of 2 and 16 armies got the same answer. `crates/ai/tests/settlement_table.rs` pins the answers now.
- The bad answers had one cause each, and none was the size of a weight: weariness paid for returning cities its own army held, the loser assumed it could win nothing back, and the price of a conquest ignored who would come.
- In 48 games a winner that held every city of an empire with two or more gave them all back in 14 of 18 wars. After the change it did so in none of 8.
- Compare builds from the same master commit. The first "beta off" check differed in 7 of 8 games because the baseline held an AI change (#4101) that the branch had not merged.
