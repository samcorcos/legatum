# A missing Factory does not show that the Aztecs stopped too early

In the [Normal census](https://github.com/samcorcos/legatum/issues/1160#issuecomment-8285079297), 648 of 1,864 Aztec seats started Buy back the oil. At game end 144 still scored it and 15 had scored it before losing the city. Counting those 15 as failures would overstate how often the AI failed to finish.

The [review of #5182](https://github.com/samcorcos/legatum/issues/5182#issuecomment-8285212318) narrowed the possible cases. Each row keeps only seats from the previous row.

| Evidence in the reports | Seats | Share of all Aztec seats |
|---|---:|---:|
| Started but never scored | 489 | 26.2% |
| Stopped or restarted at least once | 448 | 24.0% |
| Finished a Factory somewhere during the game | 314 | 16.8% |
| Began another mission at least 16 turns after a start | 302 | 16.2% |
| No mission scored in the five turns after the inferred stop | 281 | 15.1% |

The estimate assumes a replacement starts the turn after a stop. Of those 281 seats, 187 would have to qualify to reach the proposed 10% threshold. The reports cannot show whether the savings requirement was met and a safe host was already building a Factory that it finished within five turns. In 225 seats a mission begun after a possible stop eventually scored.

Two parts of the shared AI can overstate the wait. An unfinished Factory shows zero progress on the building deed, so after turn 25 of the mission the AI adds a turn of delay for each further turn. It can also count the same work twice by pricing the remaining Production and adding up to eight turns for the current build, even when that build is the required Factory.

In the [Byzantine trial](https://github.com/samcorcos/legatum/issues/5003), keeping a similar mission going gave 68 more scores by turn 200 but only 27 more by game end. Wins went from 44 to 45. Before trying this again, look for evidence across factions or in current human games that finishing sooner changes who wins.
