## 2026-12-30: A test seat with no difficulty is a handicapped Normal AI

- `PlayerSetup::difficulty` defaults to Normal and is omitted from JSON. Since #4324 a Normal AI seat makes less and fights weaker, so a fixture that leaves it out gets smaller yields and strengths than the rules say. 28 core tests failed on this. Write `difficulty: Hard` for a seat that should play by the plain rules; human seats have no handicap at any level.
- Several app fixtures relied on how the old Normal AI played: three Spearmen stayed to attack a city while their own capital had an enemy beside it, and Settlers founded where they stood. Hard goes home, and moves its Settlers to better sites. Found a fixture's cities with human seats, then make them AIs (`app/src/test/goalCitiesFixture.ts`).
- A benchmark seat that stands in for a human must be set to Hard, whatever level its rivals play (`crates/sim/src/runner.rs::resolve_game_plan`).
