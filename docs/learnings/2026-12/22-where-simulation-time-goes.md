# Where simulation time goes, and cheap helpers that were not cheap

Date: 2026-12-22
Issue: #2553.

- **Share of CPU time**, six-player Hard games, one thread, mimalloc, after #2557: Hard's planning about 70%, player views 20%, `resolve_turn` for the real turn under 9%. So a faster rules engine alone, on any hardware, can speed games up by at most about 1.1x. The AI has to get faster too.
- **The rest is spread thin.** After the tactics fix (#2557) no function takes more than 3% by itself, so look for repeated work, not for one slow function.
- **Four helpers redid the same work on every call:** `data::unit_stats` rescaled a unit's strengths, `eras::research_path` cloned a tree set, `economy::production_cost` counted cities and Settlers for items whose price ignores them, and the Bomber value checked every unit's owner for War from every city.
- **Result:** 1.04x to 1.06x on `sim_bench` (`eight 2` 30.09 to 28.38, `duel 16` 7.15 to 6.85, `small 6` 8.04 to 7.71 ms/turn, one thread, best of two), same digests.
