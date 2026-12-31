# The native forecast is one Rust card, and War at Peace needs the projected view (2026-12-23)

- The Declare War page's forecast on a walled city left out the city's shot. The core's forecast had it (it counts the
  War as declared), but the session looked for the shot's target in the player's own view, where the city was still at
  Peace. Anything that reads hostility beside a forecast made with queued Wars must read the view with those Wars in
  force (`legatum_core::forecast::project_wars_on_view`), as the web's `attackView` does.
- The native forecast and the comparison between clients were retired in #4747. `app/src/fight.wasm.test.ts` checks the web forecast against the engine.
