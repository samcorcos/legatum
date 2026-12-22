# The turn report's lines are ported whole, and a test holds the two together (2026-12-21)

Issue #2368: `crates/client/src/report/` is the Rust port of `formatEvents` in `app/src/format.ts`.

- **Fold rules are the hard part, not the sentences.** A line often reads other events of the same turn (a volley, a
  combined assault, a blocked move after a fight, a goal and what earned it). Port the grouping first, and test events
  in handfuls drawn from the types that fold together: single events pass long before the folds do.
- **Recorded turns alone prove little.** Most event types never happen in the fixture saves, so every type is also
  built by hand with random owners, missing fields and every enum value, over views the saves lack (nobody met, a
  teammate, twin factions, an ally, a Levy). The builders are typed by event name, so a new event does not compile
  without one, and a new `case` in `format.ts` fails by name.
- **Read events as `VisibleEvent`, not `Event`.** A player's copy of a move or a battle can lack an endpoint. Parsing
  it as `Event` fails, and the native session used to drop such events without a word.
- **Rust's match has no `_` arm**, so a new core event cannot be forgotten on the phone either.
- **The web's sentences are long for a summary over the map.** Over 72 turns of the fixture saves a line ran to 210
  characters, and four lines to about 16 text rows at 320 pt, over half the screen. `summary` takes each row's
  sentence (`ReportLine::short`), major news first, at most four lines and about 5 rows, and leaves the rest to the
  report. Your cities at 0 health come before all of it, and the first two show whatever their length.
