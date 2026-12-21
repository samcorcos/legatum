# The shared client crate (`crates/client`): porting the web's turn logic to Rust

Date: 2026-12-21 (Phase 2a, PR 1; `plans/native-client.md`)

- **Parity on real saves found no disagreement** in route previews, tap intents, units needing orders, the unit
  sweep or the 2a decisions: `app/src/client.wasm.test.ts` compares every own unit of every living empire on eight
  fixture saves (about 30,000 route previews, with and without a plan of moving friends), through one
  `Game.client_call(view, request)` per batch so a late view is parsed once, not per tile.
- **One deliberate difference: the Chariot Archer's reach.** `app/src/map/reach.ts` prices terrain without
  `data::chariot_step_cost`, so the web's reach lens shows Egypt's Archer going past Forest or Hills; the route
  preview, the core and the Rust reach (`PlayerView::unit_step_cost_from`) all stop it there. The parity test skips
  those units' reach; the web lens is still wrong until it uses the Rust reach.
- **The core's `path::route_around_friends` is not the preview's.** The client keeps its own copy of
  `path.ts::routeAroundFriends` (built on `find_path_by_step` and `crossing_end`): the core search gives a turn start
  on a road +1 even with Railways (the game pays 2) and gives a hop no road bonus, where the preview gives both. They
  only differ with Railways or a hop starting on a road; the resolver's choice is the one that happens.
- **The core's search reproduces the TS A* exactly** when the step closure prices `(from, to)` and checks borders
  after the cost: its 256x cost scale with road and Coast tie-breaks orders nodes like the TS unscaled search when
  neither applies. `find_path_by_step` probes every neighbour of the goal before searching, so a step closure must
  be free of side effects (the TS `pruned` flag only matters with `fallback`, which the preview never uses).
- **Border exits are the same for every start.** TS `borderSteps(view, kind, from)` rebuilds the exit-distance BFS for
  each search; they depend only on which land is open, so `rel::BorderSteps` builds them once, lazily.
- **Tests outside the core build games by hand:** the core's `rules::test_support` is `pub(crate)`. `blank_game`,
  `spawn_unit` and `visibility::reveal_all_to_team` are public; a `City` literal needs every field. A unit's veteran
  level is derived from `xp` (`rules::promotion::threshold_for`). Fixture saves parse as `GameState` once the setup
  seed (a decimal string in saves) is turned back into a number.
