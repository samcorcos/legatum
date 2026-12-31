**Scouting rival cities and keeping Settlers safe (#4471, 2026-12-31).**

Hard's reconnaissance pass now checks whether a unit can see the rival city from a proposed tile. Hills could block the view even within sight range. The city then stayed out of date and the unit kept trying the same two tiles.

At every difficulty, a Settler counts as safe in a city that can withstand the turn's attacks. The retreat pass used to send it out, and the settlement pass sent it home when it found no safe site. Neither fix prevents a return when the situation changes. Neither adds a setting or saved field.

In [two matched games through turn 179](https://github.com/samcorcos/legatum/issues/4471#issuecomment-8240089171), immediate returns ordered twice by reconnaissance fell from 50 to zero. Nine returns involved reconnaissance and a different pass. [Escort orders](https://github.com/samcorcos/legatum/issues/4482) remain a separate question.

[Audit round 5](../../../sim-results/ai-war/audit-round5.md) previously tried the shelter rule. Eleven of twelve in-city retreats became waits. The experiment measured about 4% more AI decision time and showed no clear strength gain. The unused option was removed in #1174. This change addresses the observed movement problem. See the PR for the human benchmark and hosted comparison. We make no strength claim.
