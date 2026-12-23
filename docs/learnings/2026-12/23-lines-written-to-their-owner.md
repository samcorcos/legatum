# Some turn report lines speak to their owner without asking who reads them

Date: 2026-12-23
Issue: #2535.

- **What happened:** someone watching AI empires read "Your Spearman" for the first empire. Giving the formatter a reader who is no player fixed most lines, but not all.
- **Why:** an event only its own player receives (a supply shortage, a refund for a lost wonder, a blocked move, a failed order) is written straight to that player: "You have no Iron", "Needs orders." Its `case` in `app/src/format.ts` never checks `ctx.me`, because no other player sees it. A watcher in God view sees every event.
- **Now:** `watcherLine` rewords those lines, and a watcher's report leaves out failed orders, because core writes the reason to whoever gave the order.
- **Check:** `report.wasm.test.ts` builds every event type and fails if a watcher's line or detail says "you". A new event type is covered as soon as it has a builder there.
- **Still open:** the Rust copy (`crates/client/src/report`) has no version for a watcher.
