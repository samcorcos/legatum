# The Royal Tomb's work does not stop a build already paid for (2026-12-23)

The work sets each city's Production to 0, but `process_cities_recorded` still calls `produce`, so a Settler whose
stored progress covers its cost completes and takes 1 population. All three razing forecasts (two in
`crates/core/src/rules/cities.rs`, one in `app/src/razeLosses.ts`) skipped production whenever the work was on, so
they could miss a city falling to population 1 and being razed with its aircraft. Once the work is on, the city's
yields already carry the tomb's zero. A view-side forecast must also zero Production for a Build order still queued.
Compare each forecast with the resolved turn in a test.
