## 2026-12-02 — Teaching players how to support a city

Updated on 2027-01-01 for [defenders waiting beside a garrison](../../design/decisions/2027-01/01-waiting-city-defenders.md).

- Order a military unit to move into its own garrisoned city. Once it can take the last step, it waits beside the city. It can help against an assault in that round or a later round of the turn. An attack on the supporter cuts its support for that round.
- A regular move order continues. Giving support resets the count. Two turns in a row without giving support end the order. A confirmed route set to stop when blocked still stops on the first block.
- The advisor gives support priority because the city could fall this turn. It skips a unit that is already following the order.
- Before this change the player had no way to discover it: the map hover over your own garrisoned city shows a selection ring, the tile card's reinforcement note returned null for a garrisoned city, the report called a quiet-turn support "blocked", and the Guide never mentioned support. On touch, a tap on a tile with your own unit selects that unit, so support needs Move or attack first.
- Chokepoints: support exists only for cities. Holding a field tile the same way would be a new rule.
- The support tip follows the AI plan. For a reliable test, put a military unit beside its own garrisoned city, give three enemies a clear route to it, and check the plan for a move into the city. See `normal_defense.rs::supported_defence_orders` and `advisorTips.ts::supportMove`.
