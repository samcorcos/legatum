## 2026-12-21: the advisor never suggested a treaty, because its plan was for a human seat

- **What happened:** the advisor's Peace, Alliance and coalition tips could not appear in a real game. `plan_diplomacy` lets only a team's first AI seat originate treaty offers, and the advisor ran the Hard brain on a view that marks its own seat human, so the plan never held an offer.
- **Why no test caught it:** every tip test hands `strategyTip` a made-up plan. The tips worked; nothing checked that the real plan could trigger them.
- **Fix:** `advisor_orders_json` (`crates/wasm`) plans the seat as an AI. AI empires' play does not change.
- **Second half:** the plan often asks for treaties the rival refuses at any price (33 of 49 planned offers sampled over four turns of the checked-in saves), and with deals on (the default) 12 of 42 offers they would take needed Gold from the player. The Peace and Alliance tips now skip the first kind and name the price of the second, using the deal page's own answer (`dealPrice`). The checked-in saves all have deals off, so the priced walk switches deals on in the save.
- **Limits:** online games get that answer later, so there the tip shows without a price. The coalition tip isn't checked, because the War it declares changes the answer. A seat whose AI teammate has a lower player id still gets no offers: that teammate speaks for the team.
- **Playwright's `click()` scrolls first,** so it hid that Make a deal sat 3,000 px below old AI replies. When a tip names a control on the next screen, assert that it is in the viewport before clicking.
- **Rule:** a tip that depends on the Hard plan needs one test on a real plan from a human seat (`app/src/ui/advisorTreaties.wasm.test.ts`; the live walk is `app/e2e/tour/advisor-treaties.spec.ts`).
