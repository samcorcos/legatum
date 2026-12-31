# 2026-12-31: On the 3D map a city's sign clears for a fight behind it (#4463)

**Problem.** A city's sign stays centered above its town (`29-fixed-city-banners.md`, #3957). It fades to 42% over a unit, which still hid most of a unit attacking from the north.

**Decision.** While a unit behind the sign is fighting, the sign fades to 8%. It starts just before the unit's first blow or shot and comes back after its last, over less than half a second each way. The alarm ring round a city under attack fades with it.

- It counts for attackers and defenders, the garrison and units that die in the fight.
- Each unit counts only during its own fights. In a turn with several fights the sign is back between them.
- The city's health or Walls bar stays at least 78% visible with its numbers, and drops as each blow lands. Damage figures stay at full strength.
- The sign does not move, and clicks work as before.

The 2D map is unchanged: it draws covered units above the sign. With map animations off or reduced motion no fight plays, so the sign keeps its usual fade.

**Why.** The fight is what the player is watching, and the city's name can wait a second. Its health can't, because that is what the fight changes.

A sign clears only for the turn and the empire on screen. After a spectator changes whose view they watch, it does not react to a fight that empire may not know of.
