**Faster turns, same decisions (`missions.rs::road_links`, `missions/reach.rs`, `rules/movement.rs`, #2553, 2026-12-31, at every level, no parameters).**

The AI works out faster which of its cities roads could join, and the rules work out faster which rival cities a mission can name and whether a soldier blocks a civilian. Every fixed-seed game ended exactly as before. Simulated turns are 6% to 10% faster. Turns with the full AI are 3% to 5% faster, and turns in the browser about 1%. Details: `docs/learnings/2026-12/31-map-searches-without-trees.md`.
