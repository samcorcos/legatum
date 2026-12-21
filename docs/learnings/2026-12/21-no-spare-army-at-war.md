# A Hard empire at War rarely has a spare army: its units are at its own cities

**Date:** 2026-12-21. **Issue:** #2134. **Data:** 64 six-player Hard games run locally (seeds 310001 to 310064, random lineups, master 5bf741e81 plus the new counts, 0 panics), balance rows every 5 turns from turn 60.

`docs/learnings/2026-12/17-armies-at-the-front-decide-the-war-scale.md` inferred from two traced games that an empire fields one army. The balance rows now count it: each military unit is a garrison (on our city), defending (within 4 tiles of our city that has a threat as near), fighting (within 4 tiles of an enemy city) or free (none of these, 60 health or more). First match wins.

Samples at War with an empire whose cities are within 6 tiles, with no army (3 or more units) at its cities:

| Wars | Samples | Units | Garrison | Defending | Free | 3 or more free | None free |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 1,989 | 8.0 | 2.9 | 2.7 | 2.0 | 28% | 43% |
| 2 | 1,082 | 9.7 | 3.1 | 5.0 | 1.1 | 15% | 59% |
| 3 or more | 997 | 10.7 | 3.8 | 5.8 | 0.7 | 9% | 72% |

- **Free units are uncommon (3 or more on 9 to 28% of these samples), so a looser march gate has little to release.** That fits why `pile_on`, `march_past_quiet_war` and `shared_front` did nothing. Do not retry one.
- **More wars bring a slightly bigger army, and home defence takes all of it.** From one war to three or more, units rise by 2.7 and units defending by 3.1.
- **Next step:** compare the units defending a threatened city with the threat there. If defence is oversized, holding fewer back frees an army without building one; if it is not, only more production for the field army will.
- **Limits:** Sparta marches below 60 health, so its free count can read low (hurt units left out average 0.1 per sample over all factions). Samples from one game are not independent, so read the direction, not the decimals. One hostile unit, a barbarian included, makes a city threatened, and on a tight border an attacker near our own threatened city counts as defending. Both make "defending" an upper bound on real defence.
