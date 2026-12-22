# Where simulation time goes, and cheap helpers that were not cheap

Date: 2026-12-22
Issue: #2553.

- **Share of CPU time**, six-player Hard games, one thread, mimalloc, with #2557's change applied (open when this was written): Hard's planning about 70%, player views 20%, the real turn's `resolve_turn` under 9%. So speeding up `resolve_turn` alone can speed games up by at most about 1.1x. That is not a limit on the rules engine as a whole: planning runs it too (the joint-tactics rollouts play its unit phases, through `play_tactical_turn` since #2627). The AI and the views have to get faster as well.
- **The rest is spread thin.** With #2557 applied, no function takes more than 3% by itself, so look for repeated work, not for one slow function.
- **Four helpers redid the same work on every call:** `data::unit_stats` rescaled a unit's strengths, `eras::research_path` cloned a tree set, `economy::production_cost` counted cities and Settlers for items whose price ignores them, and the Bomber value checked every unit's owner for War from every city.
- **Result:** 1.04x to 1.06x on `sim_bench` (`eight 2` 30.09 to 28.38, `duel 16` 7.15 to 6.85, `small 6` 8.04 to 7.71 ms/turn, one thread, best of two), same digests.
