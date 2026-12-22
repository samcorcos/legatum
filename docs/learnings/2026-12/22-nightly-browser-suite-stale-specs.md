# 2026-12-22: why the nightly browser suite stayed red

Issue 2462. The nightly suite has failed since 2026-12-11 (61 tests in 27 files on 2026-12-21). Pull requests run four smoke specs, so
each change that made another spec stale went unseen. Most of the desktop failures were tests, with these causes:

- **The advisor follows the Hard planner.** A spec that needs the advisor to suggest one build breaks when the planner
  changes. Hard starts no wonder before turn 80 with fewer than five cities, so a wonder fixture needs a later turn.
- **Technologies gained prerequisites.** Iron Working now comes before Horsemanship and Mathematics, and the Industrial
  and Machine Age eras open with one technology on offer. Read the prerequisites from `RULES.techs`; don't assume that
  two are available.
- **Peace offers open when the screen is next free**, not at a fixed moment, and a second rival's can follow the first.
  Use `page.addLocatorHandler` with `noWaitAfter: true`, not one timed wait after the turn.
- **Fight playback comes before a unit's introduction.** With Playwright's clock paused it never ends by itself: press Skip.
- **Phone widths get the phone shell**, which hides the turn number under a tray. Wait with `expectGameTurn` (the store).

A loop over every faction stops at the first failure: "India's sheet scrolls" hid that seven faction sheets scroll at
1000x600, the worst (Inca) by 49 px. Measure all of them before sizing a fix.
