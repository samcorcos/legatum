# 2026-12-30: Easy and Normal are the Hard AI with handicaps

Pull request [#4324](https://github.com/samcorcos/legatum/pull/4324).

**What the maintainer asked for:** "I want all of the AIs to be hard, just the same base engine as hard. But just with a bunch of nerfs." He suggested weaker units and slower Production and Science, with pointers from Civ 6, which gives the AI bonuses on high difficulties: "We basically just do the opposite of that. Make hard really good, and then nerf for normal and for easy." The exact numbers were left to us.

**Decided**

1. **One AI.** Easy, Normal and Hard empires all play the Hard AI, with its planning and battle search.
2. **Two handicaps.** An Easy or Normal AI empire makes less Production, Gold and Science in every city, and its units have less base combat strength. `crates/core/src/handicap.rs` holds the numbers.
3. **Hard has no handicap, and no level has a bonus.** This is principle 2 of the [Principles of AI Empires](../../principles-of-ai-empires.md), which already allows nerfs for easier levels.
4. **The player can see it.** Each cut is a line in the city and combat breakdowns and counts in every forecast (pillar 5). The lobby says what each level does.
5. **Food is not cut,** so easier empires still grow and settle the map. Cities are not weaker to attack either: their armies already are.

**Why:** Easy and Normal ran on older, weaker decision code that needed its own fixes. For example, neither ever paid for its own missions until #4022, so their games ran to turn 500. Every improvement to Hard now reaches every level.

**Numbers:** see "Measured" below.

## Measured

The levels and the numbers are ours, chosen from these runs; the maintainer left them to us.

| | Production, Gold and Science | Unit strength before bonuses |
| --- | --- | --- |
| Easy | 40% less | 15% less |
| Normal | 20% less | 5% less |

Six-player games, every people drawn at random, two AI empires of each level at every table. The table shows the share of games won by either empire of a level; the rest were draws.

| Handicaps (yields and strength) | Games | Easy | Normal | Hard |
| --- | --- | --- | --- | --- |
| The old Easy and Normal AI (master, seeds 980001 on) | 300 | 7.7% | 14.0% | 75.0% |
| **Chosen:** Easy 40 and 15, Normal 20 and 5 (same seeds) | 300 | 2.0% | 17.3% | 80.0% |
| **Chosen**, seeds 970001 on | 300 | 2.7% | 14.3% | 82.3% |
| Easy 30 and 10, Normal 15 and 5 | 300 | 4.3% | 23.0% | 71.7% |
| Easy 40 and 10, Normal 20 and 5 | 300 | 2.7% | 20.0% | 77.0% |
| Easy 50 and 15, Normal 25 and 5 | 300 | 0.3% | 13.3% | 85.7% |

- Normal is about as strong as it was. Easy is clearly weaker than it was, and each level now wins about five to seven times as often as the one below.
- These are AI empires against each other. No one has yet played a full game against the new Easy or Normal, so the numbers may move after a playtest.

Runs: [chosen against milder](https://github.com/samcorcos/legatum/actions/runs/52795576894), [the other two settings](https://github.com/samcorcos/legatum/actions/runs/52795585645), [chosen against the old AI](https://github.com/samcorcos/legatum/actions/runs/52804894716).
