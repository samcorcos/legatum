# 2026-12-31: On the 3D map the defender strikes back (#4460)

**Problem.** A melee costs the attacker health too, and may kill him. On the 3D map only the attacker struck: the defender just took the blow. An attacker who lost the fight fell dead with nobody touching him.

**Decision.** When an attacker loses health in a melee against a unit, the defender is seen to strike him.

- The defender's blow lands 0.2 seconds after the attacker's. The attacker is pushed and bends back from it, and goes on with his own strike.
- An attacker who dies falls only after that blow.
- A defender who dies strikes at the same moment as he is struck, and then falls. So does one killed in that moment by somebody you can't see.
- A defender who has an attack of his own to begin strikes back sooner. If his own attack lands at the same moment as the blow he takes, that one strike does for both, and both he strikes are pushed as it lands.
- Nothing is added for ranged, air or city attacks, for an attacker who loses no health, or for an attacker you can't see.

**Why 0.2 seconds.** One blow and then its answer read better than two at once, but the attacker steps back out of reach soon after his strike.

**What stays the same.** No rule, forecast or saved game. The turn, the queue of fights, the winner's walk onto the hex and the fading of the fallen keep their times. The 2D map is as it was.

**What waits for the defender's blow.** The attacker's health bar over the unit, his damage number (`30-3d-what-a-blow-cost-follows-it.md`), his health and battle record in the unit panel, and his fall. If another enemy strikes him in the same round, his bar drops with that blow, so that it never rises again.

**What does not wait.** The "Destroyed" label. It shows just after the first blow, up to 0.14 seconds before he is struck, because the length of the queue counts from it.
