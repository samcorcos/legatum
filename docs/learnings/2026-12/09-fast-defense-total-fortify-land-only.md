# Fast defense total added Fortified on water

`combat::unit_defense_total_rules` (the allocation-free total used by AI evaluation and barbarian targeting) added `fortify` on every terrain, while the labelled breakdown that battles use (`unit_defense_strength_for_rules`) adds "Fortified" on land only. A unit carrying a fortify count onto Coast or Ocean therefore looked stronger to the AI than it is in a real battle, and debug builds stopped on the `debug_assert_eq!` that ties the two paths together (seen in the `aztecs-hold-chalco-texcoco` scenario, 37 vs 34).

Fix: the fast path now counts fortify only when `terrain.is_land()`. A test walks every terrain with nonzero fortify and checks both paths agree. When adding a term to either path, add it to both; release builds skip the assert, so only debug runs catch drift.
