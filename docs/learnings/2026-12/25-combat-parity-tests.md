# The forecasts and the turn add up the same combat strengths, with two known differences (2026-12-25)

A fight's strength is added up separately by the turn (`rules/battle.rs`), the single forecast (`forecast.rs`) and the
combined city assault (`forecast/assault.rs`). `crates/core/src/forecast/parity_tests.rs` now compares them, one
modifier at a time and together. Totals and damage agree in every case tried. Two differences are written into the tests:

- **Line order.** The single forecast lists the river before the lines that depend on the defender, and Prepared after
  them; the turn does the opposite. The total is the same.
- **Hold the Line in a city that isn't an enemy's.** The turn gives the bonus, the forecast doesn't. Play does not
  normally leave a unit there, because an allied city is transit only.

When the calculations are merged (#3164), follow the turn on both, and change those cases to expect no difference.
