# Native online games: what the port turned up

2026-12-21, branch `claude/native-online`.

- `serde_json::json!` sorts object keys (no `preserve_order` feature in the workspace), so a `chunk` message built
  with it starts with `"data"`, not `"type"`. A reader that spots chunks by their first bytes (the cheap test that
  keeps a multi-megabyte view from being parsed twice) then passes every piece through as a whole message. Build
  wire messages whose key order matters with `format!`, as `online::wire::chunk_text` now does.
- `NetHost` sends the room's `staging` state lazily: `configure_staging` only marks it, and the text appears at the
  next `drain`. The browser host drains on every message; a host that drains only when a frame comes in leaves its
  guests on the old settings until something else moves. The native host now pumps the engine on every call
  (`Online::pump`). The in-test relay caught this (a guest saw "Team 2" after the host put it on Team 1).
- `gen` is a reserved word in the 2024 edition: a field that must be `gen` on the wire is `r#gen` in Rust (serde
  keeps the name `gen`).
- An online `ClientSession` has no game in `GAMES`; its handle names a view in `online::VIEWS` that the map draws
  (`map::poll` falls back to it for `CLIENT_OWNER`). Every session path that reads the game (`validate`, `forecast`,
  `game_save`, End turn, the AI planner) needs an online branch; the host's answers arrive later, so validation and
  forecasts are cached by the orders or attack they were for.
- The Swift side borrows the online session (`legatum_online_client`), and the online object can drop it at any
  message (removed, room closed). `EngineSide` therefore asks for the pointer at each use instead of keeping it,
  and only frees sessions it made itself.
- `OnlineView.http` hands each web request over once (`view()` takes them). A caller that drops one view's answer
  (the in-test relay did, at first) loses requests, and the room never opens.

- Round 3 review: a "too fast" refusal from the relay (429 with Retry-After) used to leave Host a game disabled until the app restarted. `Hosting::Failed` now carries the time the wait ends and `tick()` returns it to `Idle`, and the button stays enabled but quiet, like the web's `cannotRetry`. Test: `a_refused_host_a_game_works_again_after_the_wait`.
