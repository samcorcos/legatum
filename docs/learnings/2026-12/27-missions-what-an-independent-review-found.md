# What an independent review found in the mission engine

2026-12-27, #3430. Gemini read the finished mission engine (`fe036cbc3`) after its tests, 23 AI tests and 4,000 simulated games had passed. It still found these, because Hard AI never tries them:

- **A rule that "can't happen" once a thing is done can happen when it is undone.** Only one mission in a branch was ever open, until a finished chapter 3 lost its city: then chapter 3 (again) and chapter 4 were both open. The limit is now checked, not assumed (`city_blocker`).
- **Gold from a teammate looks like Gold earned.** Two humans could pass one hoard back and forth and finish a 3 VP mission the turn it began. A gift now raises the starting line (`MissionRecord::base_gold`), and every finale needs something that takes turns.
- **An event can leak what the view hides.** `PlayerView` hid a rival's unseen city, but the "mission completed" event named it. When a view hides a fact, check every event that carries it (`event_visibility`).
- **"One branch no rival can refuse" must count every deed a rival can refuse.** Gifts are refused by staying at War, and were left out of the test, so the Celts, the Swiss and the Mongols had no such branch.
- Judge a map requirement by the worst city that passes the site test: a far hill town may have a single hill, so four Mines could be impossible.
