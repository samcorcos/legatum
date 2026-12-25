# Native game moments: what a new kind of plate can break

2026-12-23, #2710.

- **A new kind of moment can hide a page the screenshot tour opens.** Nothing opens under a moment, so when technologies
  became plates, "end a turn, open the report" stopped at the technology. The tour's pages use `playTurns`, which puts
  moments away, and `playTo(kind)` in `mobile/ios/screens/MomentPages.swift`, which plays to the one it wants.
- **What is new since last turn is a comparison of two views, so both must be of the same game.** An online game opened
  over another one would announce every empire as newly met. `session.rs` compares the new view with itself then.
- **A coalition's War arrives as one event per team.** One plate names them all; a plate per event is four alarms for one act.
- **The people's words live in TypeScript.** `app/src/nativeMeetings.test.ts` writes them to
  `crates/native/src/moments/meetings.json` and fails when they differ: after changing a greeting, strength or price, run
  `npx vitest run src/nativeMeetings.test.ts -u` in `app/`.
- **What is shown once must be told apart from what is old.** A game just opened marks every unit it already has as
  introduced (`Seen::opened`); without that the first turn of a late save introduces each kind as it is next built. The
  list travels in the save's `unitIntros`, as `seat:art-slug`, so the web and the app read each other's.
- **A VP rise that no event explains still gets a plate**, worked out from the two views' standings. A new source of VP
  needs its words in `moments/points.rs`; until then the plate says only "VP scored".
- **A plate for a unit has the same trap as the technologies had:** tests and tour pages that end turns put moments away first.
- **A request that means "the one on screen" needs its id.** `dismiss_moment` popped whatever was in front, so a double tap
  put away a War nobody had read. It now names its plate, and a second tap with the same id does nothing.
- **An online turn can resolve with no events for this phone.** The host sends only the newest view after a reconnect, so a
  War declared in between is found by comparing relations; nothing shows that a host sends one
  result twice, but if it did its plates would be told once (`told_turn`). Another game clears the plates still waiting.
- **`allowsHitTesting(false)` lets a tap through to what lies under it.** A plate that takes no taps yet needs a clear layer
  beneath that takes them, and the layer must outlast the last plate (`MomentTapGuard`), or the second tap still presses
  End turn.
- **The web's figure test is written by the web.** `app/src/nativeMomentFigures.test.ts -u` writes
  `crates/native/src/moments/figures.json` after a technology card changes.
- **A screenshot page drawn from written words drifts from the game.** The first coalition sample said "the Mongols", which
  the game never does. `plate_tests.rs` now holds the coalition (title and kicker), technologies and Switzerland samples to the
  engine's own text (`sample`).
