# Limited wars in every game: what changed in play

Date: 2026-12-29 (issue 4166; the full tables are in a comment on it)

Paired hosted games, rule off and on, same maps and line-ups: 2,080 Hard pairs, 320 Normal, 320 Easy and 800 Blitz.

- **Endless wars are gone.** Wars over 30 turns fell from 14% to 0.4% on Hard, and from 30% to none on Normal and Easy. Eliminations fell by a third or more.
- **Wars are shorter and more frequent.** On Normal they went from 24 to 80 a game, yet a pair of empires spends less time at War (17.0% to 14.4%). Count time at War, not declarations, before calling an AI warlike.
- **Peoples that live by holding captured cities lost ground:** Byzantium (15.6% to 10.8%), the Aztecs (10.8% to 6.3%) and India (7.8% to 5.5%). Rome (13.4% to 19.5%) and Egypt (25.4% to 30.4%) gained. The gap between best and worst stayed far too wide (5.4x to 5.6x).
- **The capitals victory almost disappears** (0.67% to none in 2,080 Hard games), because an occupied capital still stands for its owner.
- **Gotcha: the tactical search builds a small game with no diplomacy.** Empires outside the battle count as dead there, so a teammate's lost city looked unlocked and its enemy garrison free to leave. `Arena::from_view` now records our own side as its legal owner.
