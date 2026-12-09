# An unseen rusher is not a late one: Walls-first cost Hard India its only city (2026-12-09, #1262)

Traced on the human gate's `rome-2` storm (Hard India, only city Lahore, 64 runs, rules 124):

- On turn 13 India's anticipatory defence chose Walls (12 turns at 13 Production) over a unit. It had seen only a Roman Scout: no Roman unit or city was known within 12 hexes, so `walls_beat_arrival` had no deadline (`unwrap_or(99)`), and `walls_garrison` puts Walls before the anticipatory shooter anyway. Three Roman Spearmen arrived on turn 19; the Walls were still 3 Production short when the city fell (capture on turn 25-26 in every run).
- Two plausible fixes did nothing (still 64/64): keeping nearly-done Walls in the army-door threat pass, and letting the garrison take a sure kill on a 15 HP besieger. In simultaneous turns the wounded Spearman steps away the same turn, and Production swaps were not the binding constraint.
- What moves it is a body in the city by the arrival: Spearman first 64 -> 2 (forced), melee defender first under a 6-turn deadline for unknown threats (gene `unknown_rush_eta`) 64 -> 21. An Archer first only reached 61/64: against three Spearmen the ranged unit does not hold the city.
- Debug tip: the planner's pass trace (`PassTrace`, enabled with `production_trace`) names the pass behind every production and unit order. A pass that orders after `pass("dedupe_first_steps")` without its own mark (e.g. `supported_defence_orders`) is credited to `dedupe_first_steps`.
