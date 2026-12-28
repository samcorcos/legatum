# The final mission trees, 2026-12-28

Six Hard AI empires, Standard speed, fresh seeds, no crashes. Ranges are 95%.

- **Final:** `02daf0713` with missions on.
- **Previous:** `e1641c16d` (`636ca3eb5` with master merged in), missions on.
- **Old:** `master` at `0b5d72547`, missions on: the old trees and the old mission AI.

**Nothing here is a reason to hold the merge.** Length and balance match the old trees within the error. Rome wins less than on the old trees, and lands near an even share.

Runs: [final against old](https://github.com/samcorcos/legatum/actions/runs/52228626442), [previous against old](https://github.com/samcorcos/legatum/actions/runs/52228669781) on the same seeds (its old arm came out the same, game for game), [missions off](https://github.com/samcorcos/legatum/actions/runs/52228612627), [Egypt](https://github.com/samcorcos/legatum/actions/runs/52228655479), [Rome](https://github.com/samcorcos/legatum/actions/runs/52228640834). [One line for each game](2026-12-28-final-mission-trees.tsv.gz).

## Games without missions

200 paired games of `02daf0713` and `0b5d72547` (from seed 520001) are identical in every recorded field except clock time.

## Length and leaders, 1,000 seeds from 500001

| | Final | Previous | Old |
| --- | --- | --- | --- |
| Median last turn | 255 | 252 | 253 |
| Mean last turn | 262.2 | 259.3 | 261.4 |
| Past turn 300 | 17.9% | 17.3% | 18.0% |
| Best people's win rate to the worst's | 2.55 (2.15 to 3.73) | 3.17 (2.51 to 4.48) | 2.41 (1.93 to 3.47) |
| Sole leader at turn 100 goes on to win | 28.6% of 496 | 27.1% of 491 | 32.0% of 528 |
| Sole leader at turn 150 goes on to win | 33.9% of 610 | 31.0% of 668 | 35.4% of 585 |

In the other games the lead was tied. On the same seed, final is +0.8 ± 3.6 turns against old and +2.9 ± 3.3 against previous.

## Win rate by people

| People | Final | Previous | Old | Final minus old |
| --- | --- | --- | --- | --- |
| Egypt | 28.4% (24.0 to 32.5) | 31.9% | 25.6% | +2.8 ± 4.4 |
| Germany | 19.2% (15.3 to 22.6) | 17.2% | 16.3% | +2.9 ± 4.5 |
| Switzerland | 18.8% (15.2 to 22.5) | 19.7% | 18.8% | +0.0 ± 4.2 |
| Byzantium | 18.1% (14.9 to 21.7) | 17.3% | 16.0% | +2.2 ± 4.4 |
| Russia | 17.8% (14.4 to 21.4) | 17.8% | 15.8% | +2.0 ± 4.2 |
| Sparta | 17.5% (13.9 to 21.0) | 16.2% | 14.7% | +2.7 ± 4.1 |
| Inca | 17.1% (13.9 to 20.7) | 19.9% | 16.5% | +0.6 ± 4.1 |
| Rome | 16.1% (12.9 to 19.7) | 14.8% | 24.2% | **-8.1 ± 4.0** |
| India | 14.1% (11.2 to 17.4) | 12.3% | 15.4% | -1.3 ± 4.0 |
| Aztecs | 13.3% (10.7 to 16.5) | 12.7% | 13.8% | -0.4 ± 3.9 |
| Mongols | 13.1% (9.8 to 16.3) | 15.3% | 10.6% | +2.4 ± 3.7 |
| Athens | 12.2% (9.1 to 15.1) | 10.1% | 14.1% | -1.9 ± 3.9 |
| Celts | 11.2% (8.5 to 14.3) | 11.8% | 14.8% | -3.6 ± 3.8 |

An even share is 16.7%. No people differs from the previous trees by more than the error.

## Egypt, 1,000 seeds from 540001, Egypt in every game

| | With missions | Without |
| --- | --- | --- |
| Final trees | 29.5% ± 2.8 | 25.1% ± 2.7 |
| [Previous trees, other seeds](2026-12-27-egypt-missions.md) | 33.3% | 23.4% |

Missions now add 4.4 ± 3.2 points, down from 9.9 ± 3.3. Egypt is still about 8 points over an even share without them. Here 18.2% of games with missions run past turn 300, against 9.3% without.

## Rome, 300 seeds from 560001, Rome in every game

Rome wins 12.0% ± 3.7, against 9.3% ± 3.3 on the previous trees (+2.7 ± 4.2).

| Mission | Began | Finished | Median turn finished |
| --- | --- | --- | --- |
| 1-2 Give land to the poor | 282 | 233 (78% of games) | 79 |
| 2-2 Settle among enemies (the Colonia) | 285 | 32 (11%) | 187 |
| 5-1 Sail in winter | 83 | 10 (3%) | 277 |

The Colonia is the weak one. In 170 of the 253 games where it began and was not finished, it was still under way at the end. In 144 of those the Walls stood and only the Colonia itself was missing. It probably ties up one of Rome's two places: 3-2 began in 106 games, against 214 on the previous trees, and Rome finishes 4.8 missions against 5.4.

## Missions finished

Share of the 1,000 games' empires that finished each mission, route 1 / route 2, in percent.

| People | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Athens | 79 / 91 | 85 / 54 | 71 / 68 | 68 / 51 | 38 / 3 | 4 / 6 | 0 / 1 | 0 / 0 |
| Aztecs | 62 / 90 | 36 / 76 | 52 / 26 | 31 / 15 | 15 / 2 | 2 / 14 | 0 / 0 | 0 / 0 |
| Byzantium | 94 / 87 | 83 / 42 | 65 / 83 | 52 / 67 | 3 / 30 | 0 / 3 | 0 / 2 | 0 / 0 |
| Celts | 67 / 92 | 82 / 85 | 28 / 57 | 43 / 56 | 27 / 11 | 5 / 0 | 2 / 1 | 0 / 0 |
| Egypt | 96 / 93 | 85 / 75 | 77 / 40 | 29 / 59 | 44 / 15 | 5 / 6 | 0 / 3 | 0 / 0 |
| Germany | 96 / 94 | 61 / 75 | 74 / 54 | 15 / 35 | 8 / 23 | 1 / 9 | 0 / 0 | 0 / 0 |
| Inca | 95 / 79 | 94 / 74 | 72 / 47 | 61 / 33 | 26 / 32 | 5 / 4 | 0 / 0 | 0 / 0 |
| India | 84 / 91 | 91 / 45 | 45 / 47 | 41 / 45 | 7 / 5 | 1 / 5 | 0 / 2 | 0 / 0 |
| Mongols | 91 / 66 | 63 / 53 | 57 / 51 | 44 / 20 | 31 / 2 | 15 / 0 | 1 / 0 | 0 / 0 |
| Rome | 94 / 84 | 80 / 14 | 74 / 8 | 46 / 56 | 5 / 28 | 9 / 9 | 6 / 0 | 0 / 0 |
| Russia | 92 / 83 | 83 / 56 | 77 / 23 | 51 / 18 | 30 / 36 | 24 / 0 | 0 / 5 | 0 / 0 |
| Sparta | 64 / 93 | 78 / 66 | 24 / 72 | 56 / 41 | 1 / 20 | 0 / 3 | 0 / 0 | 0 / 0 |
| Switzerland | 91 / 79 | 90 / 30 | 85 / 43 | 75 / 24 | 46 / 17 | 25 / 28 | 1 / 1 | 0 / 0 |

35 of the 208 missions were never finished, all in chapters 6 to 8. The number of times each began is in brackets:

- Athens: 7-1 (26), 8-1 (1), 8-2 (6)
- Aztecs: 7-2 (44), 8-1 (0), 8-2 (2)
- Byzantium: 8-2 (1)
- Celts: 8-1 (2), 8-2 (1)
- Egypt: 8-1 (0), 8-2 (3)
- Germany: 7-1 (24), 7-2 (25), 8-1 (0), 8-2 (0)
- Inca: 7-2 (9), 8-1 (0), 8-2 (0)
- India: 7-1 (10), 8-1 (4), 8-2 (3)
- Mongols: 6-2 (91), 7-2 (4), 8-1 (0), 8-2 (0)
- Rome: 8-1 (2), 8-2 (16)
- Russia: 7-1 (12), 8-1 (14)
- Sparta: 7-1 (7), 7-2 (8), 8-1 (0), 8-2 (0)
- Switzerland: 8-1 (1), 8-2 (7)

Chapters 7 and 8 mostly start too late to finish. Two began often enough to matter: Mongols 6-2 and Aztecs 7-2. Both ask for three soldiers kept abroad, and in none of the games still under way at the end was that part done. Celts 6-2 (1 of 109) and Sparta 5-1 (3 of 279) ask for soldiers abroad too. Other missions with that task do get finished, so it can be done; the AI is poor at it.

## Worth doing after the merge

1. Teach the AI to keep soldiers abroad, or ask for fewer soldiers and turns.
2. Stop the Colonia holding a mission place for most of the game: an easier Colonia, or an AI that sets it aside.
3. Egypt's strength without missions, in the [Egypt report](2026-12-27-egypt-missions.md).
