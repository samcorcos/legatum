## 2026-12-11: Core's research turns ignore a Treatise; the app forecasts every research date in one place

- Cause: `TechOption.turns`, `ResearchView.turns_left` and `ResearchView.schedule` divide (cost − bank) by Science, but while `Player::treatise` is set `process_research` sweeps the bank and the turn's Science into the Treatise and researches nothing. The first fix added `ceil(unpaid / Science)` to core's turns on some screens and a different sum on others, so the tree card, the inspector and the queue disagreed by a turn, and the floor ignored that the bank pays the Treatise first.
- Fix: `eraResearch.ts::queueSchedule` models the engine (bank pays first, overpayment returns to the bank, research resumes the turn after the fill; `treatiseTurns`), and a single tech is a one-tech queue (`techTurns`). Every research date on every screen comes from it.
- Rule: never show core's research `turns` directly in the app; go through `queueSchedule` / `techTurns`.
