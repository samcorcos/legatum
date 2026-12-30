# Blitz: simulation results (2026-12-18, issue 2188)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). `--blitz` and `blitz_bars.py` still exist at commit `1d7ca65f5b`.

All games: Small map, 4 Hard AI empires drawn at random from the 13 factions, 40 turns. Run on a laptop (a 40-turn game takes about a tenth of a second, so these do not need the hosted benchmark).

Reproduce the validation batch and its numbers:

```sh
legatum-sim --blitz --games 1300 --seed 30001 --players 4 --map-size small --difficulty hard --random-all-factions --label blitz-v1
python3 tools/sim/blitz_bars.py docs/sim-results/<date>-blitz-v1.json
```

The simulator's own report for that batch is `2026-12-18-blitz-v1-report.md`.

## Validation: 1,300 games on seeds 30001 onward (not used for tuning)

| Bar | Target | Result | |
| --- | --- | --- | --- |
| One winner | draws at most 1% | 0.0% | pass |
| A whole arc | median empire: at least 4 cities, 12 technologies, 8 buildings | 4 cities, 15 technologies, 10 buildings | pass |
| Units stay current | the most advanced empire of the median game crosses at most two eras | median ends in Medieval (two eras); 5.5% of games go past it | pass |
| Empires compete | war in at least 80% of games, a city changing hands in at least 50%, an elimination in at most 10% | 85.1%, 58.0%, 3.5% | pass |
| Small empires do not win | the winner holds 1 or 2 cities in at most 5% of games | 0.0% | pass |
| The last turn does not decide it | first place changes on turn 40 in at most 20% of games | 9.0% | pass |
| Open to the end | the turn-20 score leader wins at most 50% (chance is 25%) | 60.3% (57% in games without India) | **miss** |
| Factions (reported, not gated) | no faction above 3 times another, India aside | 2.14 times without India; 4.19 times with India (India wins 60%) | India is the tracked exception |

Other readings: the winner's score is a median 10% above second place. The score leader goes on to win 51% of the time from turn 10, 60% from turn 20, 71% from turn 30, 79% from turn 35 and 91% from turn 39. Median citizens 19; mean VP 0.8.

Faction win rates in that batch (374 to 425 seats each; a fair share is 25%): India 60%, Celts 31%, Athens 30%, Inca 26%, Sparta 25%, Russia 22%, Rome 22%, Switzerland 21%, Aztecs 20%, Egypt 19%, Mongols 19%, Byzantium 16%, Germany 14%.

## How the rules were chosen (tuning seeds 5001 and 20001 onward)

Pacing, 60 to 200 games a setting, scored with a first-draft formula:

| Setting | Cities | Technologies | Most advanced era reached | War declared | City changed hands |
| --- | --- | --- | --- | --- | --- |
| Standard rules | 1.3 | 6.8 | Ancient or Classical | 47% | 27% |
| 3 Settlers, research at a third | 3.7 | 17.5 | Medieval in 41 of 60 games, Renaissance in 15, Industrial in 4 | 97% | 77% |
| 3 Settlers, research at half | 3.8 | 14.2 | Medieval in 54 of 60 | 90% | 67% |
| 2 Settlers, research at half | 2.9 | 13.3 | Medieval in 51 of 60 | 83% | 58% |
| 3 Settlers, research at full price | 3.8 | 9.2 | Classical in 44 of 60 | 92% | 73% |

- **Research at a third is too fast.** A third of games crossed three or four eras: the unit-obsolescence problem that removed Quick. Half price crosses two.
- **Nobody trains a Settler in 40 turns.** Cities end at one plus the starting Settlers plus conquests. A flat Settler price (no 50 Production rise per city) left cities at 2.3 with one starting Settler and 3.1 with two, so the switch was deleted and the head start kept.

Score formula, re-scored on 1,300 games (3 Settlers, research at half):

| Formula (city, building, technology, citizen, VP) | Draws | Notes |
| --- | --- | --- |
| 100, 0, 40, 20, 300 | 2.8% | Celts win 66% and Athens 63%: their goals land by turn 40 and a goal is 2 VP |
| 100, 0, 40, 20, 100 | 4.5% | Celts 38%, Athens 31% |
| 100, 0, 40, 20, 0 | 4.7% | VP worth nothing: wonders, capitals and goals stop mattering |
| **100, 50, 40, 10, 100** | 0.9% | chosen; the VP and citizens tie-breaks remove the remaining draws |

A search over 486 simple formulas found none that brought India under 50%.

## Tried and dropped

- **The coalition and the AI's "runaway" read following the score race** (a 24% score lead read as the pact's 3 VP). 1,300 games: the turn-20 leader still won 62.4%, wars 86.5%, captures 60.3%: no change, because the winner's lead is typically 10%, far under the threshold. Reverted.
- **A flat Settler price.** See above.

## India

400 games with India in every game (seeds 5001 onward): India wins 66%. With one of its rules switched off: Food bonus off 60%, network off 40%, close cities off 33%. The head start hands India a finished city network on turn 2 that the standard game makes it build over 60 turns, and its drawback (corruption beyond 4 tiles) never applies to cities that close. Tracked as a follow-up; the score formula was deliberately not bent to hide it.

## Update 2026-12-21: Hard builds for the score

Hard now spends the last 15 turns on buildings that finish in time (gene `score_finish`, #2233). The bars above were measured before that. Off against on, with the search layers players meet, on 1,300 games: `docs/learnings/2026-12/21-blitz-hard-builds-for-score.md`.
