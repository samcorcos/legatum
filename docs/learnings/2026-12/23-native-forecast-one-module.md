# The native forecast is one Rust card, and War at Peace needs the projected view (2026-12-23)

- The Declare War page's forecast on a walled city left out the city's shot. The core's forecast had it (it counts the
  War as declared), but the session looked for the shot's target in the player's own view, where the city was still at
  Peace. Anything that reads hostility beside a forecast made with queued Wars must read the view with those Wars in
  force (`legatum_core::forecast::project_wars_on_view`), as the web's `attackView` does.
  `crates/native/tests/client_fight.rs` pins that the page at Peace and the strip at War show the same card.
- `legatum_client::fight::fight_card` words the strip, "Why?" and the map's target tags from one computation. It takes the
  core's forecasts and never fights a battle; `fight_tests.rs` checks that every line adds up to its total.
- `app/src/fight.wasm.test.ts` compares it with `forecastStrip` and `forecastWhy`: a word changed in one fails there.
