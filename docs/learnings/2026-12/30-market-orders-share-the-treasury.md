## 2026-12-30: a market order's limit is Gold the player can no longer spend

- A `MarketBuy` reserves its whole limit, not its expected cost: `rules` refuse the order when the limit is more than the Gold the turn's other orders leave. City purchases and upgrades pay first.
- So with "Get all" chosen, any later purchase that turn makes the market order invalid. The engine says "You have N Gold left to spend." The market ticket shows that refusal in place of its forecast, and This Turn lists it.
- `deals.ts::promisedGold` and its Rust copy count the limit, so gifts and offers see what is really free. `promisedResources` counts a `MarketSell` the same way.
- Two copies of the turn report's text exist (`app/src/format.ts` and `crates/client/src/report/event.rs`). A new event needs both, a builder in `report.wasm.test.ts` and a case in `reportTone.test.ts`; TypeScript's exhaustive maps catch the last two.
