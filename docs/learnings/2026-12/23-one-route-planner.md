# 2026-12-23: one route planner, in Rust, with `path.ts` as its checked twin

Issue 2687. `legatum_client::route` now takes every option of `path.ts::previewRoute` (`RouteOptions`: `from`,
`avoid_enemy_reach`, `clears`, `exact`), and `crates/client/src/enemy_reach.rs` mirrors `enemyReach.ts`.

- The web keeps `path.ts` rather than calling the Rust planner through the wasm. Its callers (`MapCards.tsx`'s hover
  card, `commands.ts`) run on the page, where the only Rust entry is `client_call`, which parses the whole view JSON
  for each question: too slow for a card that is replanned on every hover. So `app/src/client.wasm.test.ts` compares
  the two planners on every fixture save: each unit's moves with the player's options (steps included), routes past a
  friend attacking an adjacent enemy (so `clears` is reached), and, for the first eight units, Shift legs, all with
  the unit's own order left out as `commands.ts` does (one `orders` list for every move would let the unit's own order
  change its routes); and exact routes with every order, as `MapCards.tsx` previews them. A last check fails if no
  save produced a danger or a cleared friend.
- A leg from another tile must not take the unit's confirmed order or standing route to the same destination: those
  start beside the unit, and the joined route does not connect (core `check_known_path` refuses it). Both planners now
  take those shortcuts only from the unit's own tile.
- The first Shift stop (no route so far) is planned as a move is, round known enemy reach
  (`addWaypointSelected` falls to `moveSelected(to, true)`); only later legs leave enemy reach out. `route_leg` takes
  the route so far and decides.
- A one-tile move is queued as `MoveUnit`, not `MoveUnitPath` (`moveSelected` and `map_tap::confirmed_order` queue a
  path only for more than one step). `waypointRoute` used to see only `MoveUnitPath`, so Shift+right-click after a
  one-tile move silently dropped that tile and started a new route, against the Guide ("After you give a move, tap Add
  a stop in its tray"). Now a queued `MoveUnit` to a neighbouring tile counts as a route of that tile on the web, the
  Rust map and the iPhone, and on the ordinary web map it becomes the route's first stop pip; a route that then ends
  in an attack is refused as before. That refusal must count a War declared this turn: the attack it queues is a
  one-tile `MoveUnit` onto a team the view still shows at Peace, so `enemyAt` alone let a stop turn it into a route the
  core halts as blocked (no attack, no move, no warning). Both now check the end on the view with this turn's queued
  Wars in force: TS `enemyAt` on `withQueuedWars`, Rust `route_ends_in_attack` on `diplomacy::with_queued_wars` (a
  port of `queuedWarTeams`, then core `project_wars_on_view`). A first Rust fix that refused any unit of an unallied
  team was wrong: a Settler's move onto a unit at Peace is no attack, and a military move left behind after its War
  was dropped from the plan (`RivalWin.tsx`, or another order in the same diplomacy slot) is none either.
- `clears` in Rust runs the core's `forecast_attack_mode` on the view. The web's forecast runs on the engine's
  forecast view, where the viewer's units are out of their campaigns (`prepared = false`), so
  `route::forecast_view` clears that flag too, once per preview and only when a friend is attacking.
- In the Rust tests a hand-built game shows enemy units only within sight (`reveal_all_to_team` explores the map but
  sees nothing), so an enemy three tiles off is not in the view and an enemy-reach test passes for the wrong reason.
  `route_tests.rs::seen` adds every unit as its owner sees it, as the TS `arenaView` makes every tile visible.
- The Rust map's marks plan with every order when nothing is tapped or dragged (so a queued route is drawn as
  queued, as `MapCards.tsx` shows it), and with the unit's own order left out while a tap or drag is in hand (what
  confirming orders, `map_tap::confirmed_order`). Before, they left it out for everything but a route of stops and
  could redraw a queued route differently from the order.
- The iPhone has no danger line of its own yet: the session appends `routeDangerText` to the preview's `risk_text`,
  so the Swift card shows it without a change.
- A held modifier must not preview what its click refuses. Before #2688 both web maps, with Shift held over a queued
  route ending in an attack, fell through to the plain hover preview and drew a normal route the Shift+right-click
  then refused. `MapCards.tsx` now keeps `previewTarget` on the queued destination there, and `marks.rs::unit_route`
  previews the queued order; the reach stays the unit's own on both.

#4747 retired the Rust client planner. The browser now checks previewed routes against the engine in `app/src/routeOrders.wasm.test.ts`.
