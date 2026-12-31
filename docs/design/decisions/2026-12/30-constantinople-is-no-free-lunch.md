# Taking Constantinople angers the neighbours, and its lost towns become rich camps

User, 30 December 2026, on the fall of Constantinople (issue 4123):

> "yeah keep same turn fall. basically their rule break is that for their capital, the limited wars thing doesn't hold. the cities you were occupying that now change hands to you shoudl still cause the same amount of anger from other civs and coalition building against you. so people shoudl be careful about taking constatinople. it's not a free lunch like it was before."

> "yes, constantinople itself should count too. [...] when the cities become barbarian encampments and the empire is scattered, we need to make sure that those barbarian encampments have plenty of money -- maybe in proportion to the populatino of the city it replaces? i think we ahve a thing where camps have money because they get money from pillaging and razing cities, so we should leverage that mechanic and they should use that moeny to get more units and stuff. i think you get the idea. there shoudl be some intelligence that leverages our existing mechanics"

**Decided:**

- **The rule break.** Under Limited wars an occupied city stays its owner's until a Peace. Byzantium's capital is the exception: whoever holds it at the end of the turn's moves ends the empire that turn.
- **The anger.** Every Byzantine city an army keeps costs its team the conquest points a Peace would: 2 for an original capital (Constantinople is one), 1 for any other. Another empire that keeps a Byzantine city pays for its own. A town that turns barbarian costs nobody anything, and nothing is counted twice. The points were already charged. What was missing is that nobody was told: the attack forecast now shows the new total and who may unite, in the Peace table's words, and the AI weighs it.
- **The camps' plunder.** A town's camp starts with plunder for one raider of the day per population (population x the current melee raider's Production cost). It is the ordinary plunder of any camp: it hires raiders up to 6 at a time and replaces the dead.
- **One long raid on its conqueror.** An ordinary raid lasts 12 turns, or up to 36 if its raiders go back to camp to heal, and then the camp rests for 30. A scattered town's camp raids the conqueror for up to 36 turns from the fall, whatever Gold it has left or loots and however often its raiders heal. It follows the empire, not one city: if the city under attack is lost, sold or looted, the raid moves to the conqueror's next one. It ends early when the raiders are dead and the camp can't hire another, or the conqueror has no city left to raid. After that it is an ordinary camp for good. Clearing it pays the usual 50 Gold and its plunder is lost.

**Why one raider per population.** The rate for burning a city is a flat 30 Gold a head. Raiders cost 80 in the Classical era and 340 in the World Wars, so a flat rate buys almost nothing later. One raider per 3 population was tried first. In forced falls played on by Hard AIs, those camps spent all of it on the first turn and made little difference to the old raid. At one per population, with the 36-turn raid, the conqueror lost 8, 11 and 13 units on average in falls forced at turns 90, 140 and 200, against 3, 5 and 8 to an ordinary raid without plunder, and had 3 to 4 times the tiles pillaged. That is 60 falls with 4 lost towns, played on for 45 turns with barbarians that regroup and heal at camp (#4499). The conqueror survived every one. What an ordinary burned city pays has not changed.

**Rejected:** a second purse or a new kind of unit; letting the camp hoard its plunder through the 30-turn rest; raiding again for as long as it can pay, because a full army that nobody fights spends nothing and pillage refills the purse, so the raids never had to end.

**What would change it:** conquerors stop taking Constantinople at all, or a human finds the camps a chore rather than a threat.
