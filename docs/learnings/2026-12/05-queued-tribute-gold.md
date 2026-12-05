# A queued Tribute was missing from the Gold later spending passes saw

2026-12-05 (issue 942, rules 100).

`plan_age_cards` queues `Action::PayAgeCard` and lowers the buy phase's own `gold_left`, but the shared
`air::planned_gold_spent` (aircraft upgrades and the opt-in win-plan Gold pass both start from it) summed
purchases, upgrades and gifts only. Those passes saw the Tribute's Gold as free and could spend it; purchases
resolve before Age cards, so the Tribute was then refused.

Measured on master `4cb48c52` with 400 six-seat Hard (experimental) games
(`--players 6 --difficulty hard --search k=0,jt,vf,wp --search-rotation --seed 71001`): 141 Tribute payments,
one refused (seed 71069 turn 200: a Factory bought for 880 Gold, then "The Tribute costs 760 Gold; you have
261"). With the helper counting the open card's Gold price, 397 games replay byte-identical; the other three
(seeds 71046, 71069, 71160) differ first on the turn the win-plan pass added a purchase beside a Tribute, and
all 142 Tributes are paid.

Any new Gold-costing order has to be added to `planned_gold_spent`, or later passes will spend its Gold twice.
