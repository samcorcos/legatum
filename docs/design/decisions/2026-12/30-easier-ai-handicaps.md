# 2026-12-30: Easy and Normal are the Hard AI with handicaps

Pull request [#4324](https://github.com/samcorcos/legatum/pull/4324).

**What the maintainer asked for:** "I want all of the AIs to be hard, just the same base engine as hard. But just with a bunch of nerfs." He suggested weaker units and slower Production and Science, with pointers from Civ 6, which gives the AI bonuses on high difficulties: "We basically just do the opposite of that. Make hard really good, and then nerf for normal and for easy." The exact numbers were left to us.

**Names (maintainer, same day):** the levels on screen are Normal, Easy and Very Easy: "Hard AI today is really just 'normal'".

| On screen | Id in code, saves and the simulator |
| --- | --- |
| Very Easy | `Easy` |
| Easy | `Normal` |
| Normal (the default) | `Hard` |

The ids stay because saved games, uploaded games, online rooms, remembered settings and the benchmarks all record them. `app/src/lobby.ts::LEVEL_LABEL` holds the names. **The rest of this file uses the ids.**

**Decided**

1. **One AI.** Easy, Normal and Hard empires all play the Hard AI, with its planning and battle search.
2. **Two handicaps.** An Easy or Normal AI empire makes less Production, Gold and Science in every city, and its units have less base combat strength. `crates/core/src/handicap.rs` holds the numbers.
3. **Hard has no handicap, and no level has a bonus.** This is principle 2 of the [Principles of AI Empires](../../principles-of-ai-empires.md), which already allows nerfs for easier levels.
4. **The player can see it.** Each cut is a line in the city and combat breakdowns and counts in every forecast (pillar 5). A player cannot open a rival city, so the lobby and How to Play say what each level does.
5. **Food is not cut,** so easier empires still grow and settle the map. Cities are not weaker to attack either: their armies already are. An easier AI's Air Defence does intercept with less strength, because it fights as a unit.

**Why:** Easy and Normal ran on older, weaker decision code that needed its own fixes. For example, neither ever paid for its own missions until #4022, so their games ran to turn 500. Every improvement to Hard now reaches every level.

**Numbers:** see "Measured" below.

## Measured

The levels and the numbers are ours, chosen from these runs; the maintainer left them to us.

| | Production, Gold and Science | Unit strength before bonuses |
| --- | --- | --- |
| Easy | 25% less | 20% less |
| Normal | 10% less | 5% less |

Six-player games, every people drawn at random. "Mixed" games have two AI empires of each level, and the table shows the share won by either empire of a level (the rest were draws). "All Easy" and "All Normal" show the median length, in turns, of games where every AI empire plays that level. All-Hard games ran a median of 279 turns (60 games).

| Handicaps (income and strength) | Mixed games | Easy | Normal | Hard | All Easy | All Normal |
| --- | --- | --- | --- | --- | --- | --- |
| **Chosen:** Easy 25 and 20, Normal 10 and 5 | 200 | 4.0% | 25.5% | 69.5% | 348 | 291 |
| Easy 20 and 25, Normal 10 and 10 | 200 | 7.5% | 25.5% | 65.0% | 360 | 298 |
| Easy 15 and 25, Normal 10 and 15 | 200 | 5.5% | 16.0% | 76.0% | 343 | 318 |
| Easy 15 and 20, Normal 5 and 10 | 200 | 7.0% | 25.5% | 66.0% | 331 | 291 |
| First try: Easy 40 and 15, Normal 20 and 5 | 300 | 2.0% | 17.3% | 80.0% | 410 | 322 |
| Easy 30 and 10, Normal 15 and 5 | 300 | 4.3% | 23.0% | 71.7% | | |
| Easy 40 and 10, Normal 20 and 5 | 300 | 2.7% | 20.0% | 77.0% | | |
| Easy 50 and 15, Normal 25 and 5 | 300 | 0.3% | 13.3% | 85.7% | | |
| The old Easy and Normal AI | 300 | 7.7% | 14.0% | 75.0% | | |

- The first four rows are 100 all-Easy, 100 all-Normal and 200 mixed games each, on the same seeds (1010001 on). The "First try" row's lengths come from 60 games each. The rows below the first four were played before #4312 and on other seeds, so compare them only roughly.
- Large income cuts make games too long: the first try had 11 of 60 all-Easy games reach the 500-turn limit. A smaller income cut with a larger strength cut keeps Easy easy and finishes sooner.
- All-Easy games still run long (10 of 100 reached turn 500). The maintainer expects that: "I would expect the games to drag on easy and normal." The easier levels are not meant to be competitive, so they need no strength benchmarks of AI against AI (maintainer, 2026-12-30). Benchmarks measure Hard.
- In mixed games Normal wins more often than the old Normal did, so it is probably a harder opponent than before. Easy wins less often than the old Easy.
- These games were played before the AI counted the handicaps in all of its own planning estimates (Codex's review of #4324). They were not rerun, because the easier levels need no benchmarks.
- These are AI empires against each other. No one has yet played a full game against the new Easy or Normal, so the numbers may move after a playtest.

Runs: [chosen, and 20/25 with 10/10](https://github.com/samcorcos/legatum/actions/runs/52815750595), [15/25 with 10/15, and 15/20 with 5/10](https://github.com/samcorcos/legatum/actions/runs/52815754958), [first try against 30/10](https://github.com/samcorcos/legatum/actions/runs/52795576894), [40/10 and 50/15](https://github.com/samcorcos/legatum/actions/runs/52795585645), [first try against the old AI](https://github.com/samcorcos/legatum/actions/runs/52804894716).
