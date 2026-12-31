# 2026-12-31: The camera goes back to the selected unit after the fights (#4452)

**Decision.** When the last of a turn's fights has played, the map glides back to the selected unit, but only if that unit is off the screen, cut off by its edge, or under a panel. It stays where it is if the player moved the map, skipped, picked another unit or city, or asked for another place meanwhile. It also stays if a card is about to show its own tile (a legendary moment, or the Losses card). Replays and observers never move the camera this way.

The fights' camera now also stops for good when the player pans with the keys or the minimap, as it already did for a drag or a zoom.

The strip names a city's own shot by the city and its target: "Bern fires at a Mongol Archer".

**Why.** The unit's panel said "Needs orders" while the unit itself was far off the screen, at the last fight. The strip called a city's shot "Your attack on city fire from the Swiss", when the player was the Swiss. This extends `16-engagement-queue.md`.
