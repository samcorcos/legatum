# Science containment: paired on/off run with Athens always a rival (2026-12-01)

- `science_containment=1` against shipped Hard, 300 public and 300 held-out paired seeds at rules 77 with Athens always one of the five rivals (`docs/sim-results/ai-quality/science-containment/`): seat wins did not move (37 to 38 public, 45 to 46 held-out) and Athens's Science and cities at turn 100 are the same in both arms. The gene stays `0`.
- The gene is inert in most games: 212 of 300 public and 228 of 300 held-out pairs have identical rows, and 269 and 279 pairs are unchanged through turn 100. A win-rate comparison at 300 pairs cannot judge a gene that acts this rarely; the next run should record how often `science_pressure` crosses its floors.
- It did not cause reflexive wars on Athens: declarations on Athens did not rise (96 to 95, 107 to 102). The one difference that repeats in both ranges is more turns at war with Athens (+2.2 and +2.7 per game); the cause is not established.
- `rush_ladder` cannot answer Athens questions directly: it draws factions at random and its rows have no Science or war events. `crates/sim/examples/science_containment.rs` fixes Athens as a rival and records both.
