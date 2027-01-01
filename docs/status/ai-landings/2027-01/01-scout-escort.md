# Normal Settler escorts, 1 January 2027

Rejected [#5106](https://github.com/samcorcos/legatum/issues/5106) before the gameplay screen. No AI change shipped. The [observation run](https://github.com/samcorcos/legatum/actions/runs/53134826372) compared two versions of the logging on seeds 2701190001–2701190256. All 256 pairs matched apart from timing and observations, with six distinct random Normal factions per game and zero panics.

| Through turn 50, counting each seat once per row | Seats out of 1,536 |
|---|---:|
| A Settler moved alone after peaceful Scouts triggered an escort recall | 369 |
| After such a move, a Settler was captured | 59 |
| Capture or at least five consecutive turns waiting under further Scout-only recalls | 102 |
| Capture or at least three consecutive turns waiting under further Scout-only recalls | 144 |

Even the broadest [count of adverse outcomes](https://github.com/samcorcos/legatum/issues/5106#issuecomment-8281440586) fell short of the 154 seats used to judge whether a narrower change was worth testing. That cutoff assumed a ten percentage point win gain in affected seats and a detectable average gain of about one point in 8,000 pairs. The [survival check](../../../learnings/2027-01/01-scout-escort.md) failed. We have no win rate or VP share estimate for the proposed change.
