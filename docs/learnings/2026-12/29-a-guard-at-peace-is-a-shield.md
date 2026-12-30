# A unit in someone else's city can shield it from an enemy it is at Peace with

29 December 2026, #4135. Peace is made between two empires at a time, so an ally can sign its own Peace with the invader and leave a unit in the city. The invader cannot attack that unit, and the city becomes impossible to take. Any rule that lets a foreign unit stand in a city needs an answer for this. The first answer moved the unit out at the end of every turn in which the city's owner had an enemy it didn't share. That took guards away from players when nobody was attacking. `occupation::make_way` now moves it only when such an enemy attacks (Limited Wars only).

Code that finds a city's garrison by `unit.owner == city.owner` misses a guard. The forecast counted the guard and the battle didn't, so a forecast capture failed. Use `occupation::garrisons`.

A test empire whose only city has been captured is eliminated at the end of that turn. Give it a second city before testing anything on the next turn.

When you narrow a rule, first restore master's version of every test you rewrote for the wider one. #4135 first freed cities for any empire at Peace with the captor, then only for allies. The tests rewritten for the first version hid that the narrower one let the Celts burn the occupied city of an empire at Peace, which master prevents.
