# Blitz: what 40-turn sims taught (2026-12-18)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

From building Blitz mode (issue 2188). Numbers and method: `docs/sim-results/blitz/README.md`.

- **A 40-turn four-empire game takes about a tenth of a second to simulate**, so 1,300 games run in under a minute on a laptop. Short-game questions do not need the hosted benchmark, which also has no turn-limit or rule-switch input.
- **Hard fights early when it starts with cities.** With 3 extra starting Settlers a war is declared in 85% of 40-turn games and a city changes hands in 58%; on standard rules it is 47% and 27%.
- **Nobody trains a Settler in the first 40 turns once it holds four cities**, and a flat Settler price did not change that. The Settler price (70 plus 50 per city or live Settler) was not the cause; the AI spends on its army and buildings.
- **Research at a third of the price crosses three or four eras in 40 turns.** That is the unit-obsolescence problem that removed Quick. Half price crosses two.
- **A VP is too large a unit for a short score.** At 300 points a VP, the two factions whose goals land by turn 40 (Athens, the Celts) won about 65% of four-empire games. At 100 they sit in the pack.
- **A head start breaks India's price.** Its close-city network is meant to take 60 turns to assemble and its drawback (corruption beyond 4 tiles) never touches cities that close. Handed 3 Settlers on turn 1, AI India wins 60% of four-empire Blitz games (33% with close cities switched off). No score formula out of 486 tried brought it under 50%.
- **Score races are close but sticky.** The winner ends a median 10% ahead of second place, yet the turn-20 leader wins 60% of the time. A catch-up rule keyed to a large lead (the coalition pact reading a 24% score lead as 3 VP) never fires and changed nothing.
- **`score` on a dead empire is omitted from sim telemetry** (zero is skipped), so read it with a default.
- **Adding a field to `GameSetup` breaks about 14 hand-written struct literals** across core, sim, AI fixtures and the wasm host. They all sit next to a `deals:` line.
