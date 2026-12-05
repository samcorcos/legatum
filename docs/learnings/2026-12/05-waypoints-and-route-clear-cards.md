# Shift+right-click stops and cards that keep the route visible (2026-12-05, #892)

- A stop-by-stop route needs no core change: `MoveUnitPath` with `stop_on_block: true` already walks an exact path and waits when blocked. The client only joins legs (`path.ts::joinRoute`), and each leg must be planned from the previous leg's end with the same `clears` set as a fresh route, or a leg through a friend that is sure to clear its tile is refused.
- The reach shading for the next leg must start from the route's end with the moves left there; reusing the unit's position and full moves shows tiles it cannot reach this turn.
- `placeCard` avoided the selected unit's tile but not the tiles between it and the target, so an attack card often lay across the route line. The fix passes the previewed route's tiles as soft obstacles and tries the sides facing away from the unit first; panels and the unit's tile stay hard obstacles.
