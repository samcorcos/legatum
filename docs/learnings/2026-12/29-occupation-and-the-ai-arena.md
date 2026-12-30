# Occupation must not be read from the treaties, and the AI's arena must keep it (2026-12-29)

Three bugs found while making Limited wars the only rules (issue 4166). All came from asking the
wrong question about whether a city is occupied.

- **Treaties are taken out of the state while they resolve.** `limited_wars::settle` and
  `diplomacy::resolve_boundary` take `state.diplomacy`, so a check that reads it says "not
  occupied" halfway through a settlement. `is_occupied` and `legal_owner` read the setup
  (`legacy_all_war`) instead.
- **The Hard AI's battle look-ahead (`Arena::from_view`) turns `legacy_all_war` on** to drop the
  treaties. That also turned occupation off inside the arena, so Hard planned attacks under the old
  capture rule. Every unit test passed. Only a comparison of the same seeds against the beta showed
  it: 5 of 12 games ended on another turn. The arena now keeps the game's own value, and 180 of 180
  paired games match the beta exactly (Hard, six players, seeds from 4166001).
- **An empire that falls has no occupied cities left to find.** Rebels rise in cities it founded,
  not in cities still recorded as occupied from it.

When a change should only remove a switch, play the same seeds on both builds and explain every
game that differs before calling it equivalent.
