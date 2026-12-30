# 2026-12-18 · Blitz is built as a game mode (#2188)

> Historical. Blitz was removed on 2026-12-29 ([decision](29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

**Decision (maintainer, 2026-12-18, in chat):** build Blitz as a real mode, not just the `?blitz=1` test switch. His words: "work on this until you have a competent blitz game. You can adjust game mechanics and stuff to make it work. Use your judgment. It should be fun. See if there's anything you can take from Polytopia, but it should still feel like a Legatum 4X game."

**What Blitz is (first version, Claude's judgment under that brief):** a standard game with four changes, and nothing else. Every faction rule, unit, building and order is the standard game's.

1. It ends after turn 40.
2. The highest score wins at the end: 100 per city, 50 per building, 40 per technology, 10 per citizen, 100 per VP. A tie goes to more VP, then more citizens. Taking every rival capital still wins at once.
3. Each empire starts with 3 extra Settlers.
4. Research costs half.

The lobby offers it beside the standard game, on the Small map with 4 empires by default.

**Why these four.**

- **A score, because VP cannot rank 40 turns.** The standard game's VP come from Age cards, held capitals, wonders and faction goals. In 40 turns most empires hold 0 or 1. Polytopia's 30-turn game is a score race with a visible breakdown, and it is what makes a short game replayable.
- **VP at 100, not more.** At 300 a VP the two factions whose goal lands by turn 40 (Athens, the Celts) won 65% of their four-empire games.
- **Buildings count** so that building is worth doing in a game too short for a building to pay itself back, and so the builder factions score.
- **Extra Settlers, because nobody trains a second Settler in 40 turns.** A Settler's price rises 50 Production for every city owned. Making the price flat did not change that in 200 Hard games (cities stayed at one plus the starting Settlers). This is the one place Blitz uses an idea rejected for the standard game ("Starting with 3 Settlers"); it applies to Blitz only.
- **Research at half price, not a third.** At a third, empires crossed three or four eras in 40 turns: the unit-obsolescence problem that removed Quick. At half they cross two.
- **No change to production, combat or unit speed:** "normal speed, but the objectives are constrained" (maintainer, 2026-12-17).

**Pass bars and results** (1,300 Hard Blitz games on seeds not used for tuning; `docs/sim-results/blitz/README.md`). Six of seven pass: no draws; the median empire ends with 4 cities, 15 technologies and 10 buildings; two eras; a war in 85% of games, a city changing hands in 58%, an elimination in 3.5%; the winner never holds only 1 or 2 cities; first place changes on the last turn in 9% of games. One misses: the turn-20 score leader goes on to win 60%, against a target of 50% that the design review tightened from 60% (chance is 25%). The winner's lead over second place is a median 10%, so the race is close but its order is sticky. Making the coalition read the score race did not change it and was dropped.

**Faction balance is reported, not gated, in this version.** Without India no faction wins more than 2.14 times as often as another, inside the standard game's AI-only range (2.1 to 3.1). AI India wins 60%: the head start hands it a finished city network on turn 2, and its drawback (corruption beyond 4 tiles) never applies. With India's close-cities rule switched off it wins 33%. Tracked in issue 2232; the score formula was not bent to hide it.

**Not copied from Polytopia, on purpose:** instant purchases with no build queue, a single currency, a research price that rises with cities, and silent losses. Deferred: a personal best and star rating (they need a fixed baseline), and a "finish game" button (turns are simultaneous and the game ends itself).

**Superseded:** the `?blitz=1` test switch (PR 2201) and its research at a third of the price.
