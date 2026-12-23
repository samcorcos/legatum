# The Royal Tomb's work does not stop a build already paid for (2026-12-23)

The work sets each city's Production to 0, but `process_cities_recorded` still calls `produce`, so a Settler whose
stored progress covers its cost completes and takes 1 population. Both razing forecasts in
`crates/core/src/rules/cities.rs` skipped production whenever the work was on, so they could miss a city falling to
population 1 and being razed with its aircraft. The city's yields already carry the tomb's zero, so a forecast needs no
tomb check of its own: use the same yields and cost as the turn, and compare it with the resolved turn in a test.
