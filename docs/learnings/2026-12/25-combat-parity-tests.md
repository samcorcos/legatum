# The forecasts and the turn add up the same combat strengths, with two known differences (2026-12-25)

A fight's strength is added up separately by the turn (`rules/battle.rs`), the single forecast (`forecast.rs`) and the
combined city assault (`forecast/assault.rs`). `crates/core/src/forecast/parity_tests.rs` now compares them, one
modifier at a time and together. Two differences are written into the tests; apart from the second, totals and damage
agree in every case tried:

- **Line order.** The single forecast lists the river earlier than the turn does (before the Cossack homeland line and
  the lines that depend on the defender), and Prepared later (after the defender lines instead of before them). The
  total is the same.
- **Hold the Line in a city that isn't an enemy's.** Outside Hills and Forest, the turn gives the bonus and the forecast
  doesn't. A unit can't normally end a move in another empire's city (a peaceful one blocks it, an allied one is transit
  only).

When the calculations are merged (#3164), follow the turn on both, and change those cases to expect no difference. The
assault adds Prepared against units but not the city; treat Prepared as the turn's only.
