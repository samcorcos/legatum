## Rejected experiment — Settlers keep track of borders and nearby armies (#4564)

In the experiment, at every difficulty, a visible foreign border can suggest a hidden city only on unexplored land. The last scouting step before founding uses the same rule. The city spacing check still applies. Hard also keeps the usual distance from recently seen hostile troops until their tile is seen clear, they appear elsewhere or the sighting expires after 12 turns.

On Hard seeds 7103–7106, two Settlers repeatedly chose a tile they had just left for lack of a site. None did so with both changes through turn 179. City totals across all four games went from 66 to 67 at turn 50 and from 99 to 107 at turn 100. These checks do not establish a strength gain.

In a replay with the border change enabled at turn 145, Egypt 114 founded on its original tile that turn. With the army change alone, Inca 98 survived through turn 179 without founding. It had been captured in the baseline.

The [training comparisons](https://github.com/samcorcos/legatum/issues/4564#issuecomment-8244453472) kept hybrid counters at 19.3% and moved storm from 32.3% to 33.3% with both changes. The [full benchmark](https://github.com/samcorcos/legatum/issues/4564#issuecomment-8244658449) passed the standard gate but failed the pre-stated no-drop rule. Hybrid fell from 59 to 57 of 256 and storm from 79 to 78. The gate cannot distinguish these differences from zero. The coordinator overrode the extra rule after seeing the results because requiring both noisy counts to hold to a single game can reject changes with no effect.

The design reviewer recommended the standard gate before the run. We chose the stricter rule instead. [Independent review](https://github.com/samcorcos/legatum/issues/4564#issuecomment-8244716557) rejected the later override because the uncertainty was known before we chose the rule. Neither change shipped.
