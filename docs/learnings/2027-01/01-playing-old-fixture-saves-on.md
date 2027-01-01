## 2027-01-01: some checked-in saves can't be played on as they are (#4777)

- Some of `app/e2e/saves/media/*.gz` were recorded before a payment mission stored its demand, and the game refuses them
  (`01-payment-mission-saves.md`). A Rust test that plays these saves takes the missions and the archive out first
  (`crates/wasm/tests/building_gains.rs::load`).
- To compare a forecast with a played turn, also play the turn without the change, and check a city that
  differs there against the next turn's forecast. Another
  city's harvest, an enemy on a tile or a claimed tile changes the result for reasons the forecast isn't about. Count the
  skipped cases by cause, so that a test that compares nothing is noticed.
- Leave no city idle in such a test. A province's governor picks something for an idle city, and its pick can be finished
  the same turn from saved Production.
- Every new game has Industry on, and these saves and the test fixtures have it off. Turn on both `setup.industry` and
  `setup.rule_experiments.industry`, or the test misses what players see. The first version of #4777 threw the real number
  away in most rows with Industry on, and every test passed.
