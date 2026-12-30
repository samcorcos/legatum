## 2026-12-30: a market order is paid last, from the Gold that is left

- A `MarketBuy` is never refused for lack of Gold (changed the same day; before that, "Get all" and then buying a building made the whole order invalid and nothing said so). At the end of the turn it buys what min(limit, Gold left) pays for: after city purchases, upgrades, gifts and upkeep, one material after another in `SupplyKind::ALL` order.
- So a forecast from today's treasury promises too much whenever income is negative. `app/src/market.ts::buyForecasts` is the one forecast: the ticket, the price list, This Turn, the End Turn check and the notice after another order all read it. Any new screen that says what a purchase gets must read it too.
- `deals.ts::promisedGold` and its Rust copy still count the whole limit, so gifts and offers see what is really free. `promisedResources` counts a `MarketSell` the same way.
- Two copies of the turn report's text exist (`app/src/format.ts` and `crates/client/src/report/event.rs`). A new event needs both, a builder in `report.wasm.test.ts` and a case in `reportTone.test.ts`; TypeScript's exhaustive maps catch the last two.
