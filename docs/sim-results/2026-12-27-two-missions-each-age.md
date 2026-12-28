# Two missions an Age against the old mission trees, 2026-12-27

1,000 seeds (from 440001), each played on both, six Hard AI empires drawn from all 13 peoples, Standard, missions on ([run 52197480467](https://github.com/samcorcos/legatum/actions/runs/52197480467), free runners). **New** is `cb0dec6d9` (rules 180 on this branch, 182 once merged: eight chapters of two missions, 1 VP each, two under way). **Old** is `master` at `456f86812` (four chapters of three missions, later ones worth 2 and 3 VP, three under way, a world wonder worth 1 VP). The new arm also has a newer mission AI, so the gap between them is rules and AI together. No game crashed.

Data: [new](2026-12-27-two-missions-each-age-new.json.gz), [old](2026-12-27-two-missions-each-age-old.json.gz), cut down to what `tools/sim/mission_report.py` reads. Unzip and run `python3 tools/sim/mission_report.py new=FILE`. The variants further down have [one line for each game](2026-12-27-two-missions-each-age-variants.tsv.gz).

**Games without missions did not change.** 120 paired games on `cb0dec6d9` and `456f86812` are identical in every recorded field except clock time ([run 52197497257](https://github.com/samcorcos/legatum/actions/runs/52197497257)).

## Length

| | New | Old |
| --- | --- | --- |
| Median last turn | 272 | 253 |
| 90th percentile | 347 | 318 |
| Longer than 300 turns | 29.5% | 15.6% |
| No winner | 2 | 1 |
| Won on VP / by capitals / other | 854 / 135 / 11 | 917 / 79 / 4 |
| Turn of the win: 10%, 25%, 50%, 75%, 90% | 220, 242, 272, 308, 345 | 212, 229, 253, 282, 318 |

On the same seed the new game is 19.8 turns longer on average (standard error 2.0). It is longer on 623 seeds and shorter on 373. The gap between the medians is 19 turns (95% range 14 to 25).

## Where VP come from

| VP each | New winner | Old winner | New others | Old others |
| --- | --- | --- | --- | --- |
| Missions | 8.05 | 8.13 | 4.34 | 4.15 |
| Captured capitals | 2.43 | 1.75 | 0.11 | 0.14 |
| World wonder | 0 | 0.97 | 0 | 0.44 |
| Missions finished | 8.1 | 6.7 | 4.7 | 4.1 |

A new winner needs about 1.4 more finished missions, and gets nothing for the wonder nearly every old winner held. New winners finish one mission about every 25 turns (median turn of the 1st to 8th: 68, 89, 113, 147, 174, 198, 222, 241).

The sole VP leader at turn 100 goes on to win 29% of the time (31% old), at turn 150 34% (37% old). In 46% and 37% of games the lead is tied then.

## Missions finished in each chapter

| Chapter (Age) | Began one | Did one | Did both | First done, turns after the Age began | Stuck |
| --- | --- | --- | --- | --- | --- |
| 1 (2) | 99% | 97% | 75% | 23 | 3% |
| 2 (3) | 96% | 89% | 52% | 37 | 7% |
| 3 (4) | 89% | 76% | 34% | 45 | 14% |
| 4 (5) | 75% | 56% | 22% | 81 | 20% |
| 5 (6) | 56% | 28% | 3% | 73 | 27% |
| 6 (7) | 28% | 12% | 2% | 71 | 12% |
| 7 (8) | 12% | 3% | 0% | 61 | 8% |
| 8 (9) | 1% | 0% | 0% | 128 | 0% |

Shares are of the empires alive when the Age began. Stuck: the first chapter an empire has done neither mission of, 25 turns after the next Age began.

The Ages are not what holds empires back: the first mission of a chapter comes 23 to 81 turns after its Age opens it. The last Age is hardly played. 8-1 was finished in 1 game of 1,000 and 8-2 in 5, a median 9 turns before the end, so its prize of Future Age units almost never matters.

## Both missions of a pair, or one

| Chapter | Winners: both / one / neither | Others: both / one / neither |
| --- | --- | --- |
| 1 | 85 / 15 / 0 | 73 / 23 / 4 |
| 2 | 80 / 20 / 0 | 46 / 41 / 13 |
| 3 | 60 / 40 / 0 | 29 / 42 / 29 |
| 4 | 56 / 42 / 3 | 15 / 32 / 53 |
| 5 | 9 / 60 / 30 | 2 / 18 / 81 |
| 6 | 5 / 32 / 62 | 1 / 6 / 94 |

Percent of pairs. With the same number of missions done, empires that have gone deeper win more often than those that did both of more pairs:

| Turn | Missions done | Win rate, fewer pairs done twice | Win rate, more pairs done twice |
| --- | --- | --- | --- |
| 125 | 4 | 34% (one pair, 131 empires) | 26% (two pairs, 526) |
| 150 | 5 | 41% (one pair, 75) | 28% (two pairs, 522) |
| 150 | 6 | 40% (two pairs, 77) | 28% (three pairs, 111) |
| 175 | 5 | 30% (one pair, 310) | 21% (two pairs, 725) |
| 175 | 6 | 33% (two pairs, 338) | 26% (three pairs, 207) |

This compares empires that chose differently, so it does not prove that going deeper causes the wins.

## Win rate for each people

A fair share is 16.7%. The range is 95% for that people alone.

| People | New | Range | Old | Missions finished |
| --- | --- | --- | --- | --- |
| Egypt | 32.0 | 27.9–36.4 | 29.1 | 6.2 |
| Sparta | 20.6 | 17.2–24.5 | 13.4 | 4.7 |
| Germany | 19.6 | 16.2–23.5 | 13.1 | 5.6 |
| Inca | 18.8 | 15.5–22.7 | 16.4 | 5.5 |
| Rome | 17.9 | 14.7–21.7 | 22.7 | 4.0 |
| Switzerland | 17.6 | 14.3–21.3 | 16.4 | 6.1 |
| Russia | 15.4 | 12.4–19.0 | 20.0 | 5.2 |
| India | 14.8 | 11.8–18.4 | 13.3 | 4.9 |
| Aztecs | 14.6 | 11.6–18.2 | 13.9 | 4.2 |
| Byzantium | 14.0 | 11.2–17.3 | 17.0 | 5.9 |
| Celts | 10.9 | 8.4–14.0 | 13.4 | 5.4 |
| Mongols | 10.6 | 8.1–13.6 | 13.7 | 4.6 |
| Athens | 10.1 | 7.7–13.3 | 14.1 | 6.0 |

Best over worst is 3.2 (95% range 2.7 to 4.6), against 2.2 on the old trees and a target of 1.5.

## The great deeds

| People | Mission | Saw its Age | Began | Done | Turn done, 10% / median / 90% |
| --- | --- | --- | --- | --- | --- |
| Athens | 4-1 | 443 | 77% | 60% | 151 / 191 / 255 |
| Byzantium | 4-1 | 474 | 82% | 54% | 178 / 208 / 275 |
| Celts | 4-1 | 455 | 68% | 46% | 158 / 199 / 273 |
| Egypt | 6-2 | 438 | 32% | 2% | 207 / 247 / 362 |
| Germany | 4-1 | 426 | 85% | 17% | 180 / 236 / 306 |
| Inca | 7-1 | 321 | 4% | 0% | 346 / 346 / 346 |
| India | 7-2 | 330 | 5% | 1% | 244 / 303 / 448 |
| Mongols | 4-2 | 430 | 67% | 18% | 156 / 197 / 274 |
| Rome | 1-2 | 446 | 96% | 1% | 161 / 222 / 233 |
| Sparta | 5-1 | 455 | 53% | 1% | 218 / 265 / 349 |
| Switzerland | 7-1 | 322 | 33% | 2% | 221 / 310 / 351 |

Percent of the empires that saw its Age. The Aztecs and Russia have none.

## Missions hardly ever finished

Chapters 1 to 6, done by fewer than 1 in 20 of the empires that saw their Age. Nearly every mission of chapters 7 and 8 belongs here too, because games end first.

| People | Mission | Saw its Age | Began | Done |
| --- | --- | --- | --- | --- |
| Athens | 5-2 | 437 | 74 | 6 |
| Athens | 6-1 | 424 | 117 | 18 |
| Aztecs | 5-2 | 420 | 70 | 19 |
| Aztecs | 6-1 | 410 | 18 | 0 |
| Byzantium | 6-1 | 446 | 73 | 0 |
| Byzantium | 6-2 | 446 | 86 | 9 |
| Celts | 6-1 | 442 | 80 | 17 |
| Celts | 6-2 | 442 | 107 | 2 |
| Egypt | 6-2 | 438 | 139 | 9 |
| Germany | 6-1 | 411 | 19 | 4 |
| Inca | 6-1 | 423 | 73 | 10 |
| Inca | 6-2 | 423 | 104 | 10 |
| India | 6-1 | 414 | 28 | 1 |
| India | 6-2 | 414 | 39 | 17 |
| Mongols | 5-2 | 397 | 75 | 11 |
| Mongols | 6-2 | 373 | 48 | 0 |
| Rome | 1-2 | 446 | 426 | 4 |
| Russia | 6-2 | 425 | 59 | 1 |
| Sparta | 5-1 | 455 | 239 | 5 |
| Sparta | 6-1 | 443 | 5 | 1 |
| Sparta | 6-2 | 443 | 55 | 5 |

## What would shorten the game

Four variants of the new trees, 600 games each on seeds 440001 to 440600, compared with the same seeds of the new arm above. Every run finished with no crash: [three under way and less effort](https://github.com/samcorcos/legatum/actions/runs/52200918872), [the two AI variants](https://github.com/samcorcos/legatum/actions/runs/52201120566). They ran on scratch branches. **Less effort** was then adopted (rules 180); the other three are not in the game.

- **Less effort:** about 30% less Gold, work, waiting and growth asked for ([all 193 numbers](2026-12-27-two-missions-each-age-lighter-numbers.md)).
- **Three under way:** three missions at once instead of two.
- **Steadier AI:** it drops a mission only for one worth four times as much, not twice.
- **Deeper AI:** it values opening the next Age 2.5 times as much.

| | New, as it is | Less effort | Three under way | Steadier AI | Deeper AI | Old trees |
| --- | --- | --- | --- | --- | --- | --- |
| Median last turn | 274 | 249 | 255 | 268 | 272 | 253 |
| Turns against new, same seed | | −23.2 ± 5.0 | −17.3 ± 4.6 | −2.4 ± 4.7 | −0.2 ± 4.5 | −21.3 ± 5.1 |
| Turns against old, same seed | +21.3 ± 5.1 | −1.9 ± 4.7 | +4.0 ± 4.7 | +18.8 ± 5.0 | +21.1 ± 5.0 | |
| Past turn 300 | 30.0% | 16.5% | 17.8% | 26.7% | 28.8% | 15.0% |
| Past turn 300, points against new | | −13.5 ± 4.3 | −12.2 ± 4.2 | −3.3 ± 4.4 | −1.2 ± 4.3 | −15.0 ± 4.5 |
| Best over worst win rate (95% range) | 3.3 (2.6–5.2) | 4.0 (3.2–6.1) | 4.5 (3.3–7.7) | 4.1 (2.9–7.0) | 3.2 (2.7–5.6) | 2.8 (2.4–4.4) |
| Its change against new (95% range) | | +0.7 (−1.2 to +3.1) | +1.3 (−1.0 to +4.3) | +0.9 (−1.0 to +3.3) | −0.1 (−1.4 to +1.5) | −0.4 (−2.1 to +1.0) |
| Egypt's win rate, best in every column | 32.4% | 37.4% | 35.9% | 31.7% | 31.3% | 31.7% |
| Winners' pairs: both / one / neither | 39 / 28 / 33 | 44 / 29 / 27 | 47 / 23 / 30 | 39 / 28 / 33 | 38 / 29 / 33 | |
| Both, points against new (95% range) | | +5.4 (3.9–6.9) | +8.1 (6.7–9.5) | +0.1 (−1.1 to +1.6) | −0.6 (−1.8 to +0.7) | |
| Missions a winner finishes | 8.0 | 8.6 | 8.6 | 8.1 | 8.1 | 6.6 |
| Won by capitals | 83 | 47 | 40 | 80 | 83 | 52 |

± is a 95% range. Winners' pairs count every chapter whose Age had begun, 1 to 8.

Winners who did both missions of a pair, by chapter:

| Chapter | New | Less effort | Three under way | Steadier AI | Deeper AI |
| --- | --- | --- | --- | --- | --- |
| 1 | 85% | 86% | 86% | 84% | 82% |
| 2 | 81% | 84% | 90% | 82% | 78% |
| 3 | 60% | 64% | 75% | 60% | 59% |
| 4 | 55% | 63% | 66% | 56% | 55% |
| 5 | 8% | 16% | 21% | 10% | 11% |
| 6 | 6% | 7% | 8% | 5% | 7% |

- **Less effort brings the length back to the old trees' and is the one to take.** It is also 5.8 ± 4.7 turns shorter than three under way, and keeps the choice of two.
- **No variant fixes balance.** The changes in best over worst are all within luck. Less effort may help Egypt (+5.0 ± 5.8 points), so Egypt needs its own look.
- **No variant makes the last Age matter.** Chapter 8 was reached and a mission in it finished in at most 6 of 600 games.
- **These two AI habits do not explain the length.** Changing them moved it by less than luck. A better AI in other ways could still finish sooner.
- Four variants were tried on one set of seeds, so check the chosen numbers once more on new seeds.

## Rome's Colonia

300 games with Rome in each, seeds 450001 to 450300, the same for all four ([level 2](https://github.com/samcorcos/legatum/actions/runs/52200936080), [as it is, and moved](https://github.com/samcorcos/legatum/actions/runs/52200952845)). No crash. **Moved** makes 1-2 `Grow(2)` and two melee units, and makes 5-1 the Colonia and a wall (its two melee units and two repelled attacks are dropped).

| | As it is | Level 2 veteran | Moved | Moved, level 2 |
| --- | --- | --- | --- | --- |
| 1-2 finished | 4 | 38 | 279 | 279 |
| 5-1 finished | 39 | 44 | 0 | 7 |
| Rome ever had a veteran ready to found | 7 | 84 | 2 | 24 |
| Colonia founded | 4 | 39 | 1 | 8 |
| Missions Rome finishes | 4.0 | 4.1 | 5.4 | 5.5 |
| Rome's win rate | 16.3% | 15.3% | 15.7% | 16.0% |
| Win rate, points against as it is | | −1.0 ± 2.5 | −0.7 ± 4.7 | −0.3 ± 4.8 |
| Turns against as it is | | −0.9 ± 2.0 | +1.5 ± 6.7 | −0.2 ± 6.5 |

Empires and games out of 300.

- **The rule:** a level 3 veteran is out of reach in the second Age. Asking for level 2 gives 12 times as many ready founders.
- **The AI:** even at level 2 only 84 of 300 Romes got one, and fewer than half of those founded. It fights too little to raise veterans. A person can plan for it.
- **Moving it frees 1-2 but blocks 5-1.** Rome finishes about 1.4 more missions, mostly early, and wins no more often. These runs cannot rule out a change of 5 points either way.

## What the AI explains

- It began missions 72,133 times to finish 31,578 (old: 51,227 for 26,989). It drops and restarts work, most of all missions that need a war, a veteran or a partner.
- A winner spends half the time of its two hands on missions it goes on to finish.
- A person can plan a war or a veteran for a mission. Low counts for those say little about how hard they are for a person.
