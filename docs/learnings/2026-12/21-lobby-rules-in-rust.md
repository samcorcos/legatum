# The game setup rules are in Rust, checked against the web's lobby

> Blitz ([decision](../../design/decisions/2026-12/29-remove-blitz.md)) and the native phone app ([decision](../../design/decisions/2026-12/29-mobile-removed.md)) were removed on 2026-12-29, so what this says about them is history. The setup rules in `crates/client/src/lobby.rs` and the test that checks them against the web lobby remain.

2026-12-21, native New game page (Phase 2b).

The phone's New game page needs the web's setup rules: map sizes snap the number of empires, Blitz takes the Small
map and gives it back, Random seats draw distinct non-beta peoples from the seed, and the setup's problems and notes
use the same words. They are ported from `app/src/lobby.ts` to `crates/client/src/lobby.rs` and reached through
`lobby_call` (wasm `Game.lobby_call`, native dispatcher `lobby_call`). The calls need no game, so the native page
calls them on the main thread.

`app/src/lobby.wasm.test.ts` replays random sequences of changes on both and compares the lobby, every line, the
team sheet and the GameSetup. Its first run caught a test artifact: a new web lobby gives human seats the lobby's
level, so a test that starts at Hard and then sets Easy differs from a lobby made at Easy. Start the TypeScript side
the way the stored preference would.

The native engine takes a GameSetup with its seed as text (`legatum_wasm::json`), so `lobby_call`'s setup writes
the seed as a string: a 64-bit seed is not exact as a JSON number in Swift or JavaScript.
