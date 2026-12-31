# Provinces are the rule in every game

Every empire runs its first five cities, and governors develop the rest (#4850). `RuleExperiments::provinces` is gone, so every game has hand-run cities and provinces from its first turn.

Automate is deleted with it: `Order::SetCityAutomation`, `CityBuildFocus`, `City::{build_automation, last_auto_pick, auto_queued}` and the same fields of `CityDetail`. A recording that holds the order loads without it.
