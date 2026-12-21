# The native screens call the engine on a thread of their own (2026-12-21)

Phase 2a PR 4 (`plans/native-client.md`): the SwiftUI shell behind the Settings switch "New game screens (test)".

- **A serial `DispatchQueue` is not enough for the engine.** The engine keeps its games, the session's marks and
  the map's link to them in thread-local storage (`GAMES`, `MARKS`; `Game` is not `Send`), and a serial queue runs
  its blocks in order but on whichever pool thread is free, so a game made in one block can be missing in the next.
  The native screens use one `Thread` with its own run loop (`EngineThread.swift`): work goes in with
  `CFRunLoopPerformBlock`, in order, and the map's `CADisplayLink` is added to the same run loop, because
  `legatum_map_frame` reads the session's game and marks and must run on the thread that holds them. So the map
  draws off the main thread too; wgpu's Metal surface works from any thread on iOS (only the macOS HDR query needs
  the main thread). The web view's bridge still calls on the main thread: the two never share a game.
- **Give that thread a real stack.** A secondary `Thread` gets 512 KB by default; the engine has only ever run on
  the main thread's 8 MB. The engine thread asks for 16 MB.
- **Keep the Metal layer's view alive until the engine has freed the map.** The map holds the `CAMetalLayer`
  unretained. The game model owns the map view for its whole life, and on teardown the engine thread frees the map
  first and then hands the view back to the main thread to be released (UIKit views must not be released off the
  main thread).
- **No double-tap zoom on the game screen.** A single-tap recognizer that waits for a double tap to fail delays
  every tap by about 300 ms; the game screen has single taps only (the hidden test screen keeps double-tap zoom).
- **The title needs two small engine calls, not a JSON edit in Swift.** `factions` lists the factions and
  `solo_setup` built the web's one-player quick start (you and five Hard AI empires, each on its own team, the
  Standard map, deals and barbarians on; removed from the dispatcher 2026-12-21: the New game page builds the setup
  through `lobby_call`, `21-lobby-rules-in-rust.md`). `standard_setup` is the two-human co-op setup (both humans on team 0), so
  flipping its second seat to AI would have given the player an AI teammate. Swift passes the setup text from
  the engine to `legatum_client_new` untouched.
- **Words for the snapshot come from Rust.** Turn events and route risks are typed (`Event`, `RouteRisk`); the
  session now adds `last_turn.lines` (a few lines about the player's own cities, builds, research, eras and lost
  units, in `format.ts`'s words) and `preview.risk_text` (`path.ts::routeRiskText`), so Swift has no name tables.
- **Not verified here:** this container has no Swift compiler. The Swift is first compiled by the iPhone
  workflow's unsigned archive, and first run on TestFlight.

- The native attack card first decoded only the core forecast's win, loss and damage, so against a walled city it left out the city's shot, which the web card folds in (`forecastModel.ts`). Port the card's arithmetic, not just its inputs: `session.rs::forecast_summary` now applies `city_fire_outcome` when the shot falls on this unit (`cityShotTarget`), and returns the web's warning lines as text. Test: `the_attack_card_counts_the_walled_citys_shot`.
