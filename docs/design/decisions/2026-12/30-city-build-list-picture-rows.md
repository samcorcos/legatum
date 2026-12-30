# The city's build list is compact picture rows (2026-12-30)

Issue [#4133](https://github.com/samcorcos/legatum/issues/4133), layout A of the three proposed. The design review
of 2026-12-30 recommended it with changes. The coordinating thread went ahead under the maintainer's standing rule
to act on recommendations that can be undone; the maintainer has not judged this design.

**Decision.** Each build is one row:

- Left: its painting, 52 px wide. The place in the queue and a resource medal sit on the painting.
- Middle: name and cost, the unit's class, one line on what is special, then paid upkeep in red.
- Right: "Build →" with the turns under it. Buy, with its red price, is smaller and quieter below. The whole row builds.

A ⓘ on the painting opens the details by click, tap or keyboard: what the class beats, the full rule, later
upgrades, breakdowns, and "No upkeep". It replaces the "More" line and the browser tooltips on improvements and wonders.

Costs, population cost, kept progress, free unit slots, special abilities and the reason a build is blocked stay on the row.
A newer unit held back by a resource stays under the unit the city can build now, with its class, the resource and its queue button.

An idle city with an empty queue no longer shows an empty "Now producing" bar or an empty queue. Production it has
stored stands beside the heading. A province still says what its governor builds, or that the governor picks at turn end.

**Why.** At 1000x600 the old cards showed about two builds at once. Most of each card was small text, and the
pictures were too small to recognise.

**Unchanged.** Which builds are listed, their order, prices and availability; Shift+click, "+ Queue", "Queue all" and
the queue itself.

**Not chosen.** A picture grid (B) and grouped tabs (C): both hide the cost or the reason to choose behind another step.
