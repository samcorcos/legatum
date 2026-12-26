# Every path that gives a city a tile must also move the wonder on it (2026-12-25)

An unclaimed Yam Relay Station could be taken four ways, but only growth and purchase (`claim_tile`) called
`landmarks::attach_city`. Founding and the Code of Laws claim in `crates/core/src/rules/cities.rs` set the tile's owner
and stopped there. The goal's points read the tile's owner, while its label and the public list read the city, so the
owner scored 2 VP for a Station the goal line called unbuilt. Any new code that sets `Tile::city` on a tile that may
hold a wonder needs the same call. Fixed in rules 169 (#3231); found by reading the code, not seen in a game.
