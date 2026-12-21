# Native games are named like the browser's

2026-12-21, PR #2348 (native game uploads and live game feedback).

**Decision.** The engine names every game `web-<13-digit ms>-<16 hex>-<16 hex>`, in native builds too
(`crates/wasm/src/history.rs` `game_id()`, random from `getrandom`), instead of `native-<nanos>-<pid>-<n>`.

**Why.** The games server (`infra/games` `GAME_ID_RE`) accepts only that form, and the web's `uploadGameHistory`
drops any other id as done, so no game the iPhone app played, on either screens, was ever uploaded. Naming native
games the same way lets the server accept them unchanged; changing the server instead would touch `infra/`, a
governance path that needs a human merge. The `web-` prefix therefore no longer means "played in a browser".
