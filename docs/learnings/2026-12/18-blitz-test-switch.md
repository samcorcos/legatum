# A 40-turn game on standard rules is nearly empty; two existing switches recover an arc (2026-12-18)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

Superseded the same day by Blitz mode (`18-blitz-mode-sims.md`): the `?blitz=1` switch and the 33% research price are gone.

From building the `?blitz=1` test switch (issue 2188, `app/src/blitz.ts`).

- Smoke sims (Small map, 4 AI empires, turn limit 40, two games per setup): standard rules gave 1.9 cities and 5.9 techs per empire, nobody left Ancient and nobody scored a VP. With `start-settlers=3` and `tech-cost-percent=33` it was 3.9 cities, 13.5 techs, all eight empires in Classical and four in Medieval. Both switches already exist in `RuleExperiments`, so the test needed no core change.
- VP cannot rank a game this short. The sims ended with every empire on 0 or 1 VP, and the first in-app run (Hard AI) ended 2, 2, 0, 0: a draw. A real short mode needs a finer score.
- The app shows research prices from the engine's catalogue, so the price breakdown already reads "Experimental tech cost (33%)" with no UI work.
- The turn limit is hidden beside the turn number until the last 25 turns on purpose (`TopBar.test.tsx`). Showing it whenever a limit is set broke that test; the rule now also shows it throughout a game of 50 turns or fewer (`data.ts::showsTurnLimit`).
- The phone HUD shows no turn number on the map at all; it is only in the This Turn sheet and the menu. A short mode would want it on the map.
- On the phone, Start game with a saved game present needs a second tap within 5 seconds ("Tap again to replace"); an automated click that waits longer looks like a dead button.
- `legatum-sim` writes its report to the `docs/sim-results/` of the checkout it was compiled in, not the one it is run from. The main checkout's binary wrote into another worktree; move the files out at once.
