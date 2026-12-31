# 2026-12-29: A freed city goes home, in Limited Wars (Beta) only

Sam, on [#4135](https://github.com/samcorcos/legatum/issues/4135):

> If I am Athens and my ally is Switzerland and the city is occupied by the Mongols, I should be able to attack that city, kill the Mongol army, and then […] it should just automatically return to them. […] It should not be occupied by me. This is one of the flaws in Civilization that's very frustrating. […] I free the city, but now it becomes my city, and now my ally hates me.

Sam then limited this to the Limited Wars beta. Nothing changes in other games. He expects the beta to become the normal game soon.

The beta already sent such a city home, but only at the end of the turn, unless the captor was the owner's teammate. Until then the captor occupied it, and the city took the damage of another capture. Now the city goes back the moment a unit takes it from the occupier. This applies to the owner's allies and teammates. An empire merely at Peace with the owner still captures the city, and the beta returns it at the end of the turn.

The owner must be alive and still at War with the occupier. The city keeps its people and buildings. Nobody gets a capture reward, and there is no choice to keep it. The forecast says so before the attack. The report names who freed it.

It shares its return path with [#4111](https://github.com/samcorcos/legatum/issues/4111), which returns a city whose garrison is killed and not replaced.

## The guard

Sam, 2026-12-29:

> the unit should be able to enter the city and stay in the city to stand guard, but as soon as it leaves it can't go back in (the same way when you have open borders you can't end a turn inside a friendly city).

Only the unit that freed the city may stay. After it leaves, the ordinary rule for allied cities applies. No other unit of that empire can replace it.

The guard stays until its player moves it. The first version of this rule moved guards out at the end of any turn in which the owner had an enemy the guard's empire did not fight. Review found that players would lose guards for no visible reason, so that was dropped. The guard now leaves without an order in only three cases, and the report tells both empires which:

- **The owner relieves it.** A soldier of the owner's team steps in from the next tile and the two change places. If the guard can't stand on that tile, the relief is refused with the reason.
- **An empire at Peace with the guard's attacks the city.** Peace is made between two empires at a time, so without this a neutral guard would make the city impossible to take. The guard steps aside when the attack happens, not before. If there is no free tile anywhere, it disbands.
- **The Alliance ends.** Only allies may stand in each other's cities, so the guard moves to the nearest free tile outside a city that it can enter. At equal distance it prefers land.

Teammates keep their usual free access. Ordering a unit into an ally's city explains the restriction and never asks about War.

## With Peace terms

Freed cities count before the turn's Peace terms are read. An ally that frees one city gives its friend a free city, so terms imposed on that friend, or signed that turn, lapse and nobody is annexed. If it is the War's last turn, Peace still comes: the freed city stays with its owner, and the enemy keeps only the others it still holds. Freeing a city is not a conquest and adds no conquest points.

Destroying the city is different. An ally's guns or aircraft can still kill the last population of an occupied city that stands empty at 0 health, and that counts as a conquest, as for any other empire. (Changed on 2026-12-30: ranged fire stops at 1 population, so guns and aircraft no longer destroy any city. See [the decision](30-ranged-fire-stops-at-one-population.md).)

## Left as it was

An empire that retakes its own city follows the ordinary capture rules, including the population loss for a city it did not found.
