## 2026-12-30: a coalition card and a city alert together pushed the missions out of the race column

- **Symptom (#4234):** at 1000x600, with a city under attack, the race column scrolled whenever a rival who is not your ally held or neared its VP target. The missions card was partly or wholly out of sight.
- **Why no test saw it:** the "city under attack" test made the first rivals in the standings the holders. In that save they are all allies, and an ally never brings up the coalition card.
- **Measured (turn-203 save, 200 px of column, amount cut):** an empire at Peace holding, 84 px; an enemy holding, 32 px; two holding, 17 px; a rival 2 VP short, 23 px. Two unmet holders at 1440x781 cut 36 px.
- **Fix:** beside a city alert and a coalition card, the missions fold to their heading and "See all" up to 840 px tall, and a lone countdown takes the one-line form up to 780 px. "You cannot declare War on X now: You can't declare War on X…" is said once.
- **The ledger half of the ticket** was the test's own position: a `Mission` VP source needs a matching scored entry in `view.missions`, or `holdSources` has no city to show.
- **Rule of thumb:** when a test stages a rival, pick it by its relation to the player, not by its place in the standings.
