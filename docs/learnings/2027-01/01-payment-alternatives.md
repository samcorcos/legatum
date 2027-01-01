# A mission that scored later was often still locked at the first choice

The Normal AI sometimes stops a mission asking for payment in a peace agreement and starts another mission the next turn. Could it have chosen that second mission from the start? The [1,024 paired games](https://github.com/samcorcos/legatum/actions/runs/53149115683) from [the payment study](https://github.com/samcorcos/legatum/issues/5137#issuecomment-8283156333) let us rule out one proposed test without running more games.

The [independent recount](https://github.com/samcorcos/legatum/issues/5146#issuecomment-8283309310) used one copy of each game and counted each seat once, from its first payment mission start. The pooled group includes the Aztecs, Byzantium, Germany, Rome, Russia and Switzerland. Each row keeps the conditions above it.

| Condition | Aztecs (317 starters) | All six (911 starters) |
| --- | ---: | ---: |
| No known campaign against the payer at the start. The AI switched for a better offer before the payment deadline and a mission ordered the next turn eventually scored. | 106 | 189 |
| That mission scored on that attempt by the original payment deadline. | 56 | 111 |
| None of its deeds required war. | 29 | 75 |
| Its chapter was already open when the AI chose the payment mission. | 14 | 27 |
| It was not already underway. | 8 | 18 |

The deadline was the original decision turn plus the AI’s estimated turns to payment. The proposed test required at least 10% of first starters in each group, or 32 Aztec and 92 pooled seats. Even without the deadline, only 12 and 26 seats met the other conditions. Checking for a legal host city and compatibility with a second mission could only reduce those counts.

We dropped the proposal to test doubling the payment delay. A later score alone cannot tell us whether the AI undervalued an alternative at the original decision. Check chapter access and active missions first. We tested no AI change, so the study cannot tell us how win rate or victory point share would change.
