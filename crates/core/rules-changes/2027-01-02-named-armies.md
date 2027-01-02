# Named Armies state and movement guard (#4845)

Adds saved Named Army formations (`crates/core/src/formations.rs`) behind `RuleExperiments::formations`, post-combat dissolve/remove handling, and the `movement_round_cached` city-entry guard. Off by default; no gameplay change when off.
