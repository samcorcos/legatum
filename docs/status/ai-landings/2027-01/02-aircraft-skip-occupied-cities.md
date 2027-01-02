**Aircraft skip occupied cities when choosing a rebase destination (`air.rs::can_base_incoming`, `air/coverage.rs`, `air/front.rs`, #5243, 2027-01-02, at every level, no new parameters).**

`rules::air::validate_rebase` refuses incoming aircraft at an occupied city (captured and not yet kept at Peace) or a city finishing razing this turn (`population <= 1`). The AI air planner did not check for occupied cities before scoring bases or reserving hangar slots, so aircraft ordered to rebase there lost their turn. Now `coverage::rebase`, `coverage::front_rebase`, and `front::front` all filter destinations through `air::can_base_incoming` first.

Evidence: eight failed rebase orders across 2 of the 6 uploaded games past turn 150 (`web-1798735775630` and `web-1798762670340`, daily game analysis 2027-01-01). Unit and full-turn settlement tests cover refusal while occupied and eligibility after Peace. No benchmark was run, so no gain in strength is claimed.
