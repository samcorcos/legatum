# Testing the turn report: build every event type, alone and in groups (2026-12-21)

Written for the Rust copy of the turn report (#2368), which was deleted on 2026-12-31 (#4510). The lessons hold for
`app/src/format.ts`.

- **A line often reads other events of the same turn** (a volley, a combined assault, a blocked move after a fight). Test
  events in handfuls drawn from the types that fold together: single events pass long before the folds do.
- **Recorded turns alone prove little.** Most event types never happen in the fixture saves, so
  `app/src/report.wasm.test.ts` also builds every type by hand with random owners, missing fields and a selection of enum
  values, over views the saves lack (nobody met, a teammate, twin factions, an ally). The builders are typed by event
  name, so a new event does not compile without one, and a new `case` in `format.ts` fails by name.
