# Blitz is thin because only research was sped up, and its score ignores war (2026-12-21)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

From the maintainer's "it's not fun", an outside player's report (Hard Rome, desktop: too easy, 6 cities against 4 or fewer, would not replay) and a throwaway simulator prototype. Nothing here is a decision; the prototype was not merged. Hard AI, 4 empires, random factions.

Current Blitz and the pacing prototype, 200 games each on the same fresh seeds (77001 onward):

| | Blitz today (40 turns) | Prototype (30 turns) |
| --- | --- | --- |
| Builds finished per empire per turn | 0.41 | 0.84 |
| Turns where no build, technology, new city or capture landed | 16.2 of 40 (41%) | 5.9 of 30 (20%) |
| Technologies | 14.6 | 15.6 |
| Cities at the end | 3.8 | 3.5 |
| Units on turn 20 | 4.1 | 7.6 |
| Cities captured per game | 1.3 | 1.1 |
| Win rate with no capture / with one or more | 25% / 25% | 27% / 18% |
| Highest faction win rate | India 69% | Rome 38% |

Prototype: Production prices at 40%, growth at 50%, research at 40%, a 36x24 map, 1 starting Settler instead of 3, and about one ruin per 25 land tiles that becomes your city when a unit walks in (Polytopia's village).

- **The pass bars never measured a turn.** They check how the game ends (cities, technologies, wars), so a game where two turns in five land nothing passed six of seven.
- **Production price is the pacing lever.** Halving it alone took quiet turns from 16.6 to 10.7 of 40 (100 games). A smaller map alone made it worse (18.8): less land, same slow cities.
- **Taking a city does not raise the win rate,** and a unit scores nothing while a Granary scores 50. Every scoring thing is also what you would build anyway, so there is no engine-or-points choice.
- **Pacing does not fix the race.** Captures did not rise in any variant, and the turn-20 leader still won 59% to 80% of games. That needs a different way to win, which is untested.
- **The AI does not expand after its starting Settlers** (about 0 trained per empire), so a human who does is ahead by default.
- Research at 40% put 41 of 200 games past Medieval, against 22 today: the unit-obsolescence risk. Keep it at 50% unless that is checked.
- Limits: AI games only; the per-turn count is what landed, not decisions a human makes; the AI does not know the village rule beyond its usual interest in ruins.
- **Stuck offer (unsolved):** the outside player could not answer an offer from India near turn 35 and got past it only with Shift+Enter; the 2026-12-18 phone playtest saw a similar jam after a trade offer. In 100 simulated Blitz games the engine allowed a decline on all 545 Peace and Alliance offers. The simulator makes no trade offers, so those and the UI are what is left to check.
