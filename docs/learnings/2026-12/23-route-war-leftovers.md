# Route leftovers: attacks on a War declared this turn, and a Settler's right-click (#2779)

- A "route that ends in an attack" is not always a route. Declare War on a team at Peace queues the attack as a plain
  `MoveUnit` (`moveSelected` issues it without planning), so for a target two or more tiles off `waypointRoute` returns
  null and Shift+right-click fell to `moveSelected(to, true)`, which replaced the attack with no message. Ask the
  question of the queued order itself: `commands.ts::queuedAttack` / `legatum_client::unit_orders::queued_attack` (the
  unit's queued move or route, its end checked for an enemy with this turn's queued Wars in force). Every Shift path
  (`addWaypointSelected`, the `MapCards.tsx` preview, `marks.rs` reach and route, the iPhone's `add_stop`) now asks it.
- The Rust map planned the queued order on the plain view, where the target of a War declared this turn is at Peace:
  a city or a unit inside their closed borders gave no route at all, and a unit in open ground a plain move with no
  attack end. With no tap or drag, `marks.rs::unit_route` now plans on `diplomacy::with_queued_wars` when it returns a
  view, as `MapCards.tsx` plans on `warView`. A tap or drag still plans on the plain view, as `moveSelected` orders.
- `pointer_intent` gives a civilian `None` on a foreign unit's tile, and `map_tap` turned `None` into Select. The
  ordinary map's right-click goes straight to `moveSelected`, which queues a move there (a plain `MoveUnit` when no
  route leads there, for the core to block at resolution). `map_tap` now does the same for a civilian with `now`; a tap
  (the iPhone's only kind, `now = false`) still selects the unit there.
