# What an independent review found in the mission engine

2026-12-27, #3430. Gemini read the finished mission engine (`fe036cbc3`) after its tests, 23 AI tests and 4,000 simulated games had passed. It still found these, because Hard AI never tries them:

- **A rule that "can't happen" once a thing is done can happen when it is undone.** Only one mission in a branch was ever open, until a finished chapter 3 lost its city: then chapter 3 (again) and chapter 4 were both open. The limit is now checked, not assumed (`city_blocker`).
- **Gold from a teammate looks like Gold earned.** Two humans could pass one hoard back and forth and finish a 3 VP mission the turn it began. A gift now raises the starting line (`MissionRecord::base_gold`), and every finale needs something that takes turns.
- **An event can leak what the view hides.** `PlayerView` hid a rival's unseen city, but the "mission completed" event named it. When a view hides a fact, check every event that carries it (`event_visibility`).
- **"One branch no rival can refuse" must count every deed a rival can refuse.** Gifts are refused by staying at War, and were left out of the test, so the Celts, the Swiss and the Mongols had no such branch.
- Judge a map requirement by the worst city that passes the site test: a far hill town may have a single hill, so four Mines could be impossible.

A second review read every card and toured the live game, and playing 130 turns by hand-driven browser found more:

- **Words written for the player are read by rivals too.** "Your capital" on a rival's card is false. Whoever writes a rule line decides whose it is (`text::Whose`).
- **Turning a system off leaves its lessons on.** Age cards score nothing in a missions game, but the advisor's Breach lesson still read their progress. Search the advisor and the Guide for every reader of the state that stays filled in.
- **A fixed sentence about a changing state goes stale.** The chapter 2 screen told players to finish the mission above after they had.
- **A `span` rule in a list also hits the spans inside its words**: `.m-plate-unlocks span` stacked every icon of a phone unlock row. Use `li > span`.
- **A blocked act still gets a row.** The core keeps sending a people's act with the reason "switched off", so This turn listed it all game. Ask whether the act can be ordered at all before showing it (`greatDeedOpen`).
- **A `flex: none` row never wraps**, whatever its `flex-wrap`: it is as wide as its contents. And CI's e2e-smoke does not run `missions.spec.ts`: run it by hand on the built app.
- **Test the element, not its name.** The advisor test passed the word `'race-page'`, while the live lookup still found the pill under the page.
- **Hand-fixing one line at a time never finishes.** Two reviews each found more texts that still promised a faction goal's VP. What ended it was one test that collects every line about a great deed (rules, build cards, report lines, moments, orders) and refuses "VP" (`missions.wasm.test.tsx`). It covers the web app only: the native client's report lines (`crates/client/src/report/event.rs`) still name the VP, to fix when the native screens get missions.
