## 2026-12-21: the advisor never suggested a treaty, because its plan was for a human seat

- **What happened:** the advisor's Peace, Alliance and coalition tips could not appear in a real game. `plan_diplomacy` lets only a team's first AI seat originate treaty offers, and the advisor ran the Hard brain on a view that marks its own seat human, so the plan never held an offer.
- **Why no test caught it:** every tip test hands `strategyTip` a made-up plan. The tips worked; nothing checked that the real plan could trigger them.
- **Fix:** `advisor_orders_json` (`crates/wasm`) plans the seat as an AI. AI empires' play does not change.
- **Second half:** the plan often asks for treaties the rival refuses at any price (33 of 49 planned offers sampled over four turns of the checked-in saves). The Peace and Alliance tips now skip those, using the same answer as the deal page (`refusesDeal`). Online games get that answer later, so there the tip still shows.
- **Rule:** a tip that depends on the Hard plan needs one test on a real plan from a human seat (`app/src/ui/advisorTreaties.wasm.test.ts`; the live walk is `app/e2e/tour/advisor-treaties.spec.ts`).
