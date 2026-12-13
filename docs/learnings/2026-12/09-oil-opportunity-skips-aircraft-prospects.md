## 2026-12-09: Pricing an aircraft's Oil slot re-priced every city's best aircraft, then threw it away

- `supply_value::aircraft_oil_opportunity` is called for every (city, aircraft kind) the production planner weighs once Flight is known. It called `demand(view, Oil)`, which also builds `Demand::aircraft`: every own city's best of five aircraft through `air::production_value_with_policy`. The opportunity price reads only `buildings`, `units` and `spare`, so that list was built and dropped on each call (cities x 5 x cities aircraft valuations per city plan).
- Fix: `demand_with(view, resource, prospects)`; the opportunity price passes `prospects = false`. Every other caller (`unmet`, `contested`, `gain`) still counts aircraft.
- Measured on `sim_bench duel 1 1` under callgrind: 50.02 G -> 48.17 G instructions (-3.7%), digest unchanged; `sim_bench eight 2 1` digest unchanged.
- Wall time on a 4-vCPU cloud container swung +/-5% between identical binaries run back to back, more than this change; compare callgrind instruction counts (one duel game takes about 4.5 minutes under callgrind) rather than wall time for gains under ~5%.
