# Ranged fire stops at 1 population

- **Date:** 2026-12-30
- **Decided by:** the maintainer, in chat (#4380)
- **Replaces:** the bombardment decisions of 2026-12-11 (rules 141: the last hit destroys the city) and 2026-12-12 (rules 147: carried-over air damage could destroy it too) on this point only, and the open request #3864. The rest of both stands.

## Decision

The maintainer: "we should not allow complete destruction of a city from ranged units. you can get it down to 1 population, then you need ground troops to take it over and raze the city. so 1 pop is the floor without ground troops. it prevents bombers cheesing enemy cities and destroying them and requires a little more planning."

Ranged units and aircraft can take a city at 0 health down to 1 population and no further. To destroy it, a melee unit must capture it and raze it (an Archer is a ground unit too, but can't capture, so the game's text says melee). The existing raze rules stay, so original capitals can't be destroyed at all. Empty barbarian camps can still be destroyed from range.

## Details settled while building it (Claude)

- **One floor everywhere.** Several shots in a turn, shots and strikes together, air damage carried past a garrison, capitals, occupied cities in Limited wars and every ranged weapon all stop at 1. The floor sits in the one place population loss is applied (`rules/bombard.rs`).
- **An air strike that could do nothing is refused.** At an empty city with 0 health and 1 population the order is rejected with the reason. A strike lands before anyone moves, so nothing could change in time to make it useful. If the city drops to 1 during the same turn, later hits are capped and no order fails.
- **A ground shot there stays legal.** It waits for movement and hits a defender who moves in (the maintainer's rule of 2026-11-21), so it can still matter. The forecast says the shot does nothing unless an enemy unit moves in, and it counts the shots and strikes already ordered on that city. The turn report says so when nobody came. Such a shot doesn't stop the city healing.
- **A shot that does nothing is not a fight.** A team must have fought a rival to win (#4191). A shot that finds only the last population does no damage, so it doesn't open a win for either side. A shot that takes health or population still does.
- **The AI brings a unit that can capture.** It gives no value to shots or strikes at the last population. If only ranged units stand at a fallen city, its production favours a unit that can take it.
- **Old records.** The code for a city destroyed by bombardment is gone. The postgame history keeps that wording for games recorded before this rule.
