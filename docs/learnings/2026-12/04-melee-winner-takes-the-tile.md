# 2026-12-04: a retreating defender used to keep its tile from the winner

**What happened.** In a recorded turn-31 position a Spearman attacked an enemy Spearman that had been ordered to step away the same turn. The parting hit (G21) landed for 46 damage, the defender completed its step, and the attacker stayed on its own tile. The tile it won was left empty, which read as a missing advance.

**Cause.** `rules/movement.rs` step 5 treated any live hostile holder as still holding its tile for the round ("ordinary retreating enemies still hold their old tile this step"), so only a kill let a melee attacker in.

**Fix (rules 91).** The enemy the attacker targeted, when it is stepping away, becomes a dependency of the attacker's claim, the same link a departing friend uses. The existing fixpoint then decides it: if the defender's step succeeds the attacker moves in (0 moves left, as after any fight); if it is blocked, the defender holds and the attacker stays. A swap (meeting) is unchanged: both survivors stay.

**Gotcha.** The attacker's step is planned as `Step::Attack(Target::Unit(defender))` and the defender's as `Step::Move`; match on both so a third unit moving into the same tile still goes through the usual claim contest.
