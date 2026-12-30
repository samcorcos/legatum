# 2026-12-29: An upgrade can raise the price of the next one in the same turn (#4204)

Upgrades are priced in list order. Each upgraded unit hands back the resource its old form held, so a later unit can go a
step further than its quote, and pays for that step. A Celtic AI with 185 Gold ordered upgrades quoted at 80 and 82, and the second came to
140 (`full_game.rs`, seed 26, turn 145). The bug was older; the attack-reveal rule changed how that game played out and exposed it.

`supply.rs::within_budget` counted only the supply upgrades use up. It now also adds the possible higher price
(`longer_upgrade_cost`) and holds the later upgrade for a turn if the Gold does not cover it.

Since stockpiles (#4203) an upgrade only spends materials and never hands any back, so an earlier upgrade can no longer raise a
later one's price. `longer_upgrade_cost` and its test were removed with the old supply rules.

**Lesson:** a price quoted on its own is not a price in a list. Budget a list of orders in the order the engine applies it.
