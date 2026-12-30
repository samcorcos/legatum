# 2026-12-29: A freed city goes home

Sam, on [#4135](https://github.com/samcorcos/legatum/issues/4135):

> If I am Athens and my ally is Switzerland and the city is occupied by the Mongols, I should be able to attack that city, kill the Mongol army, and then […] it should just automatically return to them. […] It should not be occupied by me. This is one of the flaws in Civilization that's very frustrating. […] I free the city, but now it becomes my city, and now my ally hates me.

When a unit takes a city from the empire that captured it, and the captor is an ally or teammate of the owner, the city returns to its owner at once. The owner must be alive and still at War with the occupier. The city keeps its people and buildings. Nobody gets a capture reward, and there is no choice to keep it. The forecast says so before the attack. The report names who freed it.

This is a rule in every game. It does not depend on [#4111](https://github.com/samcorcos/legatum/issues/4111), which returns a city when its garrison is merely killed and applies only in Limited wars. In other games, killing the garrison returns nothing until a friend's unit walks in.

In Limited wars a friend's capture already returned the city at the end of the turn for any captor not at War with the owner. It now happens at once, by the same code.

## The guard

Sam, 2026-12-29:

> the unit should be able to enter the city and stay in the city to stand guard, but as soon as it leaves it can't go back in (the same way when you have open borders you can't end a turn inside a friendly city).

Only the unit that freed the city may stay. After it leaves, the ordinary rule for allied cities applies. No other unit of that empire can replace it.

Peace is made between two empires at a time. A guard whose empire made its own Peace with the invader could not be attacked, so the city could never be taken. The guard therefore steps outside at the end of a turn unless its empire is at War with every enemy of the city's owner. The owner can also relieve the guard by ordering a unit in from the next tile. The two change places.

## Left as it was

An empire that retakes its own city follows the ordinary capture rules, including the population loss for a city it did not found.
