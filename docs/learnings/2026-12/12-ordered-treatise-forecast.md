## 2026-12-12: A Treatise ordered this turn was missing from every research date

- Cause: `unpaidTreatise` reads only `Player::treatise`, which is set when the Pay order resolves. While the order was still pending, the research tree, the top bar and the queue forecast research as if nothing were owed, so the chosen technology showed a date about 12 turns early (Inca, 130-Science Treatise, 2 stored, +11 a turn).
- Fix: `eraResearch.ts::withOrderedTreatise(view, orders, errors)` applies a valid pending Pay order for a Science card the way `objectives::pay` resolves it (bank pays first; a bank that covers the price scores at once with no pause). The forecast callers (`TopBar`, `TechPanel`, and `TechTree` through the view it is given) read that view; the displayed "stored" count still uses the real bank.
- Rule: any new research-date display that has the seat's orders must read the view through `withOrderedTreatise` before `queueSchedule` / `techTurns` / `treatiseNotice`.
