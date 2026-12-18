# 2026-12-18 · Blitz is built as a game mode (#2188)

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

**Pass bars, fixed before tuning the rest** (1,300 Hard Blitz games on seeds not used for tuning; results in `docs/sim-results/blitz/README.md`): draws at most 1%; the median empire ends with at least 4 cities, 12 technologies and 8 buildings; the most advanced empire of the median game crosses at most two eras; a war in at least 80% of games, a city changing hands in at least 50%, an elimination in at most 10%; the turn-20 score leader wins at most 60% (chance is 25%); no faction wins more than 3 times as often as another. Plus one full playtest by a cheaper model at phone size.

**Known open problem:** AI India wins about 60% of its Blitz games under every score formula tried. It is India's standing balance question (`legatum-design`, "India has no remittance drawback"), sharper in a short game. Not fixed in the first version.

**Superseded:** the `?blitz=1` test switch (PR 2201) and its research at a third of the price.
