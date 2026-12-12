# Auto-explore handed units back far too often

Four recorded human games (Rome twice, Inca, Byzantium) had 37 auto-explore hand-backs in 201 explorer-turns, one every five or six turns. `crates/sim/examples/explore_audit.rs` counts them: it replays a tape and, on every turn with an automated unit, resolves the turn twice from the same state, once with the recorded orders and once with this build's `explore_step`.

- Causes: a visible army in reach (`Threatened`, 16), a route blocked during movement (`Blocked`, 12; in every case checked another empire's unit stepped into the next tile the same turn), and `Complete` when unexplored land was still there but only near a known camp (9). Several hand-backs were the same unit on consecutive turns after the player turned automation back on.
- Most `Threatened` stops came with an empty retreat: the retreat demanded a tile clear of both armies and camps, which a scout near a camp often cannot reach in one turn. Ranking reachable tiles by live danger, then camp danger, always finds a step (or staying put).
- Fix (rules 144): the planner stops only with `Complete`, when no unexplored land is reachable by terrain, borders and cities; units in the way mean wait. Core keeps the automation on a blocked route. Same four games: 0 hand-backs, 2 explorer-turns idle.
- These tapes diverge from current rules within 7-25 turns, so the counts compare decisions on the same positions, not identical play after that point.
