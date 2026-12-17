# The war scale is set by how many enemies bring an army, not by how many declare

**Date:** 2026-12-17. **Issue/PR:** #2134, #2135. **Data:** Actions `ai-bench.yml` run 49948944904, 320 six-player Hard games (seeds 250001 to 250320), new `at_front` counts in the sim's balance rows (every 5 turns from turn 60).

An "army at its cities" is an enemy empire with 3 or more land or sea military units within 4 tiles of one of the defender's cities.

| Enemy teams at War | Enemy teams with an army at its cities | Share of samples | Loses a city within 30 turns | Cities after 30 turns |
| --- | --- | --- | --- | --- |
| 1 | 0 | 54% | 15% | 1.11x |
| 1 | 1 | 46% | 29% | 1.00x |
| 2 | 0 | 27% | 16% | 1.13x |
| 2 | 1 | 44% | 29% | 1.02x |
| 2 | 2 | 29% | 45% | 0.91x |
| 3 or more | 0 | 12% | 24% | 1.11x |
| 3 or more | 1 | 28% | 31% | 1.02x |
| 3 or more | 2 | 34% | 44% | 0.93x |
| 3 or more | 3 or more | 26% | 57% | 0.85x |

- **Each army that turns up adds about 14 points of city loss.** One army: 29 to 31%, whatever the number of declared enemies. Two: 44 to 45%. Three: 57%.
- **Most declared enemies do not turn up.** An empire at War with two teams has both at its cities 29% of the time; with three or more, all of them 26% of the time. An empire with one war has an army at that enemy 57% of the time; with three wars, at 30% of them.
- So a second or third declaration is mostly a paper war. This is what the maintainer saw ("we're technically at war, they don't send any troops").
- **Limits:** Hard-only games. The count includes units defending a city of their own that stands within 4 tiles of the enemy's, so "army at its cities" overstates attackers on a tight border. Even with three armies present the defender keeps 85% of its cities.
