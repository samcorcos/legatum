# Barbarians act for Gold

2026-12-31, Sam ([#4445](https://github.com/samcorcos/legatum/issues/4445)).

**Decided by Sam.** Barbarians want Gold, because Gold buys more units, which bring in more Gold. They get it by pillaging improvements, razing cities and killing units: "it's like ambushing units and taking their stuff." They are not mindless. They don't attack when it means certain death, and they go back to a camp to heal.

**How it is built (agent's choices).**

- A kill pays half the unit's Production cost, so the reward grows with the eras. The owner loses only the unit. A barbarian must live to carry the Gold home.
- A raider compares everything it could do this turn in Gold: the prize, less the risk to its own life. Dying costs the raider's full price. Wounds cost far less, because healing is free. This replaces a fixed order of rules. It uses only what barbarians can see.
- A badly hurt raider or scout goes home and rests until it has 80 health.
- Raiders in reach of one target count on each other's blows, so several take on what one would leave alone.

**Rejected for now.** A learned model: a few rules with readable numbers do the job, and every choice can be explained. Automatic parameter search: the cost of wounds was picked from a few paired runs (`docs/learnings/2026-12/31-barbarians-weigh-gold.md`).

**Later.** Sam expects to do more with barbarians, perhaps something like Civ's city-states. That is not designed yet.
