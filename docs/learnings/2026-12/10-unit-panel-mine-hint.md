# Unit panel shortened the supply fix and lost "on one"

- **Date:** 2026-12-10
- **Refs:** issue #1463

`UnitImprovements.tsx::improvementReason` rewrites the engine's supply refusal into a shorter line. The short form said "claim an Iron deposit or build a Mine (+1)", which dropped the engine's "on one" and told a player with no Iron that a Mine anywhere would help. A Mine adds supply only on a deposit (`Deposit::supply()`), so with zero supply the line now names only the deposit, and with some supply it uses the engine's own words ("bring another Iron deposit inside your borders, or build a Mine on one (+1 Iron)"). When UI copy shortens an engine message, keep every qualifier that changes what the player should do.
