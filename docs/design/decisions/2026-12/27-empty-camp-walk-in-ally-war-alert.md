# Ranged units walk into empty camps, and the ally alert places the war (2026-12-27)

Issue #3581, from a maintainer playtest as Germany. The maintainer approved both changes.

**Empty camps.** Sending a ranged unit to an empty Barbarian camp moves it there, on every map and on touch. Arriving clears the camp and earns the Gold. Only the Ranged Attack order shoots an empty camp. On the iPhone app's native screens the orb never picks a camp as its first target (#3585). A camp with a defender is still shot at.

**Why.** The shot destroyed the camp for no Gold, so the usual click gave the worse result. The maintainer said it "feels like an error". This narrows the 12 December rule that a tap with a ranged unit shoots whatever it can hit.

**An ally is attacked.** The alert leads with who attacked whom ("Sparta attacked your ally Rome"). It then says you are at War too and, only when true, that none of your cities was attacked. A last line names the closest pair of attacker and ally cities and how far apart they are, with who holds a city when its name doesn't say so.

**Why.** The old alert sent the maintainer searching their own cities for an attack that never happened.

**Limits.** The place uses only cities the player has explored, and the line is left out when they know no city of one side. It says "closest known" because a nearer city may be undiscovered. The alert never gives the attacker's reason, because the game cannot know it from the player's view.
