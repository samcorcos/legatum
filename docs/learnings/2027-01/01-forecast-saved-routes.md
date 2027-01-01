## 2027-01-01: A refused shot can still stop a march (#5010)

- A unit with a route from last turn can attack without a new order. Counting only new orders made the forecast say a city would hold when two attacks would take it.
- `rules/units.rs::apply_unit_orders` clears the route before the engine checks the shot. Filtering out refused orders before checking which routes remain would put that unit back into the fight. The forecast now uses the original order indices to check both questions.
