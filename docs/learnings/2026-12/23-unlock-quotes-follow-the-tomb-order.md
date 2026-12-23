# 2026-12-23: technology build quotes follow this turn's Royal Tomb order too

"Where to build" and the technology detail read two engine forecasts: each city's build options, and `TechUnlock.cities` for an
item not yet researched. Both describe the tomb work as it stands, so after a Build or Pause ordered this turn they named a
fastest city the order had already stopped (or none, when the pause had freed them all).

- `whereToBuild` now reads cities through `cityAfterTombOrder`, and `unlockAfterTombOrder` (`app/src/tombForecast.ts`) restates a
  technology's quotes: build turns, yields after completion and Food surplus. A new reader of `research.unlocks[].cities` goes
  through it.
- The growth counts in those quotes (`turns_to_six_after`, `turns_to_eight_after`, `turns_to_eight_at_gate`) walk the city turn by
  turn in the engine. They can't be restated from the view, so they are left out until the order plays.
- `tombForecast.test.ts` compares every restated quote and every "Where to build" row with the engine's, with the work on and off.
