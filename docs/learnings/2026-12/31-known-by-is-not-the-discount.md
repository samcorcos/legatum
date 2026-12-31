## 2026-12-31: `known_by` is a public count, not the technology discount (#4756)

- `TechOption::known_by` counts every living empire that knows a technology. Barbarian guns and rival railway routes read it. Since #4756 the price depends on `TechOption::cheaper_from` instead, the empires joined to you by an open trade road. Use `cost` for the price and never work it out from `known_by`.
- A test that wants a discount must lay a road: `rules::test_support::join_by_road` in the core, `joinByRoad` in `app/src/test/researchFixture.ts`.
- Research is charged from the state the turn started from, not the one combat has already changed. `process_research` takes both.
- Many of the saved positions in `scenarios/lab` and `scenarios/war` were made under an older technology tree. Their empires lack one early technology, so only one is open to research. Count prices on `tools/sim/fixtures/human-games` or on every technology another empire has.
