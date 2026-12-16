# Diplomacy baseline from uploaded games: several fronts cost a human nothing and cost an AI cities

**Date:** 2026-12-16 (for #2042)

**Sample.** The 373 uploaded game records on the maintainer's Mac (`~/LegatumData/game-analysis/reports/*/record.json.gz`), of which 298 have a human seat, at least three teams and at least 40 turns of telemetry: 195 finished with a winner, 101 abandoned. Only the per-turn numbers were read (`telemetry[].players[]`: VP, cities, population, Science, Gold, army strength, techs, wars). The ledger lists about 1,440 finished and abandoned games in all; the rest were not on disk. Many AI versions and several players are mixed. One pass, scratch script, not checked in.

**Method.** A logistic win predictor on each team's share of, and gap to the best rival on, those seven numbers, fitted per 30-turn phase with 5-fold cross-validation by game and normalized within each game and turn. "Decided" is the first turn from which the eventual winner stays at 0.8 or above. The predictor is overconfident at the top (0.8 to 0.9 was won 62% of the time, 0.9 and above 84%).

**1. The war scale is upside down for humans.** An empire starts facing N enemy teams (held at least 10 turns); the next 30 turns:

| Defender | Fronts | Episodes | Lost a city (net) | Eliminated | Cities after / before | Win-chance change |
| --- | --- | --- | --- | --- | --- | --- |
| Human | 1 | 449 | 5% | 0% | 1.55 | +0.03 |
| Human | 2 | 182 | 9% | 1% | 1.31 | +0.08 |
| Human | 3 or more | 66 | 8% | 0% | 1.26 | +0.06 |
| AI | 1 | 2,392 | 19% | 4% | 1.26 | −0.02 |
| AI | 2 | 933 | 35% | 5% | 0.97 | −0.03 |
| AI | 3 or more | 196 | 53% | 8% | 0.83 | −0.06 |

For an AI the scale already has the wanted shape. A human at War with three or more empires keeps growing and his chance to win goes up. Telemetry does not say who declared, so human episodes include wars he started.

**2. Human favourites convert; AI favourites do not.** The first team to be the 0.5 favourite for 10 turns (from turn 30): a human favourite (167 games, median turn 35) went on to win 82%; an AI favourite (96 games, median turn 58) won 16%. Either kind faced two or more enemies within 20 turns only about a fifth of the time (22% and 16%); the median wait for a second enemy was 73 to 77 turns.

**3. Dead time.**

| Finished games | Games | Length (median) | Decided turn | Dead turns (median / mean) | Dead 50 turns or more |
| --- | --- | --- | --- | --- | --- |
| Human won | 153 | 213 | 180 | 40 / 52 | 41% |
| AI won | 42 | 260 | 218 | 0 / 24 | 19% |

Hard-only sims on the same day read 20 / 37 (`16-dead-time-in-hard-only-games.md`).

**4. Abandoned games.** Of 101 abandoned games, the human was the 0.8 favourite at the last turn in 21% (median last turn 120) and below 0.2 in 44%. So about a fifth of abandonments look like quitting a game already won.

**5. Which number picks the winner.** In these human games Gold (46% at turn 20, 52% at turn 100) and techs lead, Science follows, cities and army trail, and VP is near chance until turn 120. Caution: the human won 78% of these games, so a number the human habitually leads on (a Gold hoard) scores well for that reason alone. This table cannot separate "predicts the winner" from "marks the human seat".

**Limits.** 298 of about 1,440 games. War counts are declared wars, not fought ones: telemetry cannot tell a marching army from a phony war. Net city change mixes losses to one enemy with gains from another. Favourite and decided turns inherit the predictor's overconfidence.

**Use.** The war scale is directly measurable from uploads and has a clear target (the human rows should look like the AI rows). The conversion gap between human and AI favourites, and the lag to a second enemy, are the other two candidates for targets.
