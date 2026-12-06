## 2026-12-04: A Found City refusal must not name a city the founder cannot see

- **Cause:** `check_found_city` runs on the full game state, so its "Too close to …" text picked the nearest city from every city in the game.
- **Evidence:** The host sends that text to an online guest from `validate_orders` during planning, and again in the `OrderFailed` event at turn end. A guest could walk a Settler next to fog and read the name and exact distance of a hidden rival city on each tile, even though `PlayerView` hides it behind `city_gap_blocked`.
- **Change:** Diagnostic text built from `GameState` is a fog leak like any other field: filter it by what the ordering player's view admits (explored, remembered or currently visible tiles), and fall back to wording that carries no hidden identity.
