# A pursuit stopped silently beside an escorted civilian

2026-12-05, #939, rules 101.

A melee attack on a Settler that stepped under its escort ended with the pursuer standing beside the
stack and a "followed but couldn't reach it" line, though it had moves left and the escort was at War.
The stop was deliberate (`g2_pursuit_never_attacks_an_escort_it_was_not_ordered_to_attack`): the G2
fix made an attack target the unit, not the tile, and an escort counted as "another defender". Read
as a player, the order was "go get that Settler", and an escort is what you fight to get it.

- The pursuit check in `movement_round` now lets a pursuer step onto its civilian target's tile when
  a hostile military unit screens it outside a city; the ordinary melee classification then attacks
  the escort. No new combat path: the winner advances and the existing capture takes the civilian.
- `finish_pursuits` runs before `end_engaged_orders`, so a pursuer whose fight left the escort
  standing still has its `attack_target`. Without the `engaged` check it would also report
  "Followed", contradicting the battle line.
- `resolve_units` refreshes `moves_left` at turn start, so a test cannot starve a unit of moves by
  setting the field; use distance or terrain instead.
