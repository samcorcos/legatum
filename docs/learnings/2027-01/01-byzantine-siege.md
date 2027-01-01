# Finishing the Walls sooner gained mission points but only one extra win

In the [first observation](https://github.com/samcorcos/legatum/issues/4998#issuecomment-8275220382), 128 of 468 Byzantine seats stopped Break the great siege with both routs done while building the Walls of Constantinople. The AI priced the remaining work at 20 turns plus an age penalty.

The [trial](../../status/ai-landings/2027-01/01-byzantine-siege.md) used the capital’s remaining build time instead when only the Walls were missing, construction was unblocked and the estimate was 1–20 turns. It kept the danger checks and the requirement that a replacement be worth more than twice as much. It left the decision to start building unchanged.

The [read-only count](https://github.com/samcorcos/legatum/actions/runs/53103946776) predicted a different stop decision in 113 seats. The screen changed 113 games. For each of those predicted seats, we checked the other missions begun on the turn after the first affected stop in the baseline. At least one of those missions eventually scored in both arms for 58 seats, only in the baseline for 10 and only in the trial for 10. Within 40 turns the count fell from 58 to 54. The trial delayed some other work. Restarts elsewhere increased by 72. Restarts count further starts of the same mission and cannot identify every stop.

By turn 200 the trial had 68 more Siege scores. By game end that lead was 27. Much of the difference was timing. The win result was too small to pursue.
