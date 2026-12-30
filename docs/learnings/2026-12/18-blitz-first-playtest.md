# Blitz: the first full playtest (2026-12-18)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

One 40-turn Blitz game at phone size (375x812), played by a cheaper model through real taps: Sparta against three Hard AIs on a Small map. Issue 2188.

- **Result.** The player won on score, 2,040 against 1,770, 1,630 and 1,490, and led from turn 10. The end screen and the Game report both said why.
- **It read as a small whole game.** Score, rank and the turn count were always on screen. The best decisions were scoring ones: paying the Emigration card (4 population for 1 VP) on turn 32.
- **The middle is thin.** Turns 1 to 9 asked 4 to 8 decisions; turns 18 to 31 often asked none (11 turns with nothing to decide after turn 3), with Gold waiting for a purchase.
- **Nobody fought in this game.** No war was declared on the player and none was seen, though a war is declared in 85% of simulated Blitz games. One game is not a measurement; a human who leads from turn 10 without an army being attacked is the thing to watch in the next games.
- **Automate does not know the score.** A city on Automate took a Gold project (no score) for 3 turns. In Blitz it should prefer what scores.
- **Standard VP text leaked into Blitz** on the Age screen, the VP screen and the race page ("Hold 10 VP for 10 turns", "1 of 10 to win"). Fixed in the same change: they now say what a VP adds to the score.
- **Phone problems that are not Blitz's** (one run, not reproduced): the Diplomacy page could not be closed after answering a trade offer (reload needed); "End turn anyway" and "Tap again to end turn" did nothing on two turns; Research's Done landed on End turn; buying the build in progress took about 12 taps and its price ignored stored Production; a city card covered End turn.
- **Playing by taps costs about 860 tool calls a game** for a model. Most of a human's 60 to 90 minutes would also go on taps, not thinking: a move is 3 to 4 taps.
