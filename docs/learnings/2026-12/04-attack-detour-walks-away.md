# An attack's repath could walk the attacker away from its target

2026-12-04, rules 89.

**Symptom.** A Spartan Hoplite two tiles from Bern was ordered to attack the city. It walked one
tile back the way it came instead.

**Cause.** That turn the Swiss bought a Spearman in Bern; Bern's own Spearman held the city, so the
new unit appeared on the tile in front of the Hoplite. The confirmed route's first step was now a
hostile tile, so `movement.rs::next_step` dropped the confirmation and repathed "around hostile
units". The friend beside it was attacking in place (a hop cannot land on an enemy city), the other
tile at the same distance was a peaceful foreign unit, so the only route left started with a step
away from the city: a multi-turn detour, taken without a word.

**Fix.** An attack (onto a hostile city, or with an explicit unit target) whose repath starts with
a step farther from the target, while an enemy holds a closer tile, holds instead: it keeps its
order, needs orders, and reports `MoveBlocked` with `ENEMIES_IN_THE_WAY`. Detours round terrain
are unchanged (`attack_detour_tests.rs`).

**How it was found.** The uploaded game record holds the replayed timeline after a rewind; the
save's own timeline was gone, but re-issuing the attack order on turn 15 of the record reproduced
it (`resolve_turn` on the tape with one order swapped).
