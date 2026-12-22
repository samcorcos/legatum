# Hard's home defence is not larger than the threat; it is unevenly spread

**Date:** 2026-12-22. **Issue:** #2134. **Data:** 128 six-player Hard games run locally (seeds 310001 to 310128, random lineups, master bc58aaa53 plus the new counts, 0 panics), balance rows every 5 turns from turn 60.

`21-no-spare-army-at-war.md` found that home defence takes the units a second and third war add, and asked whether it is larger than the threat it answers. The balance rows now list each threatened city (`threatened`): our military units and the threats within 4 tiles, each unit counted at the nearest threatened city only, with their strength from the Army number.

Same samples as that file (one per war with an empire whose cities are within 6 tiles and with no army of 3 or more there; its three sample counts come out identical on the shared seeds):

| Wars | Samples | Our units there | Threats | Median strength, ours / threats | Some city outmatched | 3 or more spare units | Both at once |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 4,072 | 5.1 | 4.5 | 1.12 | 54% | 18% | 9% |
| 2 | 2,315 | 7.3 | 8.3 | 0.95 | 79% | 27% | 19% |
| 3 or more | 1,902 | 8.5 | 12.4 | 0.76 | 89% | 30% | 24% |

Units, threats and the median are over samples with a threatened city (85, 98 and 99%). A spare unit is one (at the city's average unit strength) a city could lose and still have twice the threat's strength and one unit; spares are summed over an empire's threatened cities.

- **Total defence is not oversized.** Pooled over border distances, with one war it about matches the threat (higher on a looser border, see Limits), and with three or more it is weaker. Holding fewer units back everywhere would weaken cities that are already outmatched.
- **It is uneven.** With three or more wars, 30% of samples have three or more spare units at home, and in four out of five of those another city is outmatched.
- **One city short of defenders stops `campaign`.** `campaign` (`crates/ai/src/military.rs`) returns before choosing a target when any own city's visible threat exceeds the sum of half the city's own power and the power of the units already given orders within 2 tiles of it (a rush with no Settlers ignores barbarian-only threats). This is not the table's "outmatched" test. A throwaway trace of 64 Hard games on seeds 310001 to 310064, with different lineups from the table's games, found it stopped on 37 / 59 / 79% of samples with one, two and three or more wars (even and odd seeds within 7 points). Of the samples with three or more spare units, that is 28 / 52 / 71% (the two-war figure is 60% on even seeds and 45% on odd).
- **No single step holds most of the spare units.** `defend_cities` gave the last order to 29% of them, and 37% got no move or shot that turn.
- **Next step:** test letting `campaign` march units no threatened city can use when another city is short, behind a Hard gene. The trace shows how often the check ends `campaign`, not how often a march would otherwise have happened.
- **Limits:** strength leaves out the city's own and its walls, so a city counted as outmatched can still be safe. Each unit and threat counts at one city only, so where two cities are close, units credited to one may also cover the other; some of the unevenness can be that. The sim sees every unit; the AI sees only what is in sight. With one war the median is 0.85 when the nearest enemy city is within 4 tiles and 1.84 when it is 5 or 6 away; part of that gap may be that an enemy garrison in its own city counts as a threat when it is within 4 tiles of ours. Samples from one game are not independent, so read the direction, not the decimals.
