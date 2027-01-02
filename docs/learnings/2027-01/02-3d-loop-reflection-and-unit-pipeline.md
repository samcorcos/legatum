# 3D loop reflection: why small steps stalled (2027-01-02)

The maintainer found 3D units "not very good" and improving too slowly ([decision](../../design/decisions/2027-01/01-3d-units-need-a-new-method.md)). Many small changes each beat the previous version without reaching the finish of a current strategy game.

- **Known ceilings were repeated.** Returning to code-built human figures hit the same limit already recorded in [`2026-11/25-3d-unit-premium-look-source-models.md`](../2026-11/25-3d-unit-premium-look-source-models.md). Earlier trials also changed one layer at a time (body, materials, movement, or cloth) while leaving the rest weak, instead of testing all of them together on one foot soldier.
- **Narrow before/after comparisons hid flat results.** Tight single-subject crops and small gains over `master` kept passing panels without moving whole-screen views or full-speed motion toward 8 out of 10 beside Civilization VII ([quality bar](../../design/decisions/2026-12/31-3d-loop-raises-its-bar.md)). Multi-round polish driven by lead eye alone delayed spotting methods that gained less than a point in a round.
- **Clean test views hid late-game layout bugs.** Small walled Medieval towns with a through-road and a closed side lost half their houses inside the Walls ([#5236](https://github.com/samcorcos/legatum/issues/5236)) because isolated scenes did not show those combinations early.
- **Duplicated code and idle lanes slowed iteration.** Copying planner logic across eras, maintaining per-unit skeletons, and waiting on the graphics queue instead of batching processor work and cross-family reviews wasted capacity.

The updated process rules live in [`docs/ops/loops/3d-units.md`](../../ops/loops/3d-units.md).
