## 2026-12-30: Sparta's great deed: forecast it honestly, do not train for it

From #4273. 64 six-player Hard AI games per version on the same seeds, Sparta in each, Limited wars on in half. The version measured also sorted archers ahead of others when it picked the best soldiers, and lacked the later checks on remaining time and the last defender. Win rates were not judged.

- **Cause.** The AI priced the deed at a flat 20 turns, whatever its soldiers had. It began the mission with nobody close to level 3, and it waited for three veterans before retiring the first.
- **Fix.** The price now counts the experience still missing. While the mission is under way each veteran retires as he qualifies, once enough others are one level short and there is time for them to follow. Games that began the mission 33 to 16, veterans retired 7 to 15, deed finished 2 to 3.
- **Training did not work.** Healing likely veterans sooner, drilling on Barbarians on every difficulty and marching archers to besieged cities left Sparta with fewer level 3 soldiers at turn 250 (0.51 a game against 0.86) and one deed. The code was dropped. Asking for a partner before the mission begins changed no game.
- **What is left.** Sparta loses two level 3 soldiers a game in battle. The mission opened at a median turn of 228, with 46 turns left (#4335).
- **A partial count is worth nothing.** Retiring one of three gives no VP, so a rule that empties a threatened city "because it wins" has to check that the mission really finishes.
- **Lesson:** measure each part of a change alone. The whole change looked harmless in a win-rate census while one part of it was undoing the other.
