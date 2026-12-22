# The turn report names both sides of a fight (2026-12-22, #2475)

A battle line said "defender −35 health, attacker −12 health (65 health left)". The reader had to work out which side was
theirs, and whose health was left.

- Losses now go by name: "the Spearman −12 health, your Archer −35 health (65 health left)". The player's own loss is last,
  because the health left is theirs. Two units with one name are told apart by owner ("the Barbarian Spearman").
- The web (`format.ts::battleSides`) and Rust (`report/battle.rs::sides`) write the same words;
  `report.wasm.test.ts` compares them on random events. In the web, `hp` must keep the order of the text.
