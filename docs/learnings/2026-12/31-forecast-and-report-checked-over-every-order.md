# 2026-12-31: The assault forecast and the battle report hold over every order of a small fight

Two more tests in the style of `31-play-every-order-of-a-small-fight.md`. Neither found a bug.

- **Forecast against the turn** (`forecast/parity_tests.rs::every_small_assault_ends_as_forecast`): every mix of attacks by three units on one city, over health, Walls, garrison and wounds. Capture and the garrison's health matched in all 3,024 forecasts. So did city health and Walls wherever the city held (they are not compared after a capture), and a melee attacker's loss wherever the city had no Walls. Not in the scenes: supporters, whose forecast is wrong in one case no caller reaches (#4792), aircraft, hidden XP, and the defender's own orders.
- **Hidden information** (`event_visibility.rs::no_order_near_the_edge_of_sight_leaks_into_the_report`): every order of four units at the edge of sight. The report never names an unseen tile or a moving unit the team didn't see, and enemy orders carried out wholly out of sight don't change it.
- **Compare before healing.** A whole turn heals a unit resting at home by 20 (10 in the field), which first looked like 568 wrong forecasts. `test_support::resolve_fights` stops after movement.
- **Plant a fault before trusting a test that finds nothing.** The first hidden-information test passed, and also passed with a leak planted in the filter: no enemy in it ever left sight. Six planted leaks (a move's ends, a blocked move's target, a battle, a death, a unit never seen) showed which scenes were missing. It now fails on all six.
