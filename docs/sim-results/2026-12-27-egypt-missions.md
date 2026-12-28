# Why Egypt wins more with missions, 2026-12-27

Egypt in every game with five other peoples drawn at random, six Hard AI empires, Standard speed, 1,000 seeds (from 480001) played on all four arms. Rules 180 on this branch (182 once merged), the mission trees at `e1641c16d`. No game crashed. Runs: [52218583597](https://github.com/samcorcos/legatum/actions/runs/52218583597) (missions, standard) and [52217815939](https://github.com/samcorcos/legatum/actions/runs/52217815939) (no prizes, the Celts' tree). [One line for each game](2026-12-27-egypt-missions.tsv.gz).

| Arm | Egypt wins | Missions done | Cities at the end | Median last turn |
| --- | --- | --- | --- | --- |
| Standard, no missions | 23.4% | - | 9.1 | 255 |
| Missions | 33.3% | 6.5 | 8.9 | 250 |
| Missions, Egypt gets no prizes | 28.4% | 6.2 | 8.2 | 253.5 |
| Missions, Egypt has the Celts' tree and prizes | 24.9% | 5.9 | 9.6 | 256 |

An even share is 16.7%. Same-seed differences in Egypt's win rate, in points, with 95% ranges:

- Missions against standard: +9.9 ± 3.3
- No prizes against missions: -4.9 ± 3.2
- The Celts' tree against missions: -8.4 ± 3.2
- The Celts' tree against standard: +1.5 ± 3.2, so no extra that can be measured

**Egypt is about 7 points over an even share before missions. Its own mission tree adds about 10 more, and about half of those come from its prizes.** It is the tree, not missions in general: with the Celts' tree the extra is gone.

## Which missions

Egypt against the other peoples in the missions arm. Turns are the median from starting a mission to finishing it.

| Mission | Egypt did it | Others | Egypt's turns | Others' turns |
| --- | --- | --- | --- | --- |
| 1-1 Feed the starving south | 92% | 84% | 8 | 24 |
| 2-2 Farm the Fayum | 75% | 58% | 23 | 32 |
| 4-2 Drill the farmers | 53% | 35% | 12 | 28 |
| 5-1 Rescue the old kings | 48% | 18% | 13 | 28 |
| 6-1 Take back the canal | 36% | 6% | 10 | 9 |
| 3-2 Raise the river regiment | 39% | 47% | 49 | 26 |
| 4-1 Carry the Nile to port | 33% | 45% | 30 | 23 |

The others play their own missions in the same place, so this compares trees as well as peoples. The fast ones (1-1, 4-2, 5-1, 6-1) ask for buildings, soldiers, roads or Gold and no growth. That is what Egypt's surplus Food makes quickest. No run took out a single mission, so how much each adds to the win rate is not known.

## Prizes and Gold

| Gold spent on units, buildings and upgrades, each game | Egypt | Others |
| --- | --- | --- |
| Standard | 6,220 | 4,398 |
| Missions | 7,602 | 5,174 |
| Missions, Egypt gets no prizes | 6,431 | 5,328 |

Egypt's drawback is that a city either builds or grows. Gold gets round it: a city on Grow may still buy something every turn (`economy.rs::buy_check_cached` has no check for it). Its prizes of 450, 900, 1,000 and 1,200 Gold, and its free Bank and Stock Exchange, feed that gap.

## Recommendation (not built, not tested)

1. **Fix the tree first.** It is the whole of the extra. Make 1-1, 4-2, 5-1 and 6-1 ask for growth, which costs Egypt building time, and make the Gold prizes smaller.
2. **One drawback: "Gold can't buy buildings in Egyptian cities."** The river builds everything, so each building costs growth. Egypt keeps its Food, its soldiers and tiles for Gold, and every prize. It also reaches the 7 points Egypt has without missions, which no change to the tree can.

Egypt's rule before the Nile already refused Gold for buildings, and that refusal is still in the code (`BuyBlock::EgyptBuildingsNeedFood`). It differs from the Inca, who use no Gold at all.

Its size is a guess until it is run. At 2 Gold for each Production, everything Egypt buys is about 10% of what it makes without missions and 13% with them, and buildings are only part of that. So it should trim Egypt, not halve it. The AI would need to spend that Gold on soldiers and upgrades instead, or the test will overstate the cost.

Considered and dropped: no buying only while a city grows. A player could switch to a building for one turn, buy, and switch back, since switching is free.

These are AI games. A person may use Egypt's Gold better or worse than the AI does.
