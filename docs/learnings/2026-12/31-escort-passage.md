## Test both the order and the route when a friendly troop is in the way (#4631)

The escort check cancelled the Settler's move before the movement check could allow the Spearman to cross a friendly troop. A troop ordered to hold reserves its own tile in `mil_dest`, so check who reserved it before ruling out passage. Test what the guard orders for both units. Use the engine's turn count for the crossing because a unit must pay for every step through to the landing in one go.

A rival can still change a stop during resolution. In seed 7101 on d0edb442af, Rome's Spearman stepped onto Athens Settler 42's route on turn 55 and pinned it on turn 56. Both misses in #4630 depended on orders Athens could not see.
