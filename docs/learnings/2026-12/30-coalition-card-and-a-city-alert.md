## 2026-12-30: a coalition card and a city alert together pushed the missions out of the race column

- **Symptom (#4234):** at 1000x600, with a city under attack, the race column scrolled whenever a rival who is not your ally held or neared its VP target. The missions card was partly or wholly out of sight.
- **Why no test saw it:** the "city under attack" test made the first rivals in the standings the holders. In that save they are all allies, and an ally never brings up the coalition card.
- **Measured (turn-203 save, 200 px of column, amount cut):** an empire at Peace holding, 84 px; an enemy holding, 32 px; two holding, 17 px; a rival 2 VP short, 23 px. Two unmet holders at 1440x781 cut 36 px.
- **Fix:** beside a city alert and a coalition card, up to 860 px tall, a mission that can begin shares the Missions heading's line and one under way is one line. The coalition card leaves out why you can't act now and, with two teams holding, who is at War; the race table (▾) has the whole card. A lone countdown takes the one-line form up to 780 px. "You cannot declare War on X now: You can't declare War on X…" is said once.
- **Rejected in review:** hiding the mission rows. The advisor tells players to click them, and the people's own act (Call the Wild) is ordered there.
- **The ledger half of the ticket** was the test's own position: a `Mission` VP source needs a matching scored entry in `view.missions`, or `holdSources` has no city to show. `openHolds` (`app/e2e/lateRaceSave.ts`) now edits the save, so the engine scores it. World Age N opens chapters up to N - 1.
- **Let the engine score a staged race.** Holds written into the view had no coalition pact, so its lines and button were missing and the measurements above were too low: with it, two holders were still cut by 55 px after the first fix.
- **Rule of thumb:** when a test stages a rival, pick it by its relation to the player, not by its place in the standings.
