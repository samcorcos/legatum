**The AI knows only the VP of an empire it has not met (#4157, PR #4184, 2026-12-30).**

All levels, and the advisor. `crates/core/src/view/unmet.rs::hide_unmet` removes the people, name, numbers, relations and landmarks of an unmet empire from every view a brain reads. Hidden numbers become the average of the empires the seat knows. Hard still guards its capital early: an unmet empire counts by the chance that it is rush-capable (`rush_prior_percent = 50`), and the search draws its people at random by seed.

Known cost: in one of the four recorded human games, a scripted attacker takes a city by the deadline slightly more often (0 to 3.6% of 192 runs). Hard used to know that an unmet empire had just declared a surprise war, and kept its Settler home. The recorded games disagree between draws; every result is on the pull request. Win rates have not been measured on the final code.

[Measurements and what was hidden](../../../learnings/2026-12/30-ai-knew-unmet-empires.md).
