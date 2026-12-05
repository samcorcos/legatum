## 2026-12-03: The AI has one Gold ledger

- Hard (experimental)'s win plan (`search/win_plan.rs`, `refine_gold_spending`) kept its own `estimate_gold_spent`, which missed Buy a city, Buy a tile and Siege upgrades. With a queued 350-Gold Buy a city and 400 Gold it added a 120-Gold upgrade; the engine pays upgrades first and refused the city.
- Fix: it uses `air::planned_gold_spent`, the list of Gold-spending orders the air planner already used. A new Gold-spending order goes there only.
