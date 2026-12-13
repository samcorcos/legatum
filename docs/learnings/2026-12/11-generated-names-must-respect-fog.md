# Generated names must respect fog (2026-12-11)

A unit's earned name named "the city nearest the battle" by reading every live city in `GameState`.
The name reaches the player (ceremony, report, unit card), so it could reveal a city the player had
never seen, including one founded near the battle site afterwards. Any player-facing text the core
generates from world state must read the owner's knowledge (own team's cities, otherwise
`Player::tile_memory` with the remembered name), not the omniscient state. Peer review caught it;
`battle_record::nearest_city` now filters this way and a test places an unseen city closer than a
known one.
