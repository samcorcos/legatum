# Some turn report lines speak to their owner without asking who reads them

Date: 2026-12-23
Issue: #2535.

- **What happened:** someone watching AI empires read "Your Spearman" for the first empire. Giving the formatter a reader who is no player fixed most lines, but not all.
- **Why:** some sentences are written straight to the player they are about ("You have no Iron", "Needs orders.") whoever reads them. It is not only that player who does: `SupplyShortage` and `OrderFailed` also reach teammates, and `MoveBlocked` anyone who sees the tile (`crates/core/src/event_visibility.rs`). A watcher in God view sees every event.
- **Now:** `watcherLine` rewords those lines. A watcher's report leaves out every `OrderFailed`: failed orders, whose reason core writes to whoever gave the order, and also the production changes core reports the same way (a city can no longer build its item, or a queued item is skipped; `crates/core/src/rules/cities.rs`).
- **Check:** `report.wasm.test.ts` builds every event type and fails if a watcher's line or detail says "you" or uses one of the instructions it lists. A new event type is covered once it has a builder there; a new instruction needs adding to the list.
- **Still open:** the Rust copy (`crates/client/src/report`) has no version for a watcher.
