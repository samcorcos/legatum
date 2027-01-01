## 2027-01-01: Preview a withdrawal on the same map and turn as movement

- A unit that spent all its moves last turn can still move this turn. Use `PlayerView::next_turn_moves` for the budget, including a road laid since it last moved.
- A route can change when a distant border changes, even if every step this turn is visible. Compute exit distances on the mover’s map for both the preview and resolution. Check actual collisions in movement.
- Returning a city at Peace used the city sale code, which moved its garrison immediately. Transfer the city without moving the garrison so it can walk out in the next movement phase. The occupation and limited war tests cover the two boundaries.
