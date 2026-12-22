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
- **`Mesh::polygon` fans from the first vertex: only convex shapes fill correctly.** Split a concave shape into convex
  parts before filling it.
- **A breach destroys the Walls.** A breached city has `walls` false and `walls_breached` true, so a label that checks
  `walls` first never says "Walls broken". Check `walls_breached` first, and never read "broken" from an unobserved
  wall bar (`walls_max_hp` 0).
- **Child module for a session feature.** `air.rs` is declared inside `session.rs` (`#[path = "air.rs"] mod air;`),
  so it reads the session's private state without making fields `pub(crate)`, and the parallel lanes' edits to
  `session.rs` stay a few lines each.
- **A pre-send haptic plus `Feel.after` plays twice.** `NativeGame.send` already runs `Feel.after(before, after)` on
  every answer, so a request method that also called `Feel.commit()` before sending gave two haptics for one tap.
  Order-changing requests play none of their own; `Feel.after` picks the firmer `commitAttack` when the count of
  `AirStrike` orders rises, and a plain commit when only the decisions changed (Wait or Stay on guard is not an
  order, so the orders diff alone missed it).
- **An order the map does not draw is invisible.** `marks().pending` only knew unit moves and ranged attacks, so a
  queued strike, recon or rebase showed nowhere on the map; aircraft orders now draw from their base city, and each
  running campaign rings its target city (`Marks::campaigns`), which a tap selects.
- **Banner furniture belongs to the pieces, not the overlay.** The first native wing mark was a hand-drawn plane in
  the overlay mesh; the web draws it on the banner's edge from the engraved `unit-fighter` / `unit-bomber` icons, in
  the banner pass. It now is a `Piece::Wing` placed after the banners (`pieces/layout.rs` `wings_into`), held to the
  web by a crop of `p892-sea-rect-t141-air` (the same save with aircraft added) in `pieces-web-blocks.txt`.
- **A badge crop keeps clear of bare land until the web dump waits for the land.** With Thun an original capital the
  badge moved 24 px left, and a 48 px crop picked up a corner of land the web had not finished painting (worst block
  13 against a bound of 12) while the badge itself matched within 5. The crop is now 32 px wide, on the badge's right
  half, chip and the seal's edge; widen it again once `web-map.cjs` waits for the land.
- **Scratch scripts in a shared scratchpad collide across sessions.** A merge-resolution helper at a generic path
  (`res.py`) was overwritten by another session's script of the same name between two calls, and its different
  logic silently mis-resolved three files. Keep helpers in a lane-unique folder and check what a helper did with
  `git diff` before committing a merge.
- **Master's rules can change what a native screen shows without touching native code.** Rules 164 (#2312) made a
  Fighter guard as far as it strikes, and the web drew one ring for both; the native `air_rings`, a port, still drew
  two. After merging a rules bump, diff the web's port sources (`airOverlay.ts`, `airWing.ts`) against master
  rather than only rerunning the native tests, and refresh any lane-added `.current.` fixture
  (`tools/sim/refresh-save-version-fixtures.py`).
