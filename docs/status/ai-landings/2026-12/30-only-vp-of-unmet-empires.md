**The AI knows only the VP of an empire it has not met (#4157, PR #4184, 2026-12-30).**

All levels, and the advisor. `crates/core/src/view/unmet.rs::hide_unmet` removes the people, name, numbers, relations and landmarks of an unmet empire from every view a brain reads. Hidden numbers become the average of the empires the seat knows. Hard still guards its capital early: an unmet empire counts by the chance that it is rush-capable (`rush_prior_percent = 50`), and the search draws its people at random by seed.

**Measured loss.** The human gate failed on this change. Over 1,024 recorded-game runs a row (4 games, ±2.5 standard errors):

- A scripted early attacker takes a city by the deadline in 61.7% of runs, up from 60.6% (+1.2 points, +0.3 to +2.0).
- Hard has 3.92 cities on turn 100 in the human's seat, down from 4.11 (-0.18, -0.34 to -0.03).
- Hard takes a city back from an early attacker in 24.3% of runs, down from 27.3% (-2.9 points, -6.4 to +0.6).

In the game with the clearest loss, Hard used to know that an unmet empire had just declared a surprise war, and kept its Settler home. Win rates have not been measured on the final code.

**Approved by the maintainer, 2026-12-30.** Asked "Is a slightly weaker Hard OK for now, so #4184 can go in? Hard would stop using information about empires it hasn't met.", he answered: "sure that seems fine to me." This is a one-time exception for this change and the loss above. Every other change to Hard still needs `Gate: PASS`. [Record](https://github.com/samcorcos/legatum/pull/4184#issuecomment-8234481492).

[Measurements and what was hidden](../../../learnings/2026-12/30-ai-knew-unmet-empires.md).
