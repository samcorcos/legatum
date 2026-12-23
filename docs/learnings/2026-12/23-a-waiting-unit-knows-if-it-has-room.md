# The view already says whether a waiting unit has room

Date: 2026-12-23
Issue: #2799.

- **Cause:** the phone's city screens and the shared Rust city list said "needs room nearby" for every waiting unit, and the Cities list drew the city red, even when the unit would start by itself at turn end.
- **Where to look:** `production_stall: SpawnBlocked` can't answer this, because the core sets it only for a build already started (`forecast/cities.rs` skips a city with no `producing`). For a queued unit, read its option's `buy_block`: `no_spawn_tile` comes from the same `spawn_tile` check that `advance_queue` uses. The turn button's `queueHeadBlock` already reads it.
- **Aircraft:** the same block means the hangar is full, so say that, not "room nearby".
