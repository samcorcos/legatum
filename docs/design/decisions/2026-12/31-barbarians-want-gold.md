# Barbarians act for Gold

2026-12-31, Sam ([#4445](https://github.com/samcorcos/legatum/issues/4445)).

**Decided by Sam.** Barbarians want Gold, because Gold buys more units, which bring in more Gold. They get it by pillaging improvements, razing cities and killing units: "it's like ambushing units and taking their stuff." They are not mindless. They don't attack when it means certain death, and they go back to a camp to heal.

Sam added the same day, after hearing the first version:

- A hurt barbarian never runs into the wilderness. It goes back to camp to heal, and units swap places so others can heal once one has.
- They build up a group they think can win before attacking a city or a unit.
- The fight he wants: you hurt them, they see they won't win and run for their camp, and you have to catch them and take the camp. If you don't, they regroup and attack again.
- With no camp left on the map, a barbarian attacks to its death: "my home is destroyed now i want to hurt you". Standing still doing nothing isn't logical.
- Easy and Very Easy must weaken barbarians too. Built separately, after the difficulty change it depends on ([#4481](https://github.com/samcorcos/legatum/issues/4481)).

**How it is built (agent's choices).**

- A kill pays half the unit's Production cost, so the reward grows with the eras. The owner loses only the unit. A barbarian must live to carry the Gold home.
- A raider compares everything it could do this turn in Gold: the prize, less the risk to its own life. Dying costs the raider's full price. Wounds cost far less, because healing is free. This replaces a fixed order of rules. It uses only what barbarians can see.
- A badly hurt raider or scout goes home and rests until it has 80 health.
- Raiders in reach of one target count on each other's blows, so several take on what one would leave alone. They attack a city only when those in reach would break it within three turns.
- A raid's 12 turns stand still while raiders heal, for at most 24 turns, so a beaten raid comes back but can't go on forever.

**Rejected for now.** A learned model: a few rules with readable numbers do the job, and every choice can be explained. Automatic parameter search: the cost of wounds was picked from a few paired runs (`docs/learnings/2026-12/31-barbarians-weigh-gold.md`).

**Later.** Sam expects to do more with barbarians, perhaps something like Civ's city-states. That is not designed yet.
