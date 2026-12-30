# 2026-12-29 · Blitz is removed for now (#4223)

**Decision (user, 2026-12-29, in chat):** remove the Blitz version of the game. "i feel like the core mechanics arent solid enough". Keep the record, "because we will likely bring it back, but i dont want to have to maintain it going forward."

So the standard game is the only game. The engine, AI, app, simulator, tests and living docs carry no Blitz: no hidden flag, no unused code. This file is the way back.

## What went (rules 200)

- The mode: the lobby's Game choice, `GameSetup::blitz`, `crates/core/src/blitz.rs` and the simulator's `--blitz`.
- The empire score, which only Blitz used: `RuleExperiments::score_victory`, the score of each empire and its history, the AI's `score_race.rs` (`score_finish`), and every score display in the app. Simulator runs could also turn the score on alone, with `--rules-experiment score-victory`; that switch is gone too.
- `tools/sim/blitz_bars.py` and the tests that only covered Blitz.

The simulator's `start-settlers` and `tech-cost-percent` experiments stay. They are older than Blitz and have other uses.

A Blitz game under way finishes on the kept build that made it, for as long as the site keeps that build. A Blitz save or recording opened with this engine is refused with the reason, and so is one that only used the score. Unknown fields are ignored when a save is read, so without that check it would have replayed as a standard game.

## What Blitz was

A standard game with four changes ([decision](18-blitz-mode.md)):

1. It ended after turn 40.
2. The highest score won: 100 a city, 50 a building, 40 a technology, 10 a citizen, 100 a VP.
3. Every empire started with 3 extra Settlers.
4. Research cost half.

The lobby offered it for solo games, on a Small map with 4 empires by default.

## What we learned

- **It was not fun** (user, 2026-12-21). Nothing landed on about 40% of turns, and an empire that attacked won no more often than one that did not ([why](../../../learnings/2026-12/21-blitz-why-not-fun.md)).
- **The price of Production sets the pace.** Cheaper research alone did not make turns busier.
- **The score paid for sitting still.** Everything that scored was what you would build anyway.
- **India won about 60% of games.** The free Settlers gave it a finished city network on turn 2 ([why](../../../learnings/2026-12/21-india-blitz-is-close-cities.md)).
- **The turn-20 leader won 60% of games**, against a target of 50% ([results](../../../sim-results/blitz/README.md)).
- **Blitz is not Quick.** The user's aim was "normal speed, but the objectives are constrained", with the feel of Polytopia ([study](../../../research/polytopia-blitz-study.md)).

## The second version, built but never merged

Draft pull request #2402 (commit `b0131202d`, also at `refs/pull/2402/head`; issue #2401) is a 30-turn race to 4 VP on a smaller map:

- Production at 40% of its price, growth and research at 50%.
- 1 extra Settler. A unit that enters a ruin founds a city there.
- A captured city is worth 1 VP while you hold it. Score only breaks a tie.

He had not played it when Blitz was removed. In 200 Hard games Egypt won 50% and 42% ended tied on VP. It also used Age cards, which missions have since replaced.

## Bringing it back

1. Do it when the user asks. The standard game's mechanics come first.
2. Start from the second version's ideas, not the first version's rules.
3. `master` still has Blitz at commit `1d7ca65f5b`. The original pull request is #2229 (`3bef68c98`). To see everything this change took out, read the diff of the pull request that closes #4223.
4. Redesign how it is won around missions, and measure what happens on each turn, not only how the game ends.
