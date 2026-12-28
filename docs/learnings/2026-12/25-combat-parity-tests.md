# The forecasts and the turn add up combat strengths in one place (2026-12-25)

The turn (`rules/battle.rs`), the single forecast (`forecast.rs`) and the combined city assault (`forecast/assault.rs`)
each used to add up a unit's strength on their own. Now `combat::Fighter` does it for all three (#3164). A new modifier
goes in `Fighter::attack`, `defend` or `meet`, once. A line added to the base strength functions also goes in
their `*_total_rules` twins.

- **What stays separate, on purpose:** filling in the `Fighter`. `rules::battle::fighter` reads the true state;
  `forecast::fighter` reads what the viewer can see (a hidden Hoplite gives no phalanx).
- **The merge changed two things in the single forecast,** both to match the turn: the order of the river and Prepared
  lines, and Hold the Line in a city that isn't an enemy's (a unit can't normally end a move there).
- **Prepared is not in the city assault forecast.** An attack ordered by hand loses the bonus before it fights.

`crates/core/src/forecast/parity_tests.rs` compares the three, one modifier at a time and together.
It also compares the forecasts of a city's own shot and of the Air Defence duel with the turn.
