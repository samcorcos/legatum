# 30 December 2026: an event told to both sides must hold only what both may know (#4135)

`GuardLeft` goes to the guard's empire and to the city's owner, and it carried the tile the guard went to. The game already hid that tile from the city's owner in `UnitMoved`, so the report gave it away. Clearing the tile for one reader would have told them the guard had died, because a missing tile meant that.

- Point such an event at a place both sides know (here the city), and let the filtered `UnitMoved` say where the unit went.
- Give each fact its own field. "No tile" must not also mean "destroyed".
- To place a unit, ask `tile_move_cost_for`. `Map::move_cost` covers land only, so it refuses Coast with Sailing and Mountains for the Swiss. A guard was disbanded that way.
