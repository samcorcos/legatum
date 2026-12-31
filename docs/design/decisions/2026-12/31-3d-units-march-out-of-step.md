# 3D units march out of step (2026-12-31, #4462)

**Problem.** Units that moved together lifted the same foot in the same frame, so they looked like copies of one toy.
`28-small-movements.md` says that neighbours never move in step. Standing units already followed it.

**Decision (agents').** Each unit has its own fixed offset in its march (`march::apart` in
`crates/render/src/board/march.rs`). It comes from the unit's number, so it is the same on every redraw, in a replay and on every machine.

- **Foot soldiers can be nearly anywhere in their step**, so one may lift the left foot while the next lifts the right.
- **Settlers, riders, chariots, elephants and gun crews differ by up to a quarter of a round.** Further apart, a Settler's
  or a Cavalry horse's feet would dart into place as it sets off or stops.
- **Steps are as long and as quick as before.** Feet match the ground as well as they did.
- **Wheels and tracks don't change.** They turn by the ground they cover.

**All units still leave and arrive at the same moment.** What differs from the first frame is which foot moves, and how. A later start would
have to be made up on the way, because fights, captures, camps, ruins, sounds, banners and the edge of sight all use the unit's place at
a given time. A one-hex move takes only half a second, so the unit would hurry, or the turn would take longer.
