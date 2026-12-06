# A pursuit stopped silently beside an escorted civilian

2026-12-05, #939, rules 102.

A melee attack on a Settler that stepped under its escort ended with the pursuer standing beside the
stack and a "followed but couldn't reach it" line, though it had moves left and the escort was at War.
The stop was deliberate (`g2_pursuit_never_attacks_an_escort_it_was_not_ordered_to_attack`): the G2
fix made an attack target the unit, not the tile, and an escort counted as "another defender". Read
as a player, the order was "go get that Settler", and an escort is what you fight to get it.

- The pursuit check in `movement_round` now lets a pursuer step onto its civilian target's tile when
  a hostile military unit screens it outside a city; the ordinary melee classification then attacks
  the escort. No new combat path: the winner advances and the existing capture takes the civilian.
- `finish_pursuits` runs before `end_engaged_orders`, so a pursuer that fought the escort still has
  its `attack_target` and would also report "Followed", contradicting the battle line. Suppress
  that line on whether the pursuer actually fought its target's escort (`Pursuit::fought_escort`),
  not on `engaged`: `engaged` only lists fighters whose opponent survived, so an escort killed in a
  contested advance (the pursuer wins but a third side's attacker keeps the tile empty) slipped
  through.
- A civilian that stepped into a hostile city stopped the pursuer with the same generic line; it
  now gets its own `MoveBlocked` reason ("took shelter in a city"), formatted as an orders line
  like the Outrider escape.
- `resolve_units` refreshes `moves_left` at turn start, so a test cannot starve a unit of moves by
  setting the field; use distance or terrain instead (a road through a Forest hides a Settler two
  tiles away: Forest blocks a straight line of sight, and the road keeps the Settler's moves).
