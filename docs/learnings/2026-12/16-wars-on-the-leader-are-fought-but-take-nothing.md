# A late leader is almost always at War and in battle, and almost never loses a city

**Date:** 2026-12-16. **Issue/PR:** #2071, #2096. **Data:** Actions `ai-bench.yml` run 49914395319, 640 six-player Hard games per arm (seeds 240001 to 240640), the sim's `telemetry.diplomacy` counters.

Per game, averaged over 640 games (base, then with `runaway_economy` 115 and `enemy_of_enemy` 20):

| | Base | With the genes |
| --- | --- | --- |
| Turns with a clear late leader (`leader_eligible_turns`) | 38.9 | 40.3 |
| Of those, turns it is at War with someone (`leader_at_war_turns`) | 35.5 | 37.0 |
| Of those, turns the leader is in a battle (`leader_fought_turns`) | 33.6 | 34.9 |
| Turns the leader loses a city (`leader_city_loss_turns`) | 1.6 | 1.7 |

- **What the counters are** (`crates/sim/src/telemetry.rs::observe_resolved_turn`): a clear late leader is the strict VP leader at 80% of its target, or at 60% with a 15-point lead. "At War" is with any living team. "In a battle" is any battle that turn with the leader's team on either side, so it includes the leader's own attacks and does not show how much force its enemies sent.
- **Willingness to declare is not the gap.** A clear late leader is at War on about 91% of those turns and in a battle on about 86%.
- **Effect is the gap.** It loses a city on about 4% of them. This matches the 35 playtest reviews (`16-when-recorded-games-were-decided.md`: coalitions formed late "and took nothing") and the war scale in every benchmark of this work: a Hard empire facing three or more enemy teams keeps 90% of its cities over 30 turns, and the human in uploaded games gains cities (1.26x).
- **What it means for the diplomacy system.** More declarations, earlier declarations and more Peace between the leader's enemies (the genes of #2075 and #2096) change who is at War with the leader and when. They cannot make a second or third front cost cities. That needs Hard to take cities from a strong empire: massing on one city, sieges, arriving together. It is military AI work (`plans/ai-war.md`), measured by the same war-scale rows.
- **Limits:** Hard-only games, where the leader is an AI, and only late leaders (60% of the VP target or more). The counters cannot tell a coalition's attack from the leader's own; a count of attacks on the leader's cities by empire would.
