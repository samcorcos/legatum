**The AI fetches a captured Settler it can see nearby (#4470, 2026-12-31, on for every difficulty).**

A visible, unguarded Settler held by barbarians within 8 tiles of a city is now a target of the camp pass (`barbarians.rs::clear_barbarian_camps`), on a camp or not. A free unit steps in if it can this turn, otherwise it moves beside the captive by a safe route. The captive's tile must be safe too. Units already ordered this turn, committed to a campaign or operation, or holding a city with an enemy beside it are never sent.

Same 64 six-player Hard games (seeds 7201 to 7264), before and after: turns when a healthy unit in the field within 6 tiles could safely have fetched a captive but had not, 188 to 76. Captives left like that for 10 turns in a row, 6 to 1. Total captives freed barely moved (34 of 56 to 35 of 57), because most are under guard. In the original seed 7102 lobby the Munich captive was freed on turn 112 instead of 228 (measured with the camp half of the change).

[Head-to-head](https://github.com/samcorcos/legatum/actions/runs/52881172466), 1,600 paired games: seats with the change won 1,607 of 9,600, seats without it 1,592. Of the 35 games decided differently between the two sides, 21 went to the side with the change (p = 0.31). That is no measurable gain or loss in strength. `human_bench.py`: `Gate: PASS` in all three parts.
