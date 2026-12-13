# Campaign members walked away from their target (2026-12-12)

A player campaign of three Riflemen beside a walled level-V city sent one into the city and the
other two 4 tiles back. Cause: `ScriptedBrain::campaign_plan` runs all of Hard's `plan_military`
pinned on the city, and the `press_strike` pass gave two members staging tiles for an
opportunity strike on another target. The leash then allowed any move ending within
`max(4, current distance)` of the city, so a unit standing next to the walls could still walk
4 tiles off. To the player it looks like the army scattering.

Fix: for a member at 50 health or more the leash is strict (a move never ends farther from the
city than the member stands), and a member whose move it drops goes at the city instead. A member
below 50 keeps the planner's move, so it can still pull back to heal.

- Replaying the recorded game with the fix: all three attack, the city falls the next turn with
  no loss (old code: one more turn, and one Rifleman kept walking away).
- Combat lab `--campaign-compare` (2,304 fights a policy): capture 69.8% -> 72.7%; at 2x force
  87.2% -> 87.5% with units lost 0.42 -> 0.43. Leashing hurt members too and sending them at the
  city lost 1.8 points of 2x captures; leashing everyone but never sending them lost the gain
  below 2x.
- The lab's `wander_orders` metric stayed 0 before the fix: its arenas have no second target, so
  it cannot see this. Test from a recorded game: `crates/ai/tests/campaign_leash.rs`.
- The lab crashed on master: a city emptied by fire can now be destroyed outright (rules 138),
  and `combat_lab.rs` indexed `s.cities[&city]` after it was gone.
