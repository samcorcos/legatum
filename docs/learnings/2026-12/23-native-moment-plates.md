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
