**The AI knows only the VP of an empire it has not met (#4157, PR #4184, 2026-12-30).**

All levels, and the advisor. `crates/core/src/view/unmet.rs::hide_unmet` removes the people, name, numbers, relations and landmarks of an unmet empire from every view a brain reads. Hidden numbers become the average of the empires the seat knows. Hard still guards its capital early: an unmet empire counts by the chance that it is rush-capable (`rush_prior_percent = 50`), and the search draws its people at random by seed.

Hard's Settlers also fall back better. One that is heading for a city of ours no longer stops on a tile an enemy can reach next turn, unless the tile it would stop on can be taken this turn (`hard_defense.rs::guard_exposed_settlers_duel`).

[Measurements and what was hidden](../../../learnings/2026-12/30-ai-knew-unmet-empires.md).
