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

## Three planner gates that are not the cause (same day)

Each was a Hard gene tested on 640 paired six-player games against the branch with the gene off, then deleted. The share of an empire's wars with an army at the enemy stayed at 56 to 58% with one war, 39 to 41% with two and 30 to 31% with three in every arm, and city loss by armies present did not move.

| Gene | What it did | Runs |
| --- | --- | --- |
| `pile_on` 15 and 30 | A city whose owner is fighting other teams passes the campaign force threshold at worse odds | 49951974544, 49951995234 |
| `march_past_quiet_war` | `plan.rs::campaign_forecast_with` refuses any march while a second war is open ("the army can't be in two places"); lifted when that enemy has no unit in sight within 6 tiles of our cities | 49958490990 |
| `shared_front` (alone and with the one above) | With no campaign to run, the free army stages on the nearest city of an enemy other teams also fight | 49961652592, 49961671091 |

- **Distance** (run 49955837923, 320 games): 73 to 82% of wars are between empires with cities within 6 tiles. Beyond 6 tiles an army is at the enemy 19% of the time with one war and 0 to 5% with two or more.
- **What the numbers fit:** an empire fields one field army. It is at an enemy 57% of the time with one war, and that one army is spread over the wars it has (40% of two, 30% of three). In a two-game decision trace, on turns at War with a neighbour and no army there, no campaign was offered on 55 of 79 seat-turns ("funded forecast unavailable": the army cannot take a city alone), the plan was Peace on 39, and 43% of unit orders were city defence or garrison against 12% campaign.
- **So the gates were not holding a ready army back.** Getting a second and third army to a defender needs more field army per empire, or a siege forecast that counts the other teams' armies at the city, not a looser gate. Do not retry a gate on the march decision without first showing free units exist on those turns.
- **Limit:** the trace is two games; the one-army reading is an inference from the presence shares, not a direct count of free units.
