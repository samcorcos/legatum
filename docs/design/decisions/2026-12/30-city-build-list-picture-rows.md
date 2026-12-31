# The city's build list is compact picture rows (2026-12-30)

Issue [#4133](https://github.com/samcorcos/legatum/issues/4133), layout A of the three proposed. The design review
of 2026-12-30 recommended it with changes. The coordinating thread went ahead under the maintainer's standing rule
to act on recommendations that can be undone; the maintainer has not judged this design.

**Decision.** Each build is one row:

- Left: its painting, 52 px wide. The place in the queue and a resource medal sit on the painting.
- Middle: name and cost, the unit's class with the materials it costs ("10 Machines · 10 Munitions"), one line on what is
  special, then paid upkeep in red.
- Right: "Build →" with the turns under it. Buy, with its red price in Gold and materials, is smaller and quieter below. The whole row builds.

An i button on the painting opens the details by click, tap or keyboard: what the class beats, the full rule, later
upgrades, breakdowns, and "No upkeep". It replaces the "More" line and the browser tooltips on improvements and wonders.

Costs, population cost, kept progress, free unit slots, special abilities and the reason a build is blocked stay on the row.
A build short of a material says what it needs, what you have and when you will have enough, under its row ([stockpiles](30-stockpiles.md)).
A newer unit held back by a material stays under the unit the city can build now, with its class, the material and its queue button.

An idle city with an empty queue no longer shows an empty "Now producing" bar or an empty queue. Production it has
stored stands beside the heading. A province still says what its governor builds, or that the governor picks at turn end.

**Why.** At 1000x600 the old cards showed about two builds at once. Most of each card was small text, and the
pictures were too small to recognise.

**Unchanged.** Which builds are listed, their order, prices and availability; Shift+click, "+ Queue", "Queue all" and
the queue itself.

**Not chosen.** A picture grid (B) and grouped tabs (C): both hide the cost or the reason to choose behind another step.

**Measured** on the same three saves: the height of an idle city's whole panel, and how many builds are whole on opening.

| Save | 1000x600 | 1440x900 |
| --- | --- | --- |
| Turn 20 | 1886 to 1634 px, 3 to 4 builds | 1987 to 1596 px, 4 to 6 |
| Turn 117 | 2230 to 2015 px, 3 and 3 | 2248 to 1978 px, 3 to 4 |
| Turn 203 | 2340 to 2132 px, 3 and 3 | 2354 to 2011 px, 3 to 5 |

The lists are 9 to 20% shorter, less than the 22 to 28% of the proposal's mock, because the row keeps "Build →", the
class and the paid upkeep that the review asked for.
