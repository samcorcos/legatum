# Mission trees (beta): Hard AI benchmark, 2026-12-27

Six Hard AI empires, all 13 peoples, Standard, rules 177, commit `a8d49d926`. Later changes are not in these runs: new wording on a few German and Aztec cards, two Inca missions that went from five farms to four, one Swiss mission from three mines to two, and a city where a late mission scores now costs double to buy.

## Are missions worth playing?

Same maps, half the seats play missions and half ignore them, then the seats swap (400 seeds from 353000, 800 games, [run 52093951721](https://github.com/samcorcos/legatum/actions/runs/52093951721)). Empires that play missions won 419 games and empires that ignore them 335. The difference is 0.21 wins a seed, plus or minus 0.12.

## Missions on against missions off

800 seeds from 363000, each played both ways ([run 52093948274](https://github.com/samcorcos/legatum/actions/runs/52093948274)).

| | Missions on | Missions off |
| --- | --- | --- |
| Median last turn | 253 | 256 |
| Won on VP / by capitals | 730 / 65 | 759 / 40 |
| Reached the turn limit | 3 | 0 |
| Best people's win rate over the worst's | 3.2 | 3.3 |

Wins per seat, in percent (a fair share is 16.7; about 1.9 points of standard error each):

| People | On | Off |
| --- | --- | --- |
| Egypt | 31.7 | 26.9 |
| Rome | 21.7 | 14.1 |
| Inca | 17.2 | 18.0 |
| Switzerland | 16.9 | 14.8 |
| Byzantium | 16.7 | 12.6 |
| India | 16.6 | 16.3 |
| Athens | 16.4 | 14.8 |
| Russia | 16.4 | 18.0 |
| Aztecs | 14.8 | 19.8 |
| Sparta | 13.8 | 14.9 |
| Germany | 13.0 | 18.4 |
| Mongols | 11.1 | 8.2 |
| Celts | 9.8 | 18.9 |

Winners hold 8.0 VP from missions on average, the others 4.2.

## How many missions get done

| Chapter | Begun | Scored |
| --- | --- | --- |
| 1 | 94% | 85% |
| 2 | 78% | 50% |
| 3 | 45% | 14% |
| 4 | 12% | 1% |

## What is still wrong

- The spread between peoples is about twice the 1.5 target, with or without missions. Missions neither cause nor cure it, but they do move the Celts, the Aztecs and Germany down and Rome up. An earlier 800-seed run on the same seeds, before the review fixes, had the Celts at 15.8% and a spread of 2.2, so single-people figures move a good deal between versions.
- The AI hardly ever finishes chapter 4, scored Rome's "The colony at Colchester" once in 369 tries, and never scored Sparta's "Xanthippus at Carthage" in 369. This measures the AI, not whether a person can do them.
