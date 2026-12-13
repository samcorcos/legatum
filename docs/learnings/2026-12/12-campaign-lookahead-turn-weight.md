# A campaign look-ahead waits unless a turn is priced high (2026-12-12)

Player campaigns search their battle with the training searcher (`training.rs`) on a state
determinized from the player's view. With Hard's score (a turn sooner worth 15 Production) it
held units back to spare wounds and took fewer cities at ratio 2 or more than the plain planner
(144-fight lab sample: 86.1% to 83.3%). Its rollouts expect the city to fall sooner than it
does: the real defender buys units with Gold the view does not show, and the determinized
state has none of it. Pricing a turn at 600 Production fixed it.

- A healthy member sitting out still looked free to the search on the recorded Allahabad
  campaign and cost a turn there; the leash now also keeps a healthy member acting where the
  planner has it act (`leash_search_orders`). Lab cost of that rule: about 1 point of capture.
- Budget gotcha: `max_rollouts_per_battle` counts every rollout, including the baseline stage
  (each starting plan scored on `rollouts` samples, 64 by default). A 64-rollout budget ends the
  search inside its baseline, so it changes nothing; the record shows `candidates: 0`,
  `passes: 0`. The shipped budget is 512 with 8 rollouts a candidate (screen 2).
- Shipped: 1,152 fights a policy, capture 72.7% to 77.4%, units lost 1.55 to 1.25, faster
  captures; better at every force ratio.
- Rollouts also had to keep members playing the campaign (`TrainingConfig::campaign`).
- Cost: about 1 s single-threaded native on a real 48x32 map; End turn about 1.9 s in a no-opt
  browser build on the planning turn (a soft 2 s cap: the clock is read between batches of 8 rollouts, and the best orders found by then are played).
