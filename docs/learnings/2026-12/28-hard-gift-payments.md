# Hard lost no fewer cities when it saved for larger gifts

2026-12-28, #3888. Keep Hard’s existing Gift payments. Sending a few Gold each turn can leave little for defence, but delaying payment can also postpone a mission prize, including troops. We required fewer cities lost while a Gift deed was open without a clear decline in prizes or wins. Neither pilot cleared the city-loss test across the whole table, so neither advanced to 300 pairs.

Each pilot compared current Hard (`c975271f8`) with one alternative over 30 paired seeds. Each game had six random distinct Hard factions, missions and deals on, matching seats and no panics. The whole table changed all six seats. The split changed only one seat, rotating by seed modulo six, and measured that seat. Those two comparisons reuse seeds within each pilot. Compare each alternative with its own baseline.

| Pilot and seats | Cities lost / open turns | Prizes / started slots | Median turns to prize | Median Gold at loss |
| --- | --- | --- | --- | --- |
| [Full payment, whole](https://github.com/samcorcos/legatum/actions/runs/52450994514) | 32/1,426 → 78/2,124 | 70/99 → 68/102 | 24 → 26 | 89.5 → 175 |
| [Full payment, split](https://github.com/samcorcos/legatum/actions/runs/52450990931) | 6/174 → 3/267 | 13/17 → 13/16 | 20 → 20 | 159.5 → 32 |
| [10 Gold minimum, whole](https://github.com/samcorcos/legatum/actions/runs/52456084764) | 41/1,746 → 49/1,795 | 80/109 → 79/110 | 28 → 25 | 86 → 90 |
| [10 Gold minimum, split](https://github.com/samcorcos/legatum/actions/runs/52456081621) | 8/258 → 8/258 | 11/17 → 11/17 | 13 → 13 | 196 → 196 |

**Full payment** (seeds 38880061–38880090, `f319dec67`). Hard saved for the entire remainder and released savings for defence. Across the whole table, mission stops rose from 6 to 28. The [corrected count](https://github.com/samcorcos/legatum/pull/3900#issuecomment-8175409544) found 226 affordable payments paused for defence, 207 with an exposed city, and 618 turns holding savings without paying. Treaty transfers could mask a skipped gift, so the recount used planner decisions. All 78 losses came under exposure, none during a savings hold. The pilot did not record recipient eligibility or net income. Split wins went from 4 to 3, with one changed outcome.

**10 Gold minimum** (seeds 38880401–38880430). Hard still sent what it could spare, allowing smaller final payments. Only the minimum changed. Partial payments under 10 fell from 326 to zero across the whole table. City losses during Gifts rose on six seeds, fell on three and tied on 21 (two-sided paired sign test, p = 0.508). Split losses tied on all 30 seeds. The same six split games were wins in both arms.

A Gift was open at decision time. Losses include involuntary razes, and Gold was measured after bounty. Each seat’s mission slot counts once. Timing covers completed slots only, from first start through prize inclusive, including restarts. The policy can change which slots start and how long they stay open. The counts cannot tell us that saving caused a loss, and so few split win changes cannot establish relative strength.
