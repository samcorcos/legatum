# Native aircraft and campaigns: what the web keeps outside the orders (2026-12-21)

- **The web's Hold, Sleep and Heal for aircraft are not orders.** They live in the client store (`airHeld`, per seat),
  so a save never carries them and the core never sees them. The native session keeps only "held this turn"
  (Stay on guard, Wait; `HoldAir`), cleared by the next turn. Sleep (until an enemy comes in reach) and Heal (until
  full health) are not ported yet. Because of that, an aircraft is a decision on the native screens only while a
  target is in reach (`legatum_client::air::aircraft_needing_orders`); the web also asks for a Fighter or Bomber with
  nothing in reach until it is answered.
- **A campaign's orders come from the client, at End turn.** The core only stores membership (`SetCampaign`, a free
  order); the web asks `campaign_orders` (Hard's planner pinned on the city, members only, from the seat's view) at
  Ready. The native session does the same in `orders_with_campaigns`, calling `legatum_wasm::campaign_orders_json`
  directly: it serialises the `PlayerView` once per End turn and asks once per campaign. A member given an order of
  the player's own leaves: the session appends `SetCampaign { city: None }` for it, as the web's `leavers` does.
- **An aircraft's strike forecast is the ordinary forecast with the plane's id.** `Game::forecast_json(seat, plane,
  q, r, "Ranged")` finds the plane in `view.aircraft` and forecasts it from its city (`forecast_air_strike`); no air
  entry point is needed.
- **A bare `GameState` JSON loads as a save.** `ClientSession::load` takes it (no envelope), so a test can build a
  modern-era position with `blank_game`, push `state::Aircraft` into `state.aircraft` (ids from `alloc_unit_id`),
  and drive the session through its JSON requests (`crates/native/src/air.rs` tests).
- **`Mesh::polygon` fans from the first vertex: only convex shapes fill correctly.** The base's wing mark is drawn as
  a convex fuselage plus convex wings and tailplanes.
- **Child module for a session feature.** `air.rs` is declared inside `session.rs` (`#[path = "air.rs"] mod air;`),
  so it reads the session's private state without making fields `pub(crate)`, and the parallel lanes' edits to
  `session.rs` stay a few lines each.
