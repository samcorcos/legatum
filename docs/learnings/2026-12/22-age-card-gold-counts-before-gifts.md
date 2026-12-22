## 2026-12-22: A queued Tribute takes its Gold before gifts and Buy a city

- Core pays an Age card (`actions::apply_actions` → `objectives::pay`) after the turn's purchases and before Buy a city and gifts. The web's `freeGold` left it out, so with 500 Gold and a 450-Gold Tribute queued it promised a teammate 200 Gold and only 50 arrived (#2596).
- `deals.ts::promisedGold` now counts it, and `queuedGift` says what arrives, on the desktop panel and the phone's empire page alike. A new order that spends Gold belongs in `promisedGold` (or `pendingSpend`, if core pays it with the purchases).
