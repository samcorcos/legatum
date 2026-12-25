# A Skip for a unit no longer in hand does nothing (2026-12-23)

Two pages of the iPhone screenshot tour timed out after about 200 s with every unit still waiting. A game opens with the first waiting unit in hand (`next_unit` in `NativeGame.adopt`), and `next_decision` with a waiting unit in hand moves to another one. The tour called Next, waited for "a unit is selected", which was already true, and sent Skip for the old unit. The session ignores an order that names a unit not in hand (`unit_orders.rs::want`), so that a late tap never orders the wrong one: right for players, silent in a script.

A script that drives the app waits for the state it needs (the unit it will name is in hand and still waiting), not for one that may already be true. `turn_list.rs::skip_takes_the_unit_on_screen_off_the_list` holds both halves.
