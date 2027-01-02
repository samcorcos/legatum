**AI research valuation for deposit replenishment technologies (`research.rs::replenish_deposits_value`, `supply_value.rs::own_lump_gain`, #5398, 2027-01-02, Industry mode, at every level, no new parameters).**

Metallurgy, Steam Power and Electricity now add 50 ore to each matching owned Iron or Coal deposit in Industry mode, including emptied ones. Previously Metallurgy was valued only as a military technology and Steam Power and Electricity counted only `faster_digging_value`. Now `research::replenish_deposits_value` scores the one-time gain beside `faster_digging_value` using `supply_value::own_lump_gain` rather than per-turn income.

Both active and emptied owned deposits count. For each matching deposit, ore that can be dug within the 30-turn `supply_value::HORIZON` counts in full, reserves beyond that horizon count at a quarter, German empires double the ore received as usual, and the total bonus is capped at 140.

Unit tests verify that owned emptied Iron and Coal deposits raise the value of Metallurgy, Steam Power and Electricity in Industry mode and add nothing outside Industry mode. No paired benchmark was run, so no win-rate gain is claimed.
