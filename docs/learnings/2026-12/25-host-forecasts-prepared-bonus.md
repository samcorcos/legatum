# The online host answers forecasts through its own path (2026-12-25)

A manual order takes a unit out of its campaign, so its Prepared assault bonus never applies to that order. `Game` cleared
the bonus before a forecast, but the online host built its own view for the same three questions (single fight, city
assault, combined fight) and did not. Online, a prepared unit's forecast promised 25% of its base strength too much. Both
now start from `own_orders_view` (`crates/wasm/src/lib.rs`). A change to what a forecast's view leaves out belongs
there, and in `forecast_view` in `crates/client/src/route.rs`, the client's own copy for route warnings.

Also: `forecast/assault.rs` leaves the bonus out against the city itself and counts it against the garrison. That looks
like a bug when you read it, but no player forecast ever sees a prepared unit, so it has no effect in a game.
