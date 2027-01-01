## 2027-01-01: some checked-in saves can't be played on as they are (#4777)

- Ending a turn from some of `app/e2e/saves/media/*.gz` panics in `missions/demand.rs` ("a mission for a payment keeps its
  demand while under way"). Those saves were recorded before a payment mission stored its demand. They load and draw fine.
- A Rust test that plays these saves clears `player.missions` first (`crates/wasm/tests/building_gains.rs::quiet`).
- To compare a forecast with a played turn, also play the turn without the change, and skip a city that differs there. Another
  city's harvest, an enemy on a tile or a claimed tile changes the result for reasons the forecast isn't about. Count the
  skipped cases by cause, so that a test that compares nothing is noticed.
- Every new game has Industry on, and these saves and the test fixtures have it off. Turn on both `setup.industry` and
  `setup.rule_experiments.industry`, or the test misses what players see. The first version of #4777 threw the real number
  away in most rows with Industry on, and every test passed.
