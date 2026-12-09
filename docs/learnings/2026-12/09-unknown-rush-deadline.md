# An unseen rusher is not a late one: Walls-first cost Hard India its only city (2026-12-09, #1262)

Traced on the human gate's `rome-2` storm (Hard India, only city Lahore, 64 runs, rules 124):

- On turn 13 India's anticipatory defence chose Walls (12 turns at 13 Production) over a unit. It had seen only a Roman Scout: no Roman unit or city was known within 12 hexes, so `walls_beat_arrival` had no deadline (`unwrap_or(99)`), and `walls_garrison` puts Walls before the anticipatory shooter anyway. Three Roman Spearmen arrived on turn 19; the Walls were still 3 Production short when the city fell (capture on turn 25-26 in every run).
- Two plausible fixes did nothing (still 64/64): keeping nearly-done Walls in the army-door threat pass, and letting the garrison take a sure kill on a 15 HP besieger. In simultaneous turns the wounded Spearman steps away the same turn, and Production swaps were not the binding constraint.
- What moves it is a body in the city by the arrival: a debug hack that forced Spearmen until four military units 64 -> 2 (not a rule: it ignores economy and context, so not shipped), melee defender first under a 6-turn deadline for unknown threats (gene `unknown_rush_eta`) 64 -> 21. An Archer first only reached 61/64: against three Spearmen the ranged unit does not hold the city.
- Debug tip: the planner's pass trace (`PassTrace`, enabled with `production_trace`) names the pass behind every production and unit order. A pass that orders after `pass("dedupe_first_steps")` without its own mark (e.g. `supported_defence_orders`) is credited to `dedupe_first_steps`.

- The shipped gene is a partial fix (21/64 still lost). It stays on only if the paired human gate and an all-factions census show no regression, including to greedy-expansion openings.

## Follow-up: refined triggers (rules 126, train split only, 64 salts per row)

Each arm against `unknown_rush_eta=0` on one build (rome-1 hybrid conquest / rome-2 storm conquest / pooled race cities; baseline 0% / 100% / 5.6):

| arm | rome-1 hybrid conquest | rome-2 storm conquest | race cities | gate |
|---|---:|---:|---:|---|
| eta 6 (this PR) | 89% | 25% | 4.2 | FAIL |
| eta 9 | 89% | 61% | 4.3 | FAIL |
| eta 6, only once a rival unit (Scout included) is visible within 12 hexes | 0% | 97% | 4.8 | FAIL (race) |
| eta 6, melee first only while fewer than 1 own melee unit is on or next to the city | 0% | 100% | 5.5 | FAIL (rome-1 hybrid counter) |
| same, fewer than 2 | 0% | 100% | 5.9 | PASS, no gain |
| same, fewer than 3 | 89% | 97% | 4.4 | FAIL |

- The two openings want opposite things. Hard India on rome-2 holds only with a stream of four or more melee bodies before Walls; the Celts on rome-1 fall to the recorded orders as soon as a third melee unit delays their Walls. A longer deadline does not separate them: the Celts' Walls also take more than 9 turns.
- Visible evidence does not separate them either: on rome-2 no Roman unit is in sight when India picks its turn-13 build, so a "seen a rival's Scout" trigger leaves India at 97%.
- Every arm that keeps a melee stream also costs the race seat (Hard in the human's Rome seat) about 1.4 cities by turn 100, because the gene fires in every Hard seat.
- Untried next ideas: key the stream to what differs between the two victims' positions (rival capital distance from the recorded start, or India's lower Production making Walls finish after the rush in any case), or let the city buy its second and third defender with Gold under siege instead of building them in advance.

## Follow-up 2: an absolute rush-by turn separates the two victims (rules 126)

Gene `unknown_rush_by` (replaces `unknown_rush_eta`): with no rival army or city known, Walls must finish by turn N, so a city whose Walls finish late gets a melee body first while a faster-walling city keeps Walls first. Paired human gate against the old no-deadline behaviour, one build, 64 runs per row:

| N | rome-2 storm conquest | rome-1 hybrid conquest | rome-2 race cities | gate |
|---|---:|---:|---:|---|
| 16 | 100% -> 27% | 0% -> 0% | 5.1 -> 4.6 | PASS (train and held-out rome-3) |
| 19 | 100% -> 61% | 0% -> 0% | 5.1 -> 4.6 | PASS |
| 16, only before turn 16 (committed) | 100% -> 27% | 0% -> 0% | 5.1 -> 3.7 | PASS (all three games) |
| 22 | 100% -> 97% | 0% -> 0% | 5.1 -> 3.2 | FAIL (race) |

- A relative deadline counts from the moment of choice, so it fires on the Celts' slow Walls as well; an absolute turn fires only when Walls would finish after an early rush can arrive, which is India's case on rome-2 (12-turn Walls started on turn 13).
- The rows above N=16 (committed) apply the deadline all game (0 after turn N). Applied all game it starves research: `crates/ai/tests/era_research.rs` reached only era 2 by turn 140. Limiting it to turns before N did not fix that single seeded game either, so an all-factions census decides whether it is a real economy cost or noise.

## Follow-up 3: the deadline must skip cities that cannot build Walls

A paired 8-player census (16 x 80 seeded draws, candidate `6e5d62b4` vs its merge base, [run 48357967416](https://github.com/samcorcos/legatum/actions/runs/48357967416)) found Mongols falling from 10.5% to 0.6% win share (113 losses flipped, 2 gains; Aztecs +11 pp, the other factions within noise). Cause: `walls_beat_arrival` returns false when Walls are not on the city's build list, so the gene's "Walls miss the deadline" branch fired for every Mongol city before turn 16 and built melee units instead of Settlers. The anticipatory-defence branch now requires Walls to be buildable before it treats them as missed.

- A gene keyed on "X fails" must check that X is possible at all; a faction without the building reads as failing forever.
- With the fix `crates/ai/tests/era_research.rs` passes again. Before it, a 40-seed sweep of that test's setup showed the first empire reaching era 3 about 10 turns later (123 vs 113 on average, later in 34 of 40 seeds), so the era test was catching the same bug, not noise.
