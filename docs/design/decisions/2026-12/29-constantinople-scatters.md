# When Constantinople falls, the towns nobody holds turn barbarian

User, 29 December 2026: "It's too much of a game flipper to capture Constantinople. One player can take it, and then suddenly they can double the number of cities. […] If I took three of their cities and then sacked Constantinople, then maybe those three cities become mine, but if there's four others, those just turn into barbarian encampments with maybe some number of additional units. It should be inconvenient to take down Constantinople. […] It just makes it such an obvious target. […] Let me know what you think the options are."

He confirmed option A of issue 4123, his own suggestion, the same day: "let's go ahead and do this in every game and make sure you update the description in the player card as well and any other documentation that's required."

**Decided, in every game:** the conqueror keeps Constantinople and the Byzantine cities already in its hands. Every other Byzantine city becomes a barbarian camp and sends a raid at the conqueror. It replaces "taking the capital takes every Byzantine city" (2026-11-07, rules 66).

- Byzantium still falls the same turn, even with a living teammate, and founding a city that turn does not save it. Losing the capital stays the price of Buy a city.
- Each camp sends one ordinary raid (3 units, the town's garrison first) at the conqueror's nearest city. The issue proposed one raider per 2 population; the design review asked for the ordinary raid. It is a rule players already know, and it needs no number of its own. **Superseded 2026-12-30:** the camps now start with plunder by the town's population ([decision](30-constantinople-is-no-free-lunch.md)).
- Every army keeps the towns it holds when the capital falls, and a town entered the same turn counts as held. The fall resolves after all movement, so the order of unit ids decides nothing.
- Another people's first capital can't be destroyed (#2044): it goes back to that people, or to the conqueror if that people is gone.
- Nobody is left to sign a Peace, so each army owns what it occupies at once, at the ordinary conquest points. This is an exception to "an empire lives while it owns a city". A lost town is nobody's conquest.
- One rule decides who falls: who holds the capital once every army has moved.
  - If Byzantium, its teammate or its ally holds it, the city is its capital again and it does not fall ([allies](30-an-ally-rescues-constantinople.md)).
  - If an enemy holds it, that enemy is the conqueror. If the enemy is a Byzantium that also falls that turn, its own conqueror takes its place. If that is a teammate or ally of the first Byzantium, the capital goes home instead: nobody destroys or raids a partner.
  - If the Celts sacked the capital, an enemy's sack ends Byzantium. Celts who are its teammate or ally free it instead of sacking it.
  - If Byzantiums hold each other's capitals in a closed loop, every capital goes home and none falls, because no conqueror is left standing to give the cities to.
- Barbarians never attack the Celts, so a Celtic conqueror gets camps but no raids. Units of other empires standing in a lost town leave as they would leave a city that is sold, so one friendly unit can't cancel a camp and its raid. With barbarians off, the towns are destroyed and no camps rise.
- A rival sees how many Byzantine cities it knows would be lost, and how many more it has not seen. The exact number would tell whether an unseen city is Byzantium's or only occupied by it.

**Rejected:**

- *An ordinary capital.* It removes the drawback that pays for Buy a city.
- *The towns pass to the conqueror in revolt.* The same doubling, some turns later.
- *Independent cities.* They need city-states, a system the game does not have.

**What would change it:** Constantinople almost never falls, taking it first still beats taking the towns, or Byzantium wins more than 1.5 times its fair share.

**Measured on 30 December 2026** (`92f45960c0` against master `8b55f2979d`): in 2,000 paired six-player Hard games, Byzantium won 9.6% of its games with this change and 9.9% without it (p = 0.84). Constantinople fell in 12.3% of them, down from 26.5%. Ranged fire stopping at 1 population (#4530) came later and can change who takes a city and how often Byzantium falls, so these figures don't describe the game after it.
