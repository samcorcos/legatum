# The view already says whether a waiting unit has room

Date: 2026-12-23
Issue: #2799.

- **Cause:** the phone's city screens and the shared Rust city list said "needs room nearby" for every waiting unit, and the Cities list drew the city red, even when the unit would start by itself at turn end.
- **Where to look:** `production_stall: SpawnBlocked` can't answer this, because the core sets it only for a build already started (`forecast/cities.rs` skips a city with no `producing`). Don't read `buy_block` either: an earlier block hides `no_spawn_tile` (the Inca's `not_buyable`, resistance). Read the option's `no_room`, which comes from the same `placement_blocker` that `advance_queue` uses. The turn button and the desktop city panel read `buy_block` until this change, so they never told the Inca.
- **Aircraft:** the same field means the hangar is full, so say that, not "room nearby".
