# A campaign look-ahead waits unless a turn is priced high (2026-12-12)

Player campaigns search their battle with the training searcher (`training.rs`) on a state
determinized from the player's view. With Hard's score (a turn sooner worth 15 Production) it
took fewer cities than the plain planner in the combat lab (288-fight sample, ratio 2 or more:
86.1% to 77.1%). Its chosen orders were often "every member skips": the rollouts predicted a
capture within 1 to 4 turns either way, so waiting a turn bought healing for almost nothing.
The real defender held longer: it buys units with Gold the view does not show, and the
determinized state has none of it.

- Raising the city's value (capture percent 100 to 300) changed nothing: both plans already
  captured in the rollouts. Pricing the turn did: 300 or 600 Production a turn.
- Shipped at 600: 1,152 fights a policy, capture 72.7% to 73.5%, units lost 1.55 to 1.29; at
  ratio 2 or more 87.5% to 85.4% (the remaining cost, 12 fights).
- Rollouts also had to keep members playing the campaign (`TrainingConfig::campaign`); with
  Hard's free tactics continuing, captures were as low.
- Cost: about 1.4 s single-threaded native on a real 48x32 map, 1.5 s End turn in a no-opt
  browser build (the search stops early when the descent converges; cap 2 s).
