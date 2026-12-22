# Native gifts: purchases are paid first, so free Gold must count them

Date: 2026-12-22
Issue: #2559 (docs review).

- **The bug:** `legatum_client::diplomacy::free_gold` was written when the native screens bought nothing, so it left purchases out. Once native queued `BuyItem`, `BuyTile` and `UpgradeUnit`, a teammate's page offered Gold the core would never send: `rules/gifts.rs::apply_gifts` pays this turn's purchases first and caps each gift at what is left. With 200 Gold and a 180 buy queued, the page offered 50, but only 20 arrived.
- **The fix:** the shared `free_gold` now subtracts those purchases (`purchase::spent_elsewhere`), as the web's `freeGold` does through `goldAfterPurchases`. The wasm parity test compares `free_gold` with empty orders only, so it could not catch this. A forecast that depends on queued orders needs a test that queues them.
- **Show what arrives:** a queued gift's row in the queued strip, Your team and the pages all say the Gold that arrives (`team::gift_arrives`), not the amount promised. Words: "Giving 4 of 10 Gold to Egypt: your purchases are paid first."
