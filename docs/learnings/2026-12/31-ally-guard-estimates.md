## 2026-12-31: AI estimates must ask who defends a city, not who owns it

- An ally's soldier can stand guard in a city it freed (#4138). The city-risk forecast behind buying defence, four Rome checks and three "how soft is this city" estimates looked only for the owner's soldiers. An ally's Spearman in our fallen city counted as nobody, so the AI saw the city fall (#4387).
- **Ask `analysis::defends_city`, with the view set to the attacker.** A guard the attacker may not fight steps out for the rest of the turn. That covers one at Peace with it, and a Celtic one facing barbarians. It leaves before anyone fights, and only if that attack is legal: a shot blocked by terrain moves nobody.
- `purchase_defense::city_attacks` listed every foreign unit in reach as an attacker, allies and neighbours at Peace included. The combat forecast dropped them later, which hid it. List only units that are a threat to the city's owner (`PlayerView::is_threat`).
- Counting the owner's army near a city is a different question. Those counts still go by owner, and only add the guard inside.
- It is rare. An instrumented build met a foreign guard in 3 cities over 48 six-player Hard games, one turn each, and one was a fallen city under attack. The human bench passed, with 1 of its 1,008 paired runs playing out differently. No strength gain is claimed.
