# The native session plans the AI on a background thread (2026-12-21)

Phase 2a PR 2 (`plans/native-client.md`): `crates/native/src/session.rs` and the `legatum_client_*` C functions.

- **`Game` is not `Send`, but the AI's turn can still be planned on another thread.** A brain rebuilt from the state
  and its saved opponent memory plans exactly what the original would and ends with the same memory (the property
  the save tests already pinned, `scripted_opponent_memory_survives_every_turn_save_load_and_assessment_cadence`).
  So the session hands a copy of the state and the memories to a thread (`Session::plan_source`, `planned_from`),
  and at End turn takes that thread's orders *and its brains* (`Session::adopt_planned`, refused unless the state
  is equal). Taking only the orders would leave the session's brains a turn behind and fork the game.
  `adopting_a_turn_planned_from_the_save_plays_the_same_game` (crates/wasm) and the native 40-turn test check that
  saves match byte for byte with and without it.
- **Hand over the state, not a save.** The first version planned from `save_json` text: 5.6 ms of the 6 to 11 ms
  End turn went into writing that save on the main thread, which cancelled the gain early in a game (and the
  archive inside a save keeps growing). Cloning the state costs 0.4 ms.
- **Measured** (`cargo test --release -p legatum-native --test client_turn_loop -- --nocapture`, a 4-vCPU
  container, where End turn's own AI planning already runs seats in parallel on `rayon`): turns 1 to 40, mean
  End turn 6.4 ms planned ahead against 10.6 ms; the turn-141 playtest save, 22 ms against 90 ms (debug build:
  259 ms against 1,138 ms). The rest is resolution (16 ms) and the new view (4 ms). PR 7 measures it on the
  phone.
- **Two new games from one seed never save byte-identical:** the archive's `metadata.game_id` and `created_at`
  come from the clock, and a save whose archive is from an older build gets a new archive (new id and time) on
  every load. Compare games started from one save, or blank those two fields (`without_identity` in the test).
- **A bot that must expand needs a faction with Settlers.** Rome has no Settler row at all (its melee veterans
  found cities), and a city that only ever builds Scouts stays at population 1, so a Settler is never unblocked:
  the test plays Egypt and builds Granary, Farms and Grow until a Settler can be built.
