# 2026-12-31: On the 3D map units at rest face their enemies (#4441)

**Problem (maintainer, watching a recording).** Units at war all stood facing the player, and turned round to strike the enemy beside them. "Units that are fighting each other are not facing each other... Enemies should be facing each other."

**Decision.** A unit at rest looks, in this order, at:

1. The nearest enemy within 3 tiles: a unit or city it is at War with, or a barbarian. Of several equally near, a military unit or city comes before a civilian. Of those left, it faces the one in the middle.
2. Its next tile, if it is one of your own units on a route.
3. The nearest enemy unit or city within 8 tiles. This is its front.
4. The player, as before, if there is none of these. At Peace the painted side shows.

- Civilians only look along their route.
- Rival units follow the same rules, but only toward what your seat can see. A rival never turns toward a unit hidden from you. An empire you have not met shows neither its Wars nor who it is: its units do not turn to other empires or to barbarians.
- Barbarians and the Celts ignore each other, as in the rules.
- While a turn plays, a unit keeps looking where it looked until its own moves and fights are over. Between two of them it stays as the first one left it. Then it turns once, over about half a second. With reduced motion it is simply drawn the new way.

**Why 3 and 8.** The maintainer asked for "immediately adjacent", then "a couple spaces away", then "the front that you're going towards", and left the distances to the lead. Farther than 8 tiles, a garrison deep at home would turn for a war it has no part in.

**What stays the same.** No rule, saved game or turn length. The 2D map's painted tokens have one side only. The poses themselves are #4436.
