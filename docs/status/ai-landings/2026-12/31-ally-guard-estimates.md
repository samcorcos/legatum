**An ally's guard counts in city estimates (`purchase_defense.rs`, `analysis.rs`, `rome_opening.rs`, `rome_finish.rs`, `rome_second_war.rs`, `conquest.rs`, `opponents.rs`, #4387, 2026-12-31, every AI level, no new parameters).**

An ally's soldier may guard a city it freed (#4138). These estimates only looked for the owner's soldiers, so a guarded city looked empty.

- **City risk:** the forecast behind buying and placing defenders counts the guard. It leaves before the fight if one legal attack comes from an empire it may not fight, as in the rules. A defender bought or sent in takes its place.
- **Rome:** the opening, the finishing assault and the second war count an ally's guard as the garrison.
- **How soft a rival's city is:** the same guard counts for conquest targets and rival assessments.
- **Not changed:** an own unit may still relieve an ally's guard (`cover_fallen.rs`, `door.rs`). The learned operation ranker still counts defenders by the city's owner.

Evidence: `human_bench.py`, all three parts, on `3f27cb9ae9` against `46bbb3f590`: Gate: PASS, with 1 of 1,008 paired runs playing out differently. [Hosted run](https://github.com/samcorcos/legatum/actions/runs/52869847690), the same two commits, 1,000 paired six-player Hard games (seeds 4387001 to 4388000, no panics): the winner changed in 4 games and no people's win rate moved by more than 0.2 points. Every seat had the change, so this shows no balance shift and cannot show that a seat got stronger.

Real games rarely reach this: an instrumented build of the first version met a foreign guard in 3 cities over 48 six-player Hard games. This is a correctness fix, and no strength gain is claimed. See the [learning](../../../learnings/2026-12/31-ally-guard-estimates.md).
