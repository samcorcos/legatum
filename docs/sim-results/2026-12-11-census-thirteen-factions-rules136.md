# Simulation: census-thirteen-factions-rules136 (2026-12-11)

2080 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 4 threads, started 2026-12-11T08:12:04Z. Wall time 10442.9s.

Source checkout at run start: `0f8fbe4f37f98f8356af3088aed0a8b004bdf3d6`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the cyclic rosters of eight over every faction (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["./target/release/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2080","--seed","9311003","--threads","4","--label","census-thirteen-factions-rules136"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2080 of 2080 |
| Game length, turns (mean / median / min-max) | 282.2 / 274 / 183-500 |
| Win reason mix | VP hold 98.0%, Capitals 1.7%, Turn limit 0.1%, Draw 0.1% |
| Median end turn | 274 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 1.7% / 98.0% / 0.1% / 0.1% |
| Games reaching the World War era (any empire) | 2080 of 2080 (100.0%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 3298 / 905 / 2086 / 307 |
| Hold break rate | 27.4% of started; 30.3% of resolved (broken / (broken + completed)) |
| Hold wins | 2039 |
| First reach to win, turns (mean / median / min-max) | 11.7 / 9 / 9-193 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 222 |
| Wins by a team another team beat to its target | 269 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 2039 | 281.4 / 273 / 183-497 |
| Capitals | 36 | 304.9 / 306 / 223-430 |
| Turn limit | 2 | 500.0 / 500 / 500-500 |
| Draw | 3 | 415.7 / 500 / 247-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 131 | 6.3% |
| India | 214 | 10.3% |
| Byzantium | 141 | 6.8% |
| Germany | 174 | 8.4% |
| Celts | 165 | 7.9% |
| Mongols | 165 | 7.9% |
| Sparta | 161 | 7.8% |
| Athens | 184 | 8.9% |
| Aztecs | 153 | 7.4% |
| Egypt | 156 | 7.5% |
| Rome | 129 | 6.2% |
| Russia | 202 | 9.7% |
| Inca | 102 | 4.9% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 2039 | 98.0% |
| Conquest | 0 | 0.0% |
| Capitals | 36 | 1.7% |
| Turn limit | 2 | 0.1% |
| Draw | 3 | 0.1% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1280 | 131 | 10.2% |
| India | 1280 | 214 | 16.7% |
| Byzantium | 1280 | 141 | 11.0% |
| Germany | 1280 | 174 | 13.6% |
| Celts | 1280 | 165 | 12.9% |
| Mongols | 1280 | 165 | 12.9% |
| Sparta | 1280 | 161 | 12.6% |
| Athens | 1280 | 184 | 14.4% |
| Aztecs | 1280 | 153 | 12.0% |
| Egypt | 1280 | 156 | 12.2% |
| Rome | 1280 | 129 | 10.1% |
| Russia | 1280 | 202 | 15.8% |
| Inca | 1280 | 102 | 8.0% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16640 | 2077 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1280 | 131 | 10.2% |
| India | Hard | 1280 | 214 | 16.7% |
| Byzantium | Hard | 1280 | 141 | 11.0% |
| Germany | Hard | 1280 | 174 | 13.6% |
| Celts | Hard | 1280 | 165 | 12.9% |
| Mongols | Hard | 1280 | 165 | 12.9% |
| Sparta | Hard | 1280 | 161 | 12.6% |
| Athens | Hard | 1280 | 184 | 14.4% |
| Aztecs | Hard | 1280 | 153 | 12.0% |
| Egypt | Hard | 1280 | 156 | 12.2% |
| Rome | Hard | 1280 | 129 | 10.1% |
| Russia | Hard | 1280 | 202 | 15.8% |
| Inca | Hard | 1280 | 102 | 8.0% |

## Faction goal progress

Per seat: how often the faction goal's VP was first awarded before the game ended (a goal that can later be lost still counts once), and the turn of that first award (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1280 | 190 | 14.8% | 115 | 176 | 233 | 304 | 500 |
| India | 1280 | 1120 | 87.5% | 71 | 90 | 118 | 181 | 331 |
| Byzantium | 1280 | 1171 | 91.5% | 69 | 95 | 123 | 141 | 228 |
| Germany | 1280 | 242 | 18.9% | 99 | 159 | 225 | 298 | 433 |
| Celts | 1280 | 583 | 45.5% | 31 | 231 | 285 | 285 | 341 |
| Mongols | 1280 | 321 | 25.1% | 57 | 185 | 222 | 291 | 399 |
| Sparta | 1280 | 229 | 17.9% | 168 | 198 | 244 | 327 | 394 |
| Athens | 1280 | 812 | 63.4% | 159 | 236 | 255 | 255 | 255 |
| Aztecs | 1280 | 599 | 46.8% | 162 | 253 | 255 | 263 | 328 |
| Egypt | 1280 | 687 | 53.7% | 114 | 194 | 214 | 282 | 418 |
| Rome | 1280 | 59 | 4.6% | 146 | 177 | 228 | 305 | 375 |
| Russia | 1280 | 723 | 56.5% | 112 | 234 | 234 | 248 | 311 |
| Inca | 1280 | 380 | 29.7% | 86 | 139 | 219 | 271 | 444 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1280 | 659 | 216 | 659 | 419 | 178 | 248 | 0 | - | - | 843 | 197 | 13.8 | 0.5 |
| Rome | 1280 | 3 | 270 | 3 | 3 | 0 | 1 | 5 | 254 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 183 | 235 | 274 | 342 | 500 |
| Winning team VP | 3 | 10 | 10 | 12 | 16 |
| First Soldier completed (turn, per empire) | 2 | 8 | 31 | 71 | 312 |
| First Settler completed (turn, per empire) | 2 | 11 | 18 | 30 | 283 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 6 | 16 | 24 | 45 | 273 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16640 observed empires in 2080 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16058 | 582 |
| First Settler completed | 15006 | 1634 |
| First city founded | 16640 | 0 |
| Second city founded | 15711 | 929 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 2492 |
| 1 | 1911 |
| 2 | 1714 |
| 3 | 1605 |
| 4 | 1662 |
| 5 | 1644 |
| 6 | 1215 |
| 7 | 1057 |
| 8 | 588 |
| 9 | 355 |
| 10 | 1603 |
| 11 | 502 |
| 12 | 206 |
| 13 | 62 |
| 14 | 17 |
| 15 | 6 |
| 16 | 1 |

## End state

- Average game length: 282.2 turns
- Average cities per empire: 4.73
- Average techs per empire: 38.65
- Average eliminations per game: 2.58

## Strategy diversity: observed behavior (classifier v2)

2080 finished games; 16640 player seats; 2077 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4113** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 3742 | 261 | 7.0% | 22.5% | 12.6% |
| Wide | 7451 | 1586 | 21.3% | 44.8% | 76.4% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 4 | 0 | 0.0% | 0.0% | 0.0% |
| Economic | 2443 | 215 | 8.8% | 14.7% | 10.4% |
| Generalist | 3000 | 15 | 0.5% | 18.0% | 0.7% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 22.6% / 3.4% (1800) | n/a / n/a (0) | 66.7% / 0.0% (3) | 26.8% / 5.2% (1277) | 74.6% / 1.7% (1496) |
| Wide | 74.0% / 3.4% (1800) | — | n/a / n/a (0) | 91.7% / 0.0% (4) | 56.0% / 6.9% (1492) | 91.2% / 1.5% (1746) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 33.3% / 0.0% (3) | 8.3% / 0.0% (4) | n/a / n/a (0) | — | 35.0% / 25.0% (2) | 33.3% / 0.0% (3) |
| Economic | 67.9% / 5.2% (1277) | 37.1% / 6.9% (1492) | n/a / n/a (0) | 40.0% / 25.0% (2) | — | 90.6% / 1.9% (1231) |
| Generalist | 23.7% / 1.7% (1496) | 7.3% / 1.5% (1746) | n/a / n/a (0) | 66.7% / 0.0% (3) | 7.5% / 1.9% (1231) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 6 / 135 | 110 / 632 | 0 / 0 | 0 / 0 | 15 / 295 | 0 / 218 |
| India | 19 / 206 | 193 / 807 | 0 / 0 | 0 / 0 | 0 / 55 | 2 / 212 |
| Byzantium | 5 / 145 | 117 / 637 | 0 / 0 | 0 / 2 | 19 / 328 | 0 / 168 |
| Germany | 25 / 338 | 123 / 530 | 0 / 0 | 0 / 0 | 25 / 200 | 1 / 212 |
| Celts | 9 / 144 | 147 / 763 | 0 / 0 | 0 / 0 | 7 / 178 | 2 / 195 |
| Mongols | 42 / 558 | 107 / 374 | 0 / 0 | 0 / 0 | 16 / 88 | 0 / 260 |
| Sparta | 62 / 634 | 62 / 255 | 0 / 0 | 0 / 1 | 34 / 235 | 3 / 155 |
| Athens | 14 / 146 | 149 / 644 | 0 / 0 | 0 / 0 | 21 / 218 | 0 / 272 |
| Aztecs | 10 / 183 | 126 / 597 | 0 / 0 | 0 / 1 | 17 / 244 | 0 / 255 |
| Egypt | 5 / 217 | 142 / 731 | 0 / 0 | 0 / 0 | 9 / 196 | 0 / 136 |
| Rome | 23 / 516 | 74 / 280 | 0 / 0 | 0 / 0 | 32 / 248 | 0 / 236 |
| Russia | 37 / 357 | 145 / 540 | 0 / 0 | 0 / 0 | 20 / 158 | 0 / 225 |
| Inca | 4 / 163 | 91 / 661 | 0 / 0 | 0 / 0 | 0 / 0 | 7 / 456 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: Turtle/Wonder. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2077 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2080 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 46475/2080 | 22.344 | 2080/2080 (100.0%) |
| Peace offers | 170671/2080 | 82.053 | 2080/2080 (100.0%) |
| Peace agreements | 45747/2080 | 21.994 | 2080/2080 (100.0%) |
| Battles | 3051843/2080 | 1467.232 | 2080/2080 (100.0%) |
| City captures | 50840/2080 | 24.442 | 2080/2080 (100.0%) |
| Settler captures | 11754/2080 | 5.651 | 2041/2080 (98.1%) |
| Eliminations | 5373/2080 | 2.583 | 2018/2080 (97.0%) |

## Terminal VP sources

2080 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 7417/16640 | 7417/16640 | 1962/2077 |
| Faction goals | 11804/16640 | 11804/16640 | 3492/2077 |
| Era objectives | 49159/16640 | 49159/16640 | 13604/2077 |
| Capitals taken | 4404/16640 | 4404/16640 | 2758/2077 |
| Total VP | 72784/16640 | 72784/16640 | 21816/2077 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 158/1020 (15.5%) | 1 |
| Tied leaders (winner in set) | 893/1060 (84.2%) | 2 |
| Any leader set | 1051/2080 (50.5%) | 3 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15548/16640 | 13 | 46 | 53 | 63 | 163 | -2.5 (2077) |
| Medieval | 15514/16640 | 41 | 66 | 74 | 85 | 192 | -3.3 (2077) |
| Renaissance | 15295/16640 | 80 | 103 | 112 | 127 | 256 | -4.4 (2077) |
| Industrial | 14698/16640 | 89 | 110 | 139 | 164 | 295 | -11.8 (2077) |
| Machine Age | 12536/16640 | 144 | 173 | 188 | 216 | 330 | -9.3 (2077) |
| World War | 12448/16640 | 144 | 173 | 189 | 219 | 330 | -9.5 (2077) |
| Modern | 8112/16640 | 182 | 230 | 255 | 272 | 416 | -7.1 (1892) |
| Future | 4487/16640 | 216 | 254 | 273 | 306 | 469 | -5.4 (1254) |

Research idle turns (techs left, no research set): 6138, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16008/16640 | 20 | 2035 BC | 6000 BC |
| Ancient | Bronze Working | 15175/16640 | 16 | 2449 BC | 3300 BC |
| Ancient | Masonry | 16385/16640 | 9 | 3173 BC | 3000 BC |
| Ancient | Sailing | 15549/16640 | 52 | 100 AD | 3100 BC |
| Ancient | Currency | 14375/16640 | 49 | 51 BC | 600 BC |
| Ancient | Writing | 15961/16640 | 23 | 1725 BC | 3200 BC |
| Classical | Mathematics | 15631/16640 | 39 | 551 BC | 300 BC |
| Classical | Engineering | 15565/16640 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15915/16640 | 30 | 1000 BC | 1200 BC |
| Classical | Horsemanship | 15619/16640 | 72 | 860 AD | n/a |
| Classical | Code of Laws | 15518/16640 | 70 | 800 AD | 1754 BC |
| Classical | Philosophy | 15531/16640 | 56 | 300 AD | 500 BC |
| Medieval | Feudalism | 15496/16640 | 75 | 950 AD | n/a |
| Medieval | Machinery | 15531/16640 | 64 | 620 AD | n/a |
| Medieval | Guilds | 15326/16640 | 108 | 1580 AD | n/a |
| Medieval | Chivalry | 14291/16640 | 88 | 1340 AD | n/a |
| Medieval | Education | 15407/16640 | 77 | 1010 AD | 1088 AD |
| Medieval | Crop Rotation | 15304/16640 | 111 | 1610 AD | n/a |
| Renaissance | Gunpowder | 15483/16640 | 85 | 1250 AD | n/a |
| Renaissance | Metallurgy | 15396/16640 | 98 | 1480 AD | n/a |
| Renaissance | Military Engineering | 15413/16640 | 98 | 1480 AD | n/a |
| Renaissance | Banking | 13784/16640 | 115 | 1650 AD | 1397 AD |
| Renaissance | Printing Press | 14736/16640 | 138 | 1798 AD | 1440 AD |
| Industrial | Rifling | 15080/16640 | 133 | 1779 AD | n/a |
| Industrial | Military Science | 15130/16640 | 126 | 1753 AD | n/a |
| Industrial | Ballistics | 14920/16640 | 140 | 1805 AD | n/a |
| Industrial | Industrialization | 14838/16640 | 125 | 1750 AD | 1769 AD |
| Industrial | Steam Power | 13377/16640 | 180 | 1902 AD | n/a |
| Industrial | Railways | 12536/16640 | 188 | 1911 AD | 1825 AD |
| Machine Age | Replaceable Parts | 14410/16640 | 151 | 1846 AD | 1800 AD |
| Machine Age | Combustion | 13952/16640 | 163 | 1883 AD | 1876 AD |
| Machine Age | Steel | 14218/16640 | 157 | 1868 AD | 1856 AD |
| Machine Age | Assembly Line | 11801/16640 | 183 | 1906 AD | 1913 AD |
| Machine Age | Flight | 13567/16640 | 169 | 1890 AD | 1903 AD |
| Machine Age | Electricity | 13135/16640 | 177 | 1899 AD | 1879 AD |
| World War | Mass Mobilisation | 10236/16640 | 228 | 1981 AD | n/a |
| World War | Heavy Ordnance | 11692/16640 | 204 | 1934 AD | 1926 AD |
| World War | Armoured Warfare | 10824/16640 | 223 | 1969 AD | 1916 AD |
| World War | Air Power | 8370/16640 | 256 | 2032 AD | n/a |
| World War | Electronics | 12063/16640 | 196 | 1922 AD | n/a |
| Modern | Mechanised Warfare | 8328/16640 | 248 | 2022 AD | n/a |
| Modern | Composite Armour | 8748/16640 | 243 | 2014 AD | n/a |
| Modern | Guided Missiles | 10499/16640 | 224 | 1971 AD | n/a |
| Modern | Jet Engines | 4510/16640 | 273 | 2049 AD | 1939 AD |
| Modern | Green Revolution | 10217/16640 | 221 | 1964 AD | n/a |
| Future | Autonomous Systems | 4973/16640 | 272 | 2048 AD | n/a |
| Future | Robotics | 6522/16640 | 262 | 2038 AD | n/a |
| Future | Fusion Power | 3664/16640 | 257 | 2033 AD | n/a |
| Future | Stealth Technology | 3394/16640 | 284 | 2060 AD | n/a |
| Future | Recursive AI | 2373/16640 | 297 | 2073 AD | n/a |

## Metric definitions

One Event::Battle, including Scout encounters, ranged shots and meeting engagements; not a war, siege or submitted attack order.

City captures use the existing GameRecord.city_captures count of Event::CityCaptured (recaptures count again). Settler captures count Event::SettlerCaptured separately; neither is inferred from ownership or unit losses.

Count the existing GameRecord.eliminations entries, one per Event::PlayerEliminated; telemetry.elimination_count is their length. Never infer from final alive flags.

Final-state VP: scored World Age cards and Celtic-sacked rival capitals are banked; held rival capitals count for their holder; Great Works and faction goals use their held core VpSource entries for the current holder. Player sources reconcile to core vp_total; team sources sum each member once and reconcile to core team_vp. Player, team and winning-team populations are separate views, never added together. Eliminated members retain banked VP, as in core scoring.

After resolution AND scoring of turn 50, when GameState.turn is 51, before turn-51 orders. Rank all initial TEAMS by core team_vp (sum every member once), matching the probe's all-seat population. Equal VP preserves the entire leader set: no population or ID tie-break. Games ending on turn 50 are eligible; games ending earlier are excluded. Turn-75 replay comeback data is independent.

Per initial empire, record the resolved turn (turn 1 is the first turn) of its first Event::ProductionCompleted for Soldier and Settler, and its second Event::CityFounded. Starting units and captured units do not count as production; purchases count only when production actually completes. City captures do not count as founding, and losing a city does not reset the founding count. Null means never reached by the end of observed play. Distributions pool reached empires only, using the report's existing percentile convention; reached and never counts include eliminated empires and safety-cap stops. Cap stops are censored, not proof a milestone could never happen. Only first plays count; panics and legacy records without opening telemetry are excluded, not never observations.

A team wins by VP only after standing at its VP target at data::VP_HOLD_TURNS consecutive turn ends (10 Standard); the turn it reaches the target is the first held turn. Started = Event::VictoryHoldStarted; broken = Event::VictoryHoldBroken (dropped below the target or was eliminated); completed = the hold reached the full count (a VP win, or a draw when several teams complete with identical standings); unfinished = still running when the game ended otherwise (conquest, turn limit, safety cap). started = broken + completed + unfinished. Break rate = broken / started, and broken / (broken + completed) over resolved holds. First reach to win = win turn minus the first turn the winner ever stood at its target (includes broken holds); final hold start to win is always turns_needed - 1. A comeback is a hold win by a team that broke an earlier hold of its own; wins not first to reach are hold wins where another team first stood at its target strictly earlier. Only games with games[].telemetry.victory_holds count; panics and older reports are excluded, not zero. Outcome `vp` means a completed hold: a winner at or above its target at the turn limit without a completed hold is `turn_limit`.

Event totals and incidence use first plays with telemetry, including runner-stopped games; panics and legacy records without telemetry are excluded, not zeros. Terminal score populations use finished games only. Snowball cohorts use finished games with a turn-50 snapshot and at least one team; unique and tied leaders are separate. Draws stay in each eligible denominator and count as no leader win. Unfinished games have no eventual result and are excluded. Empty denominators are reported as 0/0 (no rate).

Definitions reuse [balance-probe-1](../analysis/balance-probe-1.md) and [the probe's definitions](../../tools/analysis/README.md); this report is a fresh simulation sample, not a rerun of those campaigns.

## Promotions

2080 games with promotion telemetry. Promotions are UnitPromoted events by the level reached; final units are military units alive when the game ended.

| Level | Promotions / game | Final units / game |
| --- | --- | --- |
| 0 | 0.00 | 43.26 |
| 1 | 85.44 | 8.35 |
| 2 | 25.31 | 4.24 |
| 3 | 7.86 | 1.33 |
| 4 | 1.79 | 0.38 |
| 5 | 0.34 | 0.10 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 9311003 | 295 | 1585 | 26 | 5 | 5 |
| 1 | 9311004 | 287 | 1386 | 22 | 8 | 1 |
| 2 | 9311005 | 324 | 1554 | 21 | 9 | 1 |
| 3 | 9311006 | 242 | 912 | 19 | 5 | 2 |
| 4 | 9311007 | 346 | 1149 | 19 | 3 | 3 |
| 5 | 9311008 | 203 | 1195 | 15 | 5 | 2 |
| 6 | 9311009 | 329 | 1746 | 28 | 12 | 2 |
| 7 | 9311010 | 224 | 878 | 15 | 1 | 2 |
| 8 | 9311011 | 290 | 1522 | 21 | 10 | 3 |
| 9 | 9311012 | 302 | 1287 | 25 | 2 | 4 |
| 10 | 9311013 | 297 | 1977 | 26 | 9 | 3 |
| 11 | 9311014 | 280 | 1313 | 26 | 5 | 2 |
| 12 | 9311015 | 258 | 1211 | 18 | 2 | 2 |
| 13 | 9311016 | 293 | 1415 | 23 | 8 | 2 |
| 14 | 9311017 | 260 | 1124 | 19 | 13 | 2 |
| 15 | 9311018 | 297 | 1405 | 21 | 11 | 1 |
| 16 | 9311019 | 225 | 939 | 29 | 6 | 6 |
| 17 | 9311020 | 276 | 1623 | 25 | 9 | 2 |
| 18 | 9311021 | 357 | 1939 | 31 | 17 | 2 |
| 19 | 9311022 | 340 | 1937 | 26 | 15 | 3 |
| 20 | 9311023 | 266 | 1301 | 12 | 4 | 3 |
| 21 | 9311024 | 370 | 2298 | 37 | 6 | 3 |
| 22 | 9311025 | 265 | 1013 | 20 | 8 | 2 |
| 23 | 9311026 | 271 | 1210 | 14 | 7 | 2 |
| 24 | 9311027 | 228 | 902 | 19 | 10 | 5 |
| 25 | 9311028 | 256 | 1136 | 14 | 4 | 4 |
| 26 | 9311029 | 299 | 1585 | 29 | 2 | 1 |
| 27 | 9311030 | 241 | 709 | 12 | 7 | 2 |
| 28 | 9311031 | 251 | 939 | 17 | 0 | 3 |
| 29 | 9311032 | 324 | 1821 | 26 | 9 | 3 |
| 30 | 9311033 | 267 | 1315 | 26 | 2 | 4 |
| 31 | 9311034 | 342 | 1866 | 36 | 3 | 4 |
| 32 | 9311035 | 290 | 1711 | 31 | 4 | 2 |
| 33 | 9311036 | 290 | 1593 | 23 | 6 | 4 |
| 34 | 9311037 | 253 | 1083 | 19 | 6 | 3 |
| 35 | 9311038 | 267 | 1259 | 31 | 2 | 3 |
| 36 | 9311039 | 318 | 1483 | 28 | 1 | 2 |
| 37 | 9311040 | 306 | 1611 | 31 | 0 | 1 |
| 38 | 9311041 | 257 | 1479 | 23 | 6 | 2 |
| 39 | 9311042 | 279 | 1206 | 26 | 9 | 3 |
| 40 | 9311043 | 320 | 1931 | 35 | 11 | 4 |
| 41 | 9311044 | 324 | 2010 | 22 | 5 | 2 |
| 42 | 9311045 | 268 | 930 | 14 | 5 | 2 |
| 43 | 9311046 | 255 | 1456 | 25 | 10 | 3 |
| 44 | 9311047 | 326 | 1673 | 28 | 8 | 4 |
| 45 | 9311048 | 277 | 1330 | 18 | 12 | 1 |
| 46 | 9311049 | 259 | 1224 | 24 | 6 | 3 |
| 47 | 9311050 | 268 | 1290 | 22 | 4 | 2 |
| 48 | 9311051 | 295 | 1531 | 30 | 13 | 2 |
| 49 | 9311052 | 223 | 1047 | 20 | 13 | 1 |
| 50 | 9311053 | 354 | 1979 | 35 | 5 | 3 |
| 51 | 9311054 | 356 | 2151 | 38 | 5 | 3 |
| 52 | 9311055 | 248 | 1448 | 27 | 5 | 4 |
| 53 | 9311056 | 259 | 1115 | 23 | 6 | 1 |
| 54 | 9311057 | 260 | 946 | 15 | 7 | 1 |
| 55 | 9311058 | 305 | 1523 | 22 | 9 | 1 |
| 56 | 9311059 | 244 | 1455 | 26 | 9 | 3 |
| 57 | 9311060 | 244 | 1471 | 25 | 3 | 3 |
| 58 | 9311061 | 244 | 1387 | 23 | 5 | 3 |
| 59 | 9311062 | 316 | 1810 | 41 | 10 | 2 |
| 60 | 9311063 | 215 | 987 | 25 | 2 | 1 |
| 61 | 9311064 | 271 | 1584 | 27 | 4 | 3 |
| 62 | 9311065 | 347 | 2140 | 25 | 3 | 1 |
| 63 | 9311066 | 245 | 1349 | 18 | 6 | 1 |
| 64 | 9311067 | 256 | 1417 | 32 | 4 | 4 |
| 65 | 9311068 | 241 | 1296 | 22 | 3 | 4 |
| 66 | 9311069 | 333 | 1716 | 33 | 5 | 2 |
| 67 | 9311070 | 226 | 1139 | 16 | 6 | 2 |
| 68 | 9311071 | 272 | 1504 | 23 | 12 | 2 |
| 69 | 9311072 | 263 | 1407 | 27 | 6 | 1 |
| 70 | 9311073 | 267 | 1280 | 20 | 5 | 3 |
| 71 | 9311074 | 269 | 1616 | 22 | 5 | 2 |
| 72 | 9311075 | 264 | 1527 | 29 | 5 | 1 |
| 73 | 9311076 | 254 | 1467 | 29 | 6 | 3 |
| 74 | 9311077 | 324 | 1747 | 31 | 13 | 2 |
| 75 | 9311078 | 250 | 1531 | 30 | 2 | 4 |
| 76 | 9311079 | 256 | 1406 | 20 | 5 | 3 |
| 77 | 9311080 | 261 | 1312 | 27 | 3 | 4 |
| 78 | 9311081 | 228 | 1396 | 20 | 1 | 2 |
| 79 | 9311082 | 264 | 1608 | 22 | 5 | 1 |
| 80 | 9311083 | 247 | 1368 | 24 | 6 | 4 |
| 81 | 9311084 | 310 | 1740 | 18 | 6 | 1 |
| 82 | 9311085 | 312 | 1726 | 30 | 5 | 4 |
| 83 | 9311086 | 258 | 1202 | 17 | 3 | 0 |
| 84 | 9311087 | 285 | 1531 | 16 | 4 | 2 |
| 85 | 9311088 | 327 | 1815 | 36 | 6 | 5 |
| 86 | 9311089 | 266 | 1406 | 31 | 2 | 2 |
| 87 | 9311090 | 293 | 1651 | 27 | 12 | 4 |
| 88 | 9311091 | 500 | 3454 | 38 | 4 | 4 |
| 89 | 9311092 | 280 | 1309 | 24 | 7 | 3 |
| 90 | 9311093 | 275 | 1408 | 21 | 8 | 2 |
| 91 | 9311094 | 240 | 1459 | 23 | 9 | 3 |
| 92 | 9311095 | 255 | 1432 | 17 | 4 | 2 |
| 93 | 9311096 | 305 | 1750 | 26 | 7 | 2 |
| 94 | 9311097 | 305 | 1648 | 30 | 11 | 4 |
| 95 | 9311098 | 277 | 1433 | 45 | 7 | 3 |
| 96 | 9311099 | 294 | 1157 | 14 | 8 | 3 |
| 97 | 9311100 | 256 | 1337 | 23 | 2 | 2 |
| 98 | 9311101 | 316 | 1335 | 22 | 5 | 3 |
| 99 | 9311102 | 224 | 1103 | 28 | 2 | 3 |
| 100 | 9311103 | 290 | 1542 | 20 | 8 | 1 |
| 101 | 9311104 | 313 | 1710 | 27 | 9 | 3 |
| 102 | 9311105 | 409 | 2332 | 33 | 15 | 1 |
| 103 | 9311106 | 264 | 1501 | 13 | 10 | 2 |
| 104 | 9311107 | 198 | 905 | 17 | 6 | 2 |
| 105 | 9311108 | 234 | 1102 | 20 | 2 | 3 |
| 106 | 9311109 | 290 | 1445 | 27 | 2 | 3 |
| 107 | 9311110 | 237 | 978 | 10 | 8 | 2 |
| 108 | 9311111 | 284 | 1383 | 21 | 0 | 5 |
| 109 | 9311112 | 239 | 1054 | 18 | 7 | 4 |
| 110 | 9311113 | 277 | 1376 | 24 | 7 | 2 |
| 111 | 9311114 | 343 | 1801 | 25 | 3 | 1 |
| 112 | 9311115 | 259 | 1126 | 22 | 4 | 3 |
| 113 | 9311116 | 276 | 1252 | 24 | 4 | 3 |
| 114 | 9311117 | 202 | 1008 | 18 | 6 | 2 |
| 115 | 9311118 | 259 | 1208 | 20 | 5 | 1 |
| 116 | 9311119 | 311 | 1642 | 22 | 6 | 2 |
| 117 | 9311120 | 319 | 1697 | 28 | 2 | 2 |
| 118 | 9311121 | 316 | 1397 | 21 | 8 | 2 |
| 119 | 9311122 | 338 | 2014 | 31 | 11 | 2 |
| 120 | 9311123 | 290 | 1739 | 26 | 2 | 0 |
| 121 | 9311124 | 245 | 1127 | 20 | 4 | 3 |
| 122 | 9311125 | 297 | 1372 | 20 | 11 | 1 |
| 123 | 9311126 | 299 | 1624 | 40 | 0 | 3 |
| 124 | 9311127 | 260 | 982 | 23 | 8 | 2 |
| 125 | 9311128 | 232 | 1272 | 28 | 1 | 5 |
| 126 | 9311129 | 267 | 1169 | 17 | 9 | 2 |
| 127 | 9311130 | 262 | 1120 | 22 | 3 | 3 |
| 128 | 9311131 | 270 | 1292 | 22 | 7 | 3 |
| 129 | 9311132 | 227 | 930 | 20 | 6 | 3 |
| 130 | 9311133 | 252 | 941 | 16 | 2 | 3 |
| 131 | 9311134 | 296 | 1271 | 22 | 6 | 4 |
| 132 | 9311135 | 301 | 1804 | 27 | 6 | 2 |
| 133 | 9311136 | 305 | 1343 | 24 | 5 | 3 |
| 134 | 9311137 | 232 | 772 | 14 | 2 | 3 |
| 135 | 9311138 | 318 | 1657 | 32 | 2 | 2 |
| 136 | 9311139 | 277 | 1304 | 19 | 5 | 2 |
| 137 | 9311140 | 257 | 1262 | 29 | 10 | 5 |
| 138 | 9311141 | 289 | 1459 | 28 | 10 | 4 |
| 139 | 9311142 | 268 | 1421 | 26 | 8 | 3 |
| 140 | 9311143 | 256 | 1120 | 26 | 3 | 3 |
| 141 | 9311144 | 219 | 1247 | 29 | 4 | 4 |
| 142 | 9311145 | 321 | 1489 | 38 | 12 | 2 |
| 143 | 9311146 | 265 | 1322 | 18 | 2 | 6 |
| 144 | 9311147 | 264 | 1340 | 37 | 5 | 6 |
| 145 | 9311148 | 376 | 1685 | 36 | 10 | 3 |
| 146 | 9311149 | 303 | 1447 | 24 | 3 | 3 |
| 147 | 9311150 | 263 | 1251 | 20 | 3 | 2 |
| 148 | 9311151 | 275 | 1142 | 21 | 7 | 0 |
| 149 | 9311152 | 348 | 2318 | 39 | 7 | 3 |
| 150 | 9311153 | 265 | 1379 | 17 | 3 | 1 |
| 151 | 9311154 | 237 | 784 | 14 | 7 | 2 |
| 152 | 9311155 | 318 | 2022 | 30 | 5 | 1 |
| 153 | 9311156 | 223 | 1006 | 17 | 2 | 3 |
| 154 | 9311157 | 352 | 1746 | 25 | 3 | 3 |
| 155 | 9311158 | 341 | 1900 | 33 | 4 | 1 |
| 156 | 9311159 | 341 | 1995 | 26 | 9 | 2 |
| 157 | 9311160 | 303 | 1530 | 28 | 4 | 3 |
| 158 | 9311161 | 264 | 1365 | 19 | 8 | 2 |
| 159 | 9311162 | 227 | 1024 | 14 | 6 | 3 |
| 160 | 9311163 | 266 | 1681 | 20 | 1 | 0 |
| 161 | 9311164 | 249 | 1405 | 25 | 4 | 2 |
| 162 | 9311165 | 236 | 1252 | 21 | 8 | 3 |
| 163 | 9311166 | 297 | 1432 | 31 | 1 | 3 |
| 164 | 9311167 | 183 | 659 | 14 | 8 | 3 |
| 165 | 9311168 | 298 | 1379 | 19 | 16 | 3 |
| 166 | 9311169 | 306 | 1917 | 25 | 3 | 0 |
| 167 | 9311170 | 229 | 967 | 8 | 3 | 1 |
| 168 | 9311171 | 288 | 1794 | 40 | 3 | 2 |
| 169 | 9311172 | 283 | 929 | 12 | 10 | 1 |
| 170 | 9311173 | 269 | 1444 | 27 | 2 | 1 |
| 171 | 9311174 | 249 | 1537 | 21 | 7 | 3 |
| 172 | 9311175 | 253 | 1265 | 18 | 3 | 3 |
| 173 | 9311176 | 282 | 1434 | 26 | 0 | 3 |
| 174 | 9311177 | 297 | 1485 | 23 | 6 | 2 |
| 175 | 9311178 | 238 | 1214 | 18 | 2 | 3 |
| 176 | 9311179 | 235 | 1177 | 23 | 6 | 4 |
| 177 | 9311180 | 252 | 1302 | 36 | 4 | 4 |
| 178 | 9311181 | 235 | 1032 | 18 | 4 | 2 |
| 179 | 9311182 | 343 | 2484 | 33 | 13 | 2 |
| 180 | 9311183 | 248 | 1595 | 22 | 5 | 3 |
| 181 | 9311184 | 278 | 1505 | 25 | 4 | 3 |
| 182 | 9311185 | 257 | 1312 | 18 | 13 | 3 |
| 183 | 9311186 | 306 | 2201 | 30 | 11 | 2 |
| 184 | 9311187 | 384 | 2302 | 38 | 9 | 3 |
| 185 | 9311188 | 243 | 1254 | 10 | 4 | 3 |
| 186 | 9311189 | 260 | 1574 | 33 | 3 | 3 |
| 187 | 9311190 | 235 | 1158 | 21 | 5 | 2 |
| 188 | 9311191 | 289 | 1520 | 29 | 11 | 2 |
| 189 | 9311192 | 244 | 1458 | 32 | 3 | 3 |
| 190 | 9311193 | 251 | 1435 | 25 | 2 | 2 |
| 191 | 9311194 | 329 | 1895 | 32 | 3 | 1 |
| 192 | 9311195 | 396 | 2817 | 32 | 14 | 2 |
| 193 | 9311196 | 192 | 928 | 17 | 7 | 1 |
| 194 | 9311197 | 314 | 1785 | 29 | 6 | 2 |
| 195 | 9311198 | 249 | 1292 | 29 | 7 | 4 |
| 196 | 9311199 | 271 | 1485 | 24 | 14 | 3 |
| 197 | 9311200 | 270 | 1104 | 15 | 6 | 2 |
| 198 | 9311201 | 355 | 2250 | 41 | 7 | 4 |
| 199 | 9311202 | 282 | 1609 | 18 | 7 | 2 |
| 200 | 9311203 | 280 | 1463 | 22 | 6 | 2 |
| 201 | 9311204 | 253 | 1134 | 16 | 2 | 3 |
| 202 | 9311205 | 314 | 1742 | 32 | 1 | 2 |
| 203 | 9311206 | 230 | 1096 | 14 | 5 | 2 |
| 204 | 9311207 | 240 | 1255 | 22 | 8 | 2 |
| 205 | 9311208 | 299 | 1643 | 22 | 10 | 4 |
| 206 | 9311209 | 211 | 608 | 13 | 5 | 4 |
| 207 | 9311210 | 318 | 1228 | 14 | 5 | 2 |
| 208 | 9311211 | 299 | 1721 | 23 | 3 | 1 |
| 209 | 9311212 | 278 | 1468 | 23 | 4 | 2 |
| 210 | 9311213 | 359 | 1836 | 37 | 12 | 4 |
| 211 | 9311214 | 336 | 1940 | 23 | 6 | 2 |
| 212 | 9311215 | 300 | 1623 | 30 | 2 | 3 |
| 213 | 9311216 | 262 | 1072 | 17 | 5 | 2 |
| 214 | 9311217 | 294 | 1228 | 24 | 0 | 3 |
| 215 | 9311218 | 272 | 1089 | 15 | 3 | 2 |
| 216 | 9311219 | 245 | 1066 | 25 | 3 | 2 |
| 217 | 9311220 | 355 | 2197 | 54 | 4 | 2 |
| 218 | 9311221 | 253 | 1334 | 17 | 3 | 2 |
| 219 | 9311222 | 210 | 802 | 12 | 3 | 3 |
| 220 | 9311223 | 260 | 1253 | 22 | 4 | 3 |
| 221 | 9311224 | 248 | 1119 | 22 | 4 | 4 |
| 222 | 9311225 | 268 | 1213 | 26 | 5 | 4 |
| 223 | 9311226 | 276 | 1546 | 30 | 8 | 4 |
| 224 | 9311227 | 334 | 1883 | 35 | 5 | 3 |
| 225 | 9311228 | 268 | 1345 | 24 | 6 | 6 |
| 226 | 9311229 | 363 | 1970 | 39 | 6 | 3 |
| 227 | 9311230 | 437 | 2987 | 27 | 13 | 3 |
| 228 | 9311231 | 277 | 1480 | 29 | 8 | 4 |
| 229 | 9311232 | 233 | 1210 | 27 | 4 | 4 |
| 230 | 9311233 | 380 | 2369 | 19 | 8 | 2 |
| 231 | 9311234 | 280 | 1249 | 11 | 9 | 3 |
| 232 | 9311235 | 302 | 1836 | 26 | 14 | 3 |
| 233 | 9311236 | 291 | 1627 | 18 | 5 | 4 |
| 234 | 9311237 | 272 | 1531 | 19 | 6 | 3 |
| 235 | 9311238 | 264 | 1464 | 31 | 1 | 1 |
| 236 | 9311239 | 274 | 1211 | 32 | 0 | 1 |
| 237 | 9311240 | 286 | 1450 | 29 | 6 | 4 |
| 238 | 9311241 | 425 | 2266 | 36 | 10 | 4 |
| 239 | 9311242 | 243 | 889 | 21 | 5 | 5 |
| 240 | 9311243 | 227 | 1070 | 27 | 3 | 5 |
| 241 | 9311244 | 235 | 1217 | 27 | 4 | 4 |
| 242 | 9311245 | 205 | 1253 | 13 | 5 | 3 |
| 243 | 9311246 | 255 | 1123 | 25 | 0 | 3 |
| 244 | 9311247 | 372 | 2146 | 25 | 4 | 3 |
| 245 | 9311248 | 186 | 1061 | 26 | 5 | 3 |
| 246 | 9311249 | 224 | 881 | 17 | 8 | 2 |
| 247 | 9311250 | 226 | 1108 | 29 | 4 | 2 |
| 248 | 9311251 | 318 | 1818 | 31 | 2 | 3 |
| 249 | 9311252 | 257 | 1157 | 27 | 3 | 4 |
| 250 | 9311253 | 304 | 1644 | 42 | 5 | 2 |
| 251 | 9311254 | 234 | 1030 | 23 | 14 | 5 |
| 252 | 9311255 | 276 | 865 | 21 | 7 | 3 |
| 253 | 9311256 | 321 | 1690 | 31 | 3 | 1 |
| 254 | 9311257 | 243 | 907 | 18 | 0 | 3 |
| 255 | 9311258 | 270 | 1549 | 19 | 3 | 2 |
| 256 | 9311259 | 287 | 1277 | 24 | 2 | 3 |
| 257 | 9311260 | 260 | 1067 | 18 | 3 | 2 |
| 258 | 9311261 | 255 | 1326 | 17 | 1 | 1 |
| 259 | 9311262 | 280 | 1538 | 35 | 6 | 2 |
| 260 | 9311263 | 274 | 1226 | 17 | 5 | 3 |
| 261 | 9311264 | 298 | 1554 | 33 | 1 | 3 |
| 262 | 9311265 | 299 | 1552 | 35 | 6 | 3 |
| 263 | 9311266 | 298 | 1372 | 20 | 4 | 4 |
| 264 | 9311267 | 267 | 1570 | 29 | 9 | 3 |
| 265 | 9311268 | 275 | 1576 | 34 | 8 | 4 |
| 266 | 9311269 | 335 | 1893 | 24 | 11 | 0 |
| 267 | 9311270 | 243 | 1506 | 24 | 4 | 2 |
| 268 | 9311271 | 235 | 1317 | 20 | 3 | 2 |
| 269 | 9311272 | 293 | 1559 | 23 | 6 | 2 |
| 270 | 9311273 | 250 | 1346 | 26 | 4 | 3 |
| 271 | 9311274 | 221 | 1272 | 21 | 3 | 3 |
| 272 | 9311275 | 293 | 1401 | 21 | 4 | 1 |
| 273 | 9311276 | 371 | 2023 | 34 | 8 | 1 |
| 274 | 9311277 | 247 | 1428 | 22 | 3 | 2 |
| 275 | 9311278 | 283 | 1874 | 27 | 2 | 2 |
| 276 | 9311279 | 311 | 1480 | 25 | 5 | 3 |
| 277 | 9311280 | 248 | 1469 | 29 | 4 | 4 |
| 278 | 9311281 | 356 | 2162 | 31 | 3 | 3 |
| 279 | 9311282 | 264 | 1610 | 21 | 11 | 4 |
| 280 | 9311283 | 330 | 2068 | 39 | 11 | 1 |
| 281 | 9311284 | 358 | 2171 | 26 | 3 | 1 |
| 282 | 9311285 | 296 | 2010 | 42 | 5 | 3 |
| 283 | 9311286 | 247 | 1219 | 16 | 3 | 2 |
| 284 | 9311287 | 299 | 1883 | 33 | 7 | 2 |
| 285 | 9311288 | 239 | 1330 | 21 | 2 | 2 |
| 286 | 9311289 | 248 | 1363 | 17 | 3 | 2 |
| 287 | 9311290 | 276 | 1498 | 36 | 9 | 3 |
| 288 | 9311291 | 281 | 1046 | 17 | 4 | 2 |
| 289 | 9311292 | 257 | 1396 | 20 | 4 | 3 |
| 290 | 9311293 | 279 | 1389 | 21 | 5 | 2 |
| 291 | 9311294 | 273 | 1524 | 21 | 3 | 3 |
| 292 | 9311295 | 399 | 2530 | 33 | 1 | 3 |
| 293 | 9311296 | 316 | 1510 | 23 | 4 | 3 |
| 294 | 9311297 | 269 | 1504 | 34 | 6 | 3 |
| 295 | 9311298 | 251 | 946 | 21 | 2 | 2 |
| 296 | 9311299 | 273 | 1640 | 25 | 4 | 2 |
| 297 | 9311300 | 276 | 1420 | 20 | 8 | 0 |
| 298 | 9311301 | 274 | 1335 | 14 | 7 | 1 |
| 299 | 9311302 | 203 | 1094 | 21 | 6 | 3 |
| 300 | 9311303 | 346 | 2217 | 36 | 10 | 4 |
| 301 | 9311304 | 500 | 2678 | 32 | 11 | 2 |
| 302 | 9311305 | 270 | 1505 | 20 | 6 | 1 |
| 303 | 9311306 | 280 | 1469 | 27 | 12 | 3 |
| 304 | 9311307 | 247 | 1230 | 15 | 8 | 4 |
| 305 | 9311308 | 440 | 2347 | 47 | 9 | 4 |
| 306 | 9311309 | 251 | 1033 | 12 | 11 | 4 |
| 307 | 9311310 | 211 | 1066 | 25 | 7 | 1 |
| 308 | 9311311 | 366 | 1878 | 40 | 8 | 4 |
| 309 | 9311312 | 412 | 1723 | 20 | 7 | 4 |
| 310 | 9311313 | 225 | 1069 | 25 | 6 | 5 |
| 311 | 9311314 | 372 | 2030 | 31 | 7 | 2 |
| 312 | 9311315 | 323 | 1776 | 25 | 2 | 2 |
| 313 | 9311316 | 261 | 1258 | 38 | 7 | 4 |
| 314 | 9311317 | 246 | 1042 | 15 | 3 | 1 |
| 315 | 9311318 | 197 | 910 | 15 | 1 | 2 |
| 316 | 9311319 | 241 | 1051 | 23 | 4 | 3 |
| 317 | 9311320 | 208 | 1013 | 24 | 5 | 4 |
| 318 | 9311321 | 246 | 1410 | 24 | 3 | 2 |
| 319 | 9311322 | 309 | 1146 | 20 | 11 | 4 |
| 320 | 9311323 | 283 | 1317 | 15 | 4 | 3 |
| 321 | 9311324 | 273 | 1117 | 23 | 5 | 4 |
| 322 | 9311325 | 318 | 1663 | 17 | 13 | 3 |
| 323 | 9311326 | 326 | 1635 | 31 | 4 | 3 |
| 324 | 9311327 | 297 | 1124 | 19 | 10 | 3 |
| 325 | 9311328 | 254 | 1211 | 16 | 3 | 3 |
| 326 | 9311329 | 217 | 968 | 20 | 2 | 3 |
| 327 | 9311330 | 255 | 1191 | 20 | 6 | 3 |
| 328 | 9311331 | 304 | 1338 | 29 | 7 | 3 |
| 329 | 9311332 | 264 | 1353 | 24 | 4 | 2 |
| 330 | 9311333 | 262 | 1360 | 29 | 8 | 2 |
| 331 | 9311334 | 271 | 1464 | 18 | 11 | 4 |
| 332 | 9311335 | 254 | 1074 | 15 | 3 | 4 |
| 333 | 9311336 | 297 | 1362 | 27 | 5 | 3 |
| 334 | 9311337 | 267 | 1276 | 35 | 7 | 5 |
| 335 | 9311338 | 297 | 1524 | 26 | 6 | 2 |
| 336 | 9311339 | 286 | 1273 | 25 | 1 | 3 |
| 337 | 9311340 | 348 | 1654 | 30 | 9 | 3 |
| 338 | 9311341 | 247 | 1291 | 36 | 6 | 5 |
| 339 | 9311342 | 305 | 1310 | 25 | 8 | 4 |
| 340 | 9311343 | 271 | 1346 | 32 | 3 | 4 |
| 341 | 9311344 | 254 | 1222 | 32 | 6 | 2 |
| 342 | 9311345 | 368 | 1918 | 37 | 4 | 4 |
| 343 | 9311346 | 237 | 1182 | 25 | 1 | 3 |
| 344 | 9311347 | 240 | 1016 | 24 | 6 | 4 |
| 345 | 9311348 | 280 | 1503 | 24 | 10 | 3 |
| 346 | 9311349 | 247 | 1038 | 17 | 7 | 2 |
| 347 | 9311350 | 370 | 1473 | 19 | 5 | 2 |
| 348 | 9311351 | 268 | 1362 | 17 | 7 | 2 |
| 349 | 9311352 | 253 | 869 | 12 | 4 | 1 |
| 350 | 9311353 | 273 | 1255 | 26 | 1 | 5 |
| 351 | 9311354 | 347 | 1814 | 26 | 13 | 3 |
| 352 | 9311355 | 266 | 1110 | 21 | 1 | 3 |
| 353 | 9311356 | 316 | 1592 | 33 | 9 | 3 |
| 354 | 9311357 | 248 | 1057 | 22 | 3 | 4 |
| 355 | 9311358 | 326 | 1447 | 25 | 8 | 5 |
| 356 | 9311359 | 216 | 814 | 17 | 4 | 2 |
| 357 | 9311360 | 267 | 1360 | 26 | 9 | 4 |
| 358 | 9311361 | 250 | 1208 | 17 | 3 | 1 |
| 359 | 9311362 | 273 | 1242 | 27 | 4 | 4 |
| 360 | 9311363 | 267 | 1447 | 27 | 3 | 1 |
| 361 | 9311364 | 312 | 1647 | 19 | 9 | 1 |
| 362 | 9311365 | 367 | 2328 | 37 | 7 | 3 |
| 363 | 9311366 | 257 | 1199 | 25 | 9 | 2 |
| 364 | 9311367 | 300 | 1447 | 21 | 7 | 1 |
| 365 | 9311368 | 267 | 1260 | 14 | 3 | 2 |
| 366 | 9311369 | 256 | 1282 | 31 | 1 | 2 |
| 367 | 9311370 | 266 | 1218 | 24 | 3 | 4 |
| 368 | 9311371 | 363 | 1969 | 33 | 11 | 2 |
| 369 | 9311372 | 271 | 1412 | 23 | 4 | 2 |
| 370 | 9311373 | 299 | 1630 | 31 | 1 | 1 |
| 371 | 9311374 | 453 | 2951 | 45 | 12 | 4 |
| 372 | 9311375 | 247 | 1151 | 21 | 13 | 4 |
| 373 | 9311376 | 274 | 1377 | 29 | 5 | 4 |
| 374 | 9311377 | 244 | 1275 | 25 | 7 | 3 |
| 375 | 9311378 | 254 | 1428 | 17 | 8 | 2 |
| 376 | 9311379 | 258 | 1283 | 17 | 4 | 1 |
| 377 | 9311380 | 256 | 1449 | 27 | 9 | 3 |
| 378 | 9311381 | 292 | 1797 | 25 | 5 | 2 |
| 379 | 9311382 | 312 | 1612 | 27 | 2 | 3 |
| 380 | 9311383 | 313 | 1540 | 23 | 6 | 3 |
| 381 | 9311384 | 297 | 1857 | 23 | 6 | 1 |
| 382 | 9311385 | 293 | 1524 | 19 | 5 | 2 |
| 383 | 9311386 | 237 | 1320 | 17 | 3 | 1 |
| 384 | 9311387 | 197 | 787 | 25 | 4 | 2 |
| 385 | 9311388 | 260 | 1619 | 29 | 2 | 3 |
| 386 | 9311389 | 273 | 1702 | 26 | 6 | 4 |
| 387 | 9311390 | 236 | 1145 | 23 | 12 | 2 |
| 388 | 9311391 | 265 | 1134 | 23 | 6 | 4 |
| 389 | 9311392 | 199 | 1259 | 16 | 6 | 1 |
| 390 | 9311393 | 233 | 947 | 26 | 11 | 5 |
| 391 | 9311394 | 279 | 1252 | 24 | 6 | 1 |
| 392 | 9311395 | 233 | 1199 | 19 | 12 | 2 |
| 393 | 9311396 | 268 | 1241 | 8 | 4 | 2 |
| 394 | 9311397 | 204 | 1012 | 12 | 8 | 1 |
| 395 | 9311398 | 275 | 1465 | 20 | 1 | 0 |
| 396 | 9311399 | 294 | 1648 | 18 | 1 | 3 |
| 397 | 9311400 | 243 | 900 | 18 | 9 | 2 |
| 398 | 9311401 | 330 | 1806 | 32 | 3 | 2 |
| 399 | 9311402 | 302 | 1533 | 37 | 10 | 4 |
| 400 | 9311403 | 363 | 2242 | 41 | 5 | 3 |
| 401 | 9311404 | 239 | 1315 | 16 | 5 | 3 |
| 402 | 9311405 | 311 | 1856 | 37 | 4 | 3 |
| 403 | 9311406 | 243 | 1211 | 21 | 7 | 2 |
| 404 | 9311407 | 269 | 1510 | 22 | 7 | 1 |
| 405 | 9311408 | 253 | 1233 | 27 | 13 | 2 |
| 406 | 9311409 | 298 | 1753 | 20 | 11 | 1 |
| 407 | 9311410 | 221 | 1224 | 14 | 13 | 3 |
| 408 | 9311411 | 357 | 2209 | 24 | 6 | 1 |
| 409 | 9311412 | 304 | 1396 | 20 | 5 | 4 |
| 410 | 9311413 | 360 | 2278 | 28 | 1 | 2 |
| 411 | 9311414 | 240 | 1402 | 18 | 5 | 2 |
| 412 | 9311415 | 369 | 2149 | 43 | 7 | 3 |
| 413 | 9311416 | 256 | 1250 | 12 | 4 | 4 |
| 414 | 9311417 | 256 | 1011 | 27 | 4 | 5 |
| 415 | 9311418 | 250 | 1306 | 22 | 6 | 3 |
| 416 | 9311419 | 261 | 1088 | 24 | 4 | 3 |
| 417 | 9311420 | 223 | 1390 | 29 | 4 | 3 |
| 418 | 9311421 | 358 | 2348 | 21 | 1 | 2 |
| 419 | 9311422 | 264 | 1627 | 19 | 7 | 0 |
| 420 | 9311423 | 302 | 1476 | 22 | 4 | 3 |
| 421 | 9311424 | 306 | 1682 | 21 | 1 | 2 |
| 422 | 9311425 | 239 | 1029 | 18 | 6 | 2 |
| 423 | 9311426 | 290 | 1395 | 27 | 8 | 4 |
| 424 | 9311427 | 241 | 1054 | 22 | 4 | 1 |
| 425 | 9311428 | 280 | 1341 | 28 | 6 | 5 |
| 426 | 9311429 | 237 | 1117 | 17 | 3 | 3 |
| 427 | 9311430 | 258 | 1403 | 41 | 0 | 6 |
| 428 | 9311431 | 309 | 1815 | 32 | 10 | 2 |
| 429 | 9311432 | 194 | 1125 | 11 | 8 | 2 |
| 430 | 9311433 | 267 | 1164 | 18 | 7 | 3 |
| 431 | 9311434 | 272 | 1368 | 34 | 6 | 3 |
| 432 | 9311435 | 334 | 1744 | 18 | 8 | 5 |
| 433 | 9311436 | 258 | 1186 | 19 | 12 | 2 |
| 434 | 9311437 | 295 | 1726 | 17 | 3 | 0 |
| 435 | 9311438 | 239 | 1088 | 19 | 7 | 3 |
| 436 | 9311439 | 274 | 1416 | 15 | 6 | 1 |
| 437 | 9311440 | 216 | 930 | 18 | 5 | 1 |
| 438 | 9311441 | 287 | 1309 | 27 | 7 | 4 |
| 439 | 9311442 | 293 | 1153 | 21 | 5 | 2 |
| 440 | 9311443 | 232 | 1121 | 21 | 4 | 3 |
| 441 | 9311444 | 256 | 1244 | 20 | 9 | 4 |
| 442 | 9311445 | 372 | 2177 | 36 | 9 | 4 |
| 443 | 9311446 | 430 | 2321 | 46 | 7 | 5 |
| 444 | 9311447 | 275 | 1111 | 24 | 4 | 6 |
| 445 | 9311448 | 312 | 1601 | 26 | 1 | 2 |
| 446 | 9311449 | 372 | 2159 | 30 | 6 | 3 |
| 447 | 9311450 | 237 | 804 | 21 | 5 | 3 |
| 448 | 9311451 | 358 | 1959 | 43 | 7 | 1 |
| 449 | 9311452 | 284 | 1343 | 26 | 3 | 2 |
| 450 | 9311453 | 235 | 1057 | 16 | 0 | 2 |
| 451 | 9311454 | 277 | 1450 | 20 | 4 | 3 |
| 452 | 9311455 | 275 | 1121 | 19 | 2 | 3 |
| 453 | 9311456 | 307 | 1439 | 35 | 3 | 4 |
| 454 | 9311457 | 252 | 1216 | 25 | 1 | 4 |
| 455 | 9311458 | 214 | 1065 | 23 | 6 | 2 |
| 456 | 9311459 | 278 | 1183 | 23 | 7 | 5 |
| 457 | 9311460 | 265 | 1382 | 33 | 3 | 4 |
| 458 | 9311461 | 307 | 1195 | 19 | 5 | 3 |
| 459 | 9311462 | 263 | 1393 | 24 | 1 | 3 |
| 460 | 9311463 | 291 | 1620 | 39 | 9 | 2 |
| 461 | 9311464 | 243 | 1248 | 25 | 5 | 1 |
| 462 | 9311465 | 325 | 1973 | 32 | 4 | 2 |
| 463 | 9311466 | 266 | 1376 | 30 | 7 | 2 |
| 464 | 9311467 | 294 | 1562 | 24 | 4 | 1 |
| 465 | 9311468 | 258 | 1268 | 29 | 2 | 3 |
| 466 | 9311469 | 271 | 1211 | 21 | 5 | 4 |
| 467 | 9311470 | 266 | 1317 | 23 | 2 | 2 |
| 468 | 9311471 | 252 | 1306 | 18 | 1 | 2 |
| 469 | 9311472 | 338 | 1560 | 24 | 5 | 3 |
| 470 | 9311473 | 297 | 1214 | 29 | 1 | 3 |
| 471 | 9311474 | 295 | 1457 | 22 | 4 | 4 |
| 472 | 9311475 | 264 | 1655 | 31 | 2 | 2 |
| 473 | 9311476 | 421 | 2419 | 44 | 11 | 4 |
| 474 | 9311477 | 375 | 2688 | 53 | 4 | 3 |
| 475 | 9311478 | 267 | 1570 | 27 | 2 | 2 |
| 476 | 9311479 | 271 | 1492 | 20 | 10 | 1 |
| 477 | 9311480 | 269 | 1311 | 21 | 4 | 2 |
| 478 | 9311481 | 311 | 1580 | 31 | 2 | 2 |
| 479 | 9311482 | 307 | 1724 | 32 | 3 | 2 |
| 480 | 9311483 | 274 | 1229 | 23 | 8 | 0 |
| 481 | 9311484 | 239 | 1200 | 22 | 6 | 1 |
| 482 | 9311485 | 314 | 1963 | 35 | 3 | 3 |
| 483 | 9311486 | 259 | 1529 | 25 | 4 | 3 |
| 484 | 9311487 | 254 | 1506 | 22 | 5 | 1 |
| 485 | 9311488 | 434 | 2074 | 28 | 7 | 2 |
| 486 | 9311489 | 297 | 1716 | 30 | 9 | 3 |
| 487 | 9311490 | 284 | 1776 | 33 | 2 | 3 |
| 488 | 9311491 | 257 | 1489 | 20 | 5 | 3 |
| 489 | 9311492 | 230 | 1535 | 32 | 4 | 4 |
| 490 | 9311493 | 260 | 1470 | 33 | 6 | 2 |
| 491 | 9311494 | 293 | 1564 | 23 | 3 | 2 |
| 492 | 9311495 | 275 | 1593 | 30 | 5 | 5 |
| 493 | 9311496 | 393 | 2166 | 22 | 5 | 2 |
| 494 | 9311497 | 243 | 976 | 18 | 3 | 2 |
| 495 | 9311498 | 306 | 1754 | 36 | 6 | 4 |
| 496 | 9311499 | 227 | 1020 | 10 | 2 | 4 |
| 497 | 9311500 | 276 | 1741 | 20 | 6 | 4 |
| 498 | 9311501 | 318 | 1530 | 15 | 4 | 2 |
| 499 | 9311502 | 259 | 1401 | 19 | 4 | 3 |
| 500 | 9311503 | 329 | 1860 | 30 | 2 | 4 |
| 501 | 9311504 | 292 | 1764 | 23 | 6 | 1 |
| 502 | 9311505 | 241 | 1341 | 21 | 1 | 4 |
| 503 | 9311506 | 253 | 1156 | 12 | 4 | 1 |
| 504 | 9311507 | 339 | 1853 | 34 | 15 | 3 |
| 505 | 9311508 | 248 | 1238 | 21 | 8 | 4 |
| 506 | 9311509 | 334 | 2031 | 25 | 7 | 2 |
| 507 | 9311510 | 241 | 1482 | 19 | 8 | 3 |
| 508 | 9311511 | 259 | 1520 | 26 | 6 | 3 |
| 509 | 9311512 | 243 | 1181 | 26 | 4 | 5 |
| 510 | 9311513 | 295 | 1486 | 31 | 9 | 2 |
| 511 | 9311514 | 256 | 1185 | 22 | 10 | 3 |
| 512 | 9311515 | 292 | 1247 | 12 | 1 | 2 |
| 513 | 9311516 | 249 | 1582 | 18 | 11 | 2 |
| 514 | 9311517 | 388 | 1476 | 12 | 4 | 1 |
| 515 | 9311518 | 319 | 1954 | 33 | 3 | 4 |
| 516 | 9311519 | 293 | 1289 | 18 | 6 | 3 |
| 517 | 9311520 | 376 | 1986 | 28 | 8 | 4 |
| 518 | 9311521 | 296 | 1540 | 30 | 4 | 4 |
| 519 | 9311522 | 360 | 1968 | 40 | 3 | 1 |
| 520 | 9311523 | 262 | 1367 | 25 | 12 | 3 |
| 521 | 9311524 | 290 | 1301 | 25 | 5 | 3 |
| 522 | 9311525 | 316 | 1359 | 21 | 6 | 0 |
| 523 | 9311526 | 245 | 1400 | 14 | 3 | 2 |
| 524 | 9311527 | 240 | 871 | 22 | 1 | 2 |
| 525 | 9311528 | 246 | 1255 | 27 | 5 | 2 |
| 526 | 9311529 | 276 | 1455 | 23 | 4 | 3 |
| 527 | 9311530 | 271 | 1223 | 17 | 1 | 3 |
| 528 | 9311531 | 266 | 1274 | 17 | 3 | 1 |
| 529 | 9311532 | 276 | 1441 | 23 | 4 | 2 |
| 530 | 9311533 | 397 | 2771 | 40 | 10 | 2 |
| 531 | 9311534 | 389 | 1959 | 25 | 10 | 3 |
| 532 | 9311535 | 267 | 1320 | 21 | 3 | 2 |
| 533 | 9311536 | 236 | 1134 | 25 | 6 | 1 |
| 534 | 9311537 | 272 | 1233 | 36 | 2 | 4 |
| 535 | 9311538 | 305 | 1671 | 20 | 9 | 2 |
| 536 | 9311539 | 283 | 1478 | 28 | 4 | 4 |
| 537 | 9311540 | 355 | 1886 | 31 | 14 | 2 |
| 538 | 9311541 | 266 | 1399 | 29 | 6 | 3 |
| 539 | 9311542 | 275 | 1452 | 19 | 0 | 5 |
| 540 | 9311543 | 247 | 1186 | 30 | 8 | 2 |
| 541 | 9311544 | 227 | 870 | 14 | 5 | 1 |
| 542 | 9311545 | 275 | 1242 | 27 | 0 | 4 |
| 543 | 9311546 | 224 | 1051 | 17 | 6 | 2 |
| 544 | 9311547 | 224 | 941 | 15 | 2 | 3 |
| 545 | 9311548 | 303 | 1536 | 34 | 2 | 3 |
| 546 | 9311549 | 199 | 1106 | 26 | 5 | 1 |
| 547 | 9311550 | 326 | 1783 | 17 | 12 | 1 |
| 548 | 9311551 | 254 | 879 | 15 | 2 | 3 |
| 549 | 9311552 | 288 | 1366 | 16 | 6 | 3 |
| 550 | 9311553 | 254 | 1345 | 23 | 6 | 3 |
| 551 | 9311554 | 303 | 1278 | 21 | 5 | 2 |
| 552 | 9311555 | 247 | 1131 | 18 | 1 | 3 |
| 553 | 9311556 | 302 | 1649 | 25 | 3 | 3 |
| 554 | 9311557 | 235 | 1353 | 18 | 3 | 3 |
| 555 | 9311558 | 300 | 1847 | 31 | 8 | 3 |
| 556 | 9311559 | 267 | 1687 | 15 | 4 | 1 |
| 557 | 9311560 | 302 | 1506 | 22 | 7 | 4 |
| 558 | 9311561 | 319 | 1602 | 18 | 1 | 5 |
| 559 | 9311562 | 296 | 1533 | 18 | 2 | 2 |
| 560 | 9311563 | 231 | 1169 | 21 | 4 | 2 |
| 561 | 9311564 | 255 | 1311 | 22 | 15 | 3 |
| 562 | 9311565 | 231 | 1053 | 18 | 5 | 4 |
| 563 | 9311566 | 253 | 1099 | 33 | 1 | 5 |
| 564 | 9311567 | 267 | 1298 | 25 | 2 | 3 |
| 565 | 9311568 | 254 | 1150 | 19 | 9 | 2 |
| 566 | 9311569 | 279 | 1326 | 30 | 2 | 3 |
| 567 | 9311570 | 338 | 1950 | 28 | 5 | 2 |
| 568 | 9311571 | 266 | 1417 | 20 | 5 | 1 |
| 569 | 9311572 | 272 | 1255 | 16 | 0 | 2 |
| 570 | 9311573 | 266 | 1477 | 18 | 3 | 1 |
| 571 | 9311574 | 272 | 1387 | 30 | 6 | 4 |
| 572 | 9311575 | 248 | 916 | 16 | 7 | 2 |
| 573 | 9311576 | 315 | 1635 | 28 | 0 | 3 |
| 574 | 9311577 | 216 | 936 | 22 | 4 | 4 |
| 575 | 9311578 | 266 | 1595 | 27 | 4 | 2 |
| 576 | 9311579 | 294 | 1726 | 33 | 14 | 1 |
| 577 | 9311580 | 223 | 1020 | 17 | 6 | 1 |
| 578 | 9311581 | 266 | 1827 | 21 | 6 | 2 |
| 579 | 9311582 | 265 | 1507 | 24 | 10 | 2 |
| 580 | 9311583 | 231 | 1016 | 15 | 4 | 2 |
| 581 | 9311584 | 242 | 1066 | 24 | 3 | 2 |
| 582 | 9311585 | 343 | 2041 | 40 | 2 | 3 |
| 583 | 9311586 | 301 | 1990 | 34 | 5 | 1 |
| 584 | 9311587 | 299 | 1757 | 28 | 4 | 3 |
| 585 | 9311588 | 303 | 1712 | 25 | 8 | 3 |
| 586 | 9311589 | 265 | 1557 | 20 | 8 | 1 |
| 587 | 9311590 | 389 | 2257 | 31 | 0 | 4 |
| 588 | 9311591 | 251 | 1574 | 25 | 11 | 2 |
| 589 | 9311592 | 267 | 1416 | 26 | 3 | 2 |
| 590 | 9311593 | 311 | 1571 | 29 | 9 | 2 |
| 591 | 9311594 | 252 | 1218 | 21 | 9 | 1 |
| 592 | 9311595 | 273 | 1409 | 23 | 13 | 3 |
| 593 | 9311596 | 279 | 1765 | 38 | 0 | 2 |
| 594 | 9311597 | 245 | 1497 | 21 | 3 | 1 |
| 595 | 9311598 | 271 | 1490 | 22 | 6 | 0 |
| 596 | 9311599 | 240 | 1213 | 24 | 6 | 3 |
| 597 | 9311600 | 258 | 1624 | 27 | 3 | 1 |
| 598 | 9311601 | 281 | 1602 | 22 | 7 | 2 |
| 599 | 9311602 | 269 | 1285 | 19 | 3 | 2 |
| 600 | 9311603 | 274 | 1355 | 23 | 2 | 4 |
| 601 | 9311604 | 229 | 1172 | 19 | 5 | 4 |
| 602 | 9311605 | 281 | 1537 | 26 | 4 | 1 |
| 603 | 9311606 | 217 | 1128 | 18 | 1 | 2 |
| 604 | 9311607 | 298 | 1765 | 28 | 2 | 3 |
| 605 | 9311608 | 213 | 976 | 22 | 12 | 4 |
| 606 | 9311609 | 251 | 1462 | 22 | 0 | 1 |
| 607 | 9311610 | 295 | 1575 | 15 | 5 | 3 |
| 608 | 9311611 | 291 | 1891 | 10 | 10 | 2 |
| 609 | 9311612 | 285 | 1566 | 27 | 4 | 2 |
| 610 | 9311613 | 312 | 1975 | 21 | 5 | 2 |
| 611 | 9311614 | 301 | 1584 | 40 | 10 | 4 |
| 612 | 9311615 | 295 | 1694 | 36 | 7 | 2 |
| 613 | 9311616 | 292 | 1579 | 22 | 5 | 1 |
| 614 | 9311617 | 237 | 1029 | 15 | 4 | 1 |
| 615 | 9311618 | 256 | 1201 | 23 | 3 | 2 |
| 616 | 9311619 | 362 | 1938 | 29 | 4 | 2 |
| 617 | 9311620 | 349 | 1790 | 30 | 8 | 2 |
| 618 | 9311621 | 283 | 1472 | 19 | 3 | 2 |
| 619 | 9311622 | 292 | 1289 | 21 | 9 | 2 |
| 620 | 9311623 | 275 | 1623 | 24 | 5 | 3 |
| 621 | 9311624 | 297 | 1764 | 22 | 14 | 4 |
| 622 | 9311625 | 264 | 1245 | 14 | 10 | 0 |
| 623 | 9311626 | 253 | 1177 | 25 | 3 | 3 |
| 624 | 9311627 | 338 | 1543 | 25 | 5 | 1 |
| 625 | 9311628 | 274 | 1673 | 18 | 4 | 2 |
| 626 | 9311629 | 278 | 1406 | 26 | 3 | 3 |
| 627 | 9311630 | 260 | 1219 | 23 | 3 | 4 |
| 628 | 9311631 | 401 | 2378 | 29 | 7 | 2 |
| 629 | 9311632 | 306 | 1658 | 35 | 4 | 3 |
| 630 | 9311633 | 356 | 2288 | 25 | 8 | 1 |
| 631 | 9311634 | 266 | 1342 | 18 | 3 | 4 |
| 632 | 9311635 | 355 | 1884 | 24 | 5 | 3 |
| 633 | 9311636 | 235 | 688 | 7 | 1 | 2 |
| 634 | 9311637 | 317 | 1842 | 28 | 4 | 4 |
| 635 | 9311638 | 377 | 2002 | 24 | 12 | 3 |
| 636 | 9311639 | 289 | 1627 | 27 | 7 | 3 |
| 637 | 9311640 | 350 | 1645 | 39 | 16 | 5 |
| 638 | 9311641 | 299 | 1732 | 20 | 2 | 1 |
| 639 | 9311642 | 317 | 1506 | 34 | 5 | 3 |
| 640 | 9311643 | 246 | 1214 | 22 | 6 | 4 |
| 641 | 9311644 | 266 | 1511 | 19 | 4 | 0 |
| 642 | 9311645 | 269 | 1259 | 23 | 10 | 4 |
| 643 | 9311646 | 251 | 1034 | 27 | 4 | 4 |
| 644 | 9311647 | 276 | 1283 | 24 | 8 | 4 |
| 645 | 9311648 | 314 | 1684 | 14 | 16 | 1 |
| 646 | 9311649 | 289 | 1333 | 16 | 6 | 2 |
| 647 | 9311650 | 226 | 1243 | 16 | 17 | 2 |
| 648 | 9311651 | 272 | 1540 | 24 | 2 | 4 |
| 649 | 9311652 | 334 | 1350 | 16 | 2 | 2 |
| 650 | 9311653 | 368 | 1752 | 42 | 4 | 3 |
| 651 | 9311654 | 251 | 1059 | 27 | 7 | 2 |
| 652 | 9311655 | 295 | 1432 | 14 | 11 | 1 |
| 653 | 9311656 | 306 | 1556 | 21 | 2 | 2 |
| 654 | 9311657 | 283 | 1463 | 21 | 6 | 2 |
| 655 | 9311658 | 328 | 1582 | 29 | 6 | 3 |
| 656 | 9311659 | 278 | 1184 | 12 | 5 | 2 |
| 657 | 9311660 | 247 | 1354 | 25 | 3 | 4 |
| 658 | 9311661 | 264 | 1469 | 22 | 7 | 3 |
| 659 | 9311662 | 288 | 1425 | 31 | 3 | 3 |
| 660 | 9311663 | 307 | 1541 | 19 | 6 | 3 |
| 661 | 9311664 | 270 | 1405 | 32 | 8 | 3 |
| 662 | 9311665 | 333 | 1900 | 35 | 4 | 4 |
| 663 | 9311666 | 384 | 2191 | 14 | 4 | 2 |
| 664 | 9311667 | 266 | 1424 | 26 | 4 | 3 |
| 665 | 9311668 | 285 | 1271 | 25 | 5 | 4 |
| 666 | 9311669 | 349 | 1943 | 21 | 17 | 1 |
| 667 | 9311670 | 250 | 1194 | 31 | 3 | 6 |
| 668 | 9311671 | 242 | 1297 | 35 | 11 | 6 |
| 669 | 9311672 | 253 | 867 | 21 | 3 | 3 |
| 670 | 9311673 | 265 | 1119 | 22 | 5 | 4 |
| 671 | 9311674 | 326 | 2004 | 23 | 8 | 0 |
| 672 | 9311675 | 286 | 1347 | 20 | 7 | 1 |
| 673 | 9311676 | 283 | 1295 | 24 | 12 | 3 |
| 674 | 9311677 | 245 | 981 | 22 | 5 | 3 |
| 675 | 9311678 | 281 | 1328 | 31 | 1 | 5 |
| 676 | 9311679 | 219 | 912 | 18 | 9 | 1 |
| 677 | 9311680 | 359 | 1888 | 36 | 6 | 4 |
| 678 | 9311681 | 301 | 1655 | 36 | 7 | 4 |
| 679 | 9311682 | 411 | 1913 | 32 | 5 | 2 |
| 680 | 9311683 | 273 | 1521 | 28 | 3 | 2 |
| 681 | 9311684 | 231 | 1220 | 21 | 6 | 2 |
| 682 | 9311685 | 251 | 1192 | 10 | 2 | 1 |
| 683 | 9311686 | 300 | 1681 | 22 | 5 | 4 |
| 684 | 9311687 | 261 | 1318 | 23 | 3 | 2 |
| 685 | 9311688 | 280 | 1680 | 29 | 6 | 1 |
| 686 | 9311689 | 278 | 1418 | 18 | 8 | 2 |
| 687 | 9311690 | 247 | 1506 | 26 | 5 | 2 |
| 688 | 9311691 | 259 | 1225 | 31 | 8 | 3 |
| 689 | 9311692 | 262 | 1272 | 21 | 1 | 1 |
| 690 | 9311693 | 319 | 1605 | 31 | 7 | 0 |
| 691 | 9311694 | 274 | 1236 | 22 | 1 | 0 |
| 692 | 9311695 | 223 | 1110 | 24 | 3 | 2 |
| 693 | 9311696 | 292 | 1491 | 22 | 5 | 2 |
| 694 | 9311697 | 238 | 1385 | 30 | 6 | 4 |
| 695 | 9311698 | 275 | 1446 | 23 | 4 | 0 |
| 696 | 9311699 | 248 | 1582 | 19 | 6 | 3 |
| 697 | 9311700 | 314 | 1662 | 23 | 2 | 3 |
| 698 | 9311701 | 273 | 1578 | 26 | 3 | 1 |
| 699 | 9311702 | 292 | 1759 | 29 | 6 | 2 |
| 700 | 9311703 | 240 | 1184 | 19 | 4 | 3 |
| 701 | 9311704 | 293 | 1505 | 28 | 8 | 3 |
| 702 | 9311705 | 265 | 1685 | 29 | 2 | 3 |
| 703 | 9311706 | 299 | 1425 | 22 | 6 | 3 |
| 704 | 9311707 | 315 | 1955 | 26 | 8 | 2 |
| 705 | 9311708 | 243 | 1208 | 21 | 13 | 3 |
| 706 | 9311709 | 373 | 2300 | 40 | 4 | 1 |
| 707 | 9311710 | 287 | 1655 | 22 | 6 | 2 |
| 708 | 9311711 | 244 | 1378 | 13 | 3 | 2 |
| 709 | 9311712 | 277 | 1376 | 16 | 10 | 3 |
| 710 | 9311713 | 300 | 1409 | 22 | 7 | 1 |
| 711 | 9311714 | 426 | 3162 | 42 | 5 | 3 |
| 712 | 9311715 | 256 | 1482 | 15 | 7 | 2 |
| 713 | 9311716 | 267 | 1355 | 25 | 8 | 4 |
| 714 | 9311717 | 340 | 2036 | 36 | 9 | 3 |
| 715 | 9311718 | 237 | 1220 | 29 | 2 | 4 |
| 716 | 9311719 | 253 | 1349 | 25 | 8 | 3 |
| 717 | 9311720 | 353 | 2247 | 21 | 10 | 2 |
| 718 | 9311721 | 329 | 1827 | 32 | 18 | 2 |
| 719 | 9311722 | 262 | 1288 | 31 | 10 | 3 |
| 720 | 9311723 | 301 | 1608 | 22 | 4 | 2 |
| 721 | 9311724 | 348 | 1854 | 19 | 6 | 1 |
| 722 | 9311725 | 226 | 976 | 16 | 3 | 2 |
| 723 | 9311726 | 292 | 1668 | 37 | 15 | 4 |
| 724 | 9311727 | 287 | 1597 | 22 | 3 | 3 |
| 725 | 9311728 | 309 | 1548 | 22 | 5 | 2 |
| 726 | 9311729 | 303 | 1539 | 25 | 2 | 3 |
| 727 | 9311730 | 256 | 1477 | 24 | 7 | 3 |
| 728 | 9311731 | 367 | 2270 | 33 | 9 | 3 |
| 729 | 9311732 | 245 | 1058 | 14 | 3 | 3 |
| 730 | 9311733 | 269 | 1390 | 17 | 4 | 1 |
| 731 | 9311734 | 278 | 1275 | 35 | 4 | 5 |
| 732 | 9311735 | 293 | 1432 | 31 | 5 | 4 |
| 733 | 9311736 | 321 | 1597 | 37 | 8 | 6 |
| 734 | 9311737 | 267 | 993 | 13 | 5 | 3 |
| 735 | 9311738 | 357 | 2167 | 30 | 6 | 4 |
| 736 | 9311739 | 364 | 1847 | 46 | 1 | 6 |
| 737 | 9311740 | 324 | 1921 | 30 | 3 | 2 |
| 738 | 9311741 | 443 | 2880 | 24 | 7 | 2 |
| 739 | 9311742 | 330 | 1978 | 37 | 6 | 3 |
| 740 | 9311743 | 236 | 998 | 24 | 2 | 5 |
| 741 | 9311744 | 222 | 1034 | 23 | 7 | 4 |
| 742 | 9311745 | 297 | 1631 | 28 | 5 | 2 |
| 743 | 9311746 | 289 | 1276 | 16 | 6 | 4 |
| 744 | 9311747 | 267 | 1604 | 20 | 11 | 3 |
| 745 | 9311748 | 261 | 1202 | 14 | 8 | 3 |
| 746 | 9311749 | 243 | 1012 | 16 | 5 | 2 |
| 747 | 9311750 | 329 | 1715 | 20 | 11 | 4 |
| 748 | 9311751 | 272 | 1420 | 26 | 10 | 4 |
| 749 | 9311752 | 307 | 1487 | 26 | 1 | 3 |
| 750 | 9311753 | 299 | 1485 | 15 | 8 | 1 |
| 751 | 9311754 | 258 | 1259 | 18 | 7 | 3 |
| 752 | 9311755 | 315 | 1354 | 25 | 6 | 4 |
| 753 | 9311756 | 235 | 1257 | 20 | 2 | 2 |
| 754 | 9311757 | 215 | 840 | 17 | 0 | 3 |
| 755 | 9311758 | 304 | 1279 | 20 | 4 | 1 |
| 756 | 9311759 | 322 | 1866 | 27 | 9 | 2 |
| 757 | 9311760 | 286 | 1446 | 19 | 2 | 3 |
| 758 | 9311761 | 212 | 1135 | 15 | 4 | 4 |
| 759 | 9311762 | 262 | 1228 | 32 | 3 | 4 |
| 760 | 9311763 | 223 | 1141 | 16 | 2 | 3 |
| 761 | 9311764 | 239 | 1107 | 27 | 3 | 3 |
| 762 | 9311765 | 267 | 987 | 13 | 1 | 2 |
| 763 | 9311766 | 258 | 1214 | 28 | 5 | 3 |
| 764 | 9311767 | 346 | 1948 | 42 | 4 | 4 |
| 765 | 9311768 | 297 | 1489 | 17 | 4 | 2 |
| 766 | 9311769 | 336 | 1524 | 32 | 1 | 5 |
| 767 | 9311770 | 260 | 1191 | 25 | 6 | 3 |
| 768 | 9311771 | 273 | 1001 | 20 | 5 | 3 |
| 769 | 9311772 | 353 | 2012 | 38 | 2 | 2 |
| 770 | 9311773 | 493 | 2927 | 46 | 9 | 4 |
| 771 | 9311774 | 266 | 1375 | 23 | 1 | 2 |
| 772 | 9311775 | 267 | 1472 | 24 | 2 | 2 |
| 773 | 9311776 | 267 | 1097 | 21 | 6 | 2 |
| 774 | 9311777 | 265 | 1157 | 30 | 6 | 4 |
| 775 | 9311778 | 268 | 1523 | 26 | 2 | 3 |
| 776 | 9311779 | 270 | 1245 | 32 | 2 | 2 |
| 777 | 9311780 | 263 | 1403 | 26 | 0 | 1 |
| 778 | 9311781 | 244 | 1199 | 15 | 6 | 3 |
| 779 | 9311782 | 266 | 1110 | 17 | 0 | 2 |
| 780 | 9311783 | 410 | 2174 | 19 | 8 | 2 |
| 781 | 9311784 | 270 | 1399 | 28 | 2 | 5 |
| 782 | 9311785 | 273 | 1308 | 20 | 9 | 3 |
| 783 | 9311786 | 261 | 1061 | 19 | 4 | 4 |
| 784 | 9311787 | 267 | 1569 | 18 | 5 | 1 |
| 785 | 9311788 | 244 | 1265 | 37 | 4 | 3 |
| 786 | 9311789 | 353 | 2043 | 31 | 2 | 3 |
| 787 | 9311790 | 301 | 1677 | 22 | 9 | 0 |
| 788 | 9311791 | 251 | 1224 | 39 | 5 | 2 |
| 789 | 9311792 | 195 | 977 | 27 | 6 | 2 |
| 790 | 9311793 | 253 | 1309 | 20 | 3 | 2 |
| 791 | 9311794 | 265 | 1706 | 26 | 3 | 2 |
| 792 | 9311795 | 321 | 1746 | 26 | 3 | 2 |
| 793 | 9311796 | 259 | 1362 | 19 | 5 | 1 |
| 794 | 9311797 | 246 | 1461 | 15 | 11 | 3 |
| 795 | 9311798 | 241 | 1205 | 22 | 3 | 2 |
| 796 | 9311799 | 387 | 2523 | 43 | 11 | 3 |
| 797 | 9311800 | 292 | 1667 | 20 | 3 | 1 |
| 798 | 9311801 | 267 | 1357 | 23 | 9 | 2 |
| 799 | 9311802 | 276 | 1526 | 16 | 6 | 0 |
| 800 | 9311803 | 297 | 1800 | 25 | 2 | 1 |
| 801 | 9311804 | 247 | 1356 | 21 | 10 | 3 |
| 802 | 9311805 | 296 | 1705 | 26 | 2 | 2 |
| 803 | 9311806 | 235 | 1214 | 26 | 5 | 5 |
| 804 | 9311807 | 380 | 2123 | 42 | 16 | 2 |
| 805 | 9311808 | 278 | 1685 | 36 | 5 | 4 |
| 806 | 9311809 | 272 | 1507 | 28 | 1 | 4 |
| 807 | 9311810 | 297 | 1823 | 32 | 5 | 3 |
| 808 | 9311811 | 272 | 1132 | 17 | 6 | 1 |
| 809 | 9311812 | 260 | 1359 | 25 | 2 | 3 |
| 810 | 9311813 | 215 | 1119 | 19 | 5 | 1 |
| 811 | 9311814 | 282 | 1587 | 22 | 3 | 3 |
| 812 | 9311815 | 289 | 1450 | 32 | 9 | 5 |
| 813 | 9311816 | 354 | 1908 | 26 | 5 | 2 |
| 814 | 9311817 | 281 | 1354 | 19 | 9 | 2 |
| 815 | 9311818 | 285 | 1371 | 31 | 4 | 1 |
| 816 | 9311819 | 246 | 1244 | 22 | 9 | 1 |
| 817 | 9311820 | 271 | 1530 | 17 | 4 | 3 |
| 818 | 9311821 | 292 | 1475 | 24 | 4 | 2 |
| 819 | 9311822 | 242 | 894 | 21 | 6 | 1 |
| 820 | 9311823 | 380 | 2148 | 28 | 3 | 3 |
| 821 | 9311824 | 354 | 1738 | 25 | 10 | 0 |
| 822 | 9311825 | 291 | 1471 | 21 | 6 | 3 |
| 823 | 9311826 | 280 | 1518 | 27 | 11 | 1 |
| 824 | 9311827 | 352 | 2014 | 24 | 8 | 3 |
| 825 | 9311828 | 279 | 1033 | 17 | 6 | 3 |
| 826 | 9311829 | 310 | 1318 | 25 | 6 | 3 |
| 827 | 9311830 | 309 | 1685 | 34 | 4 | 3 |
| 828 | 9311831 | 274 | 1165 | 29 | 2 | 3 |
| 829 | 9311832 | 470 | 3207 | 55 | 6 | 2 |
| 830 | 9311833 | 249 | 1153 | 24 | 2 | 3 |
| 831 | 9311834 | 296 | 1411 | 20 | 10 | 4 |
| 832 | 9311835 | 303 | 1470 | 24 | 3 | 2 |
| 833 | 9311836 | 258 | 1565 | 19 | 1 | 0 |
| 834 | 9311837 | 279 | 1206 | 19 | 3 | 4 |
| 835 | 9311838 | 316 | 1458 | 22 | 7 | 5 |
| 836 | 9311839 | 296 | 1390 | 25 | 5 | 3 |
| 837 | 9311840 | 248 | 1236 | 20 | 1 | 2 |
| 838 | 9311841 | 232 | 1113 | 14 | 4 | 3 |
| 839 | 9311842 | 309 | 1484 | 24 | 5 | 3 |
| 840 | 9311843 | 257 | 1124 | 20 | 2 | 1 |
| 841 | 9311844 | 402 | 2291 | 52 | 0 | 3 |
| 842 | 9311845 | 295 | 1468 | 13 | 7 | 2 |
| 843 | 9311846 | 252 | 870 | 10 | 6 | 0 |
| 844 | 9311847 | 225 | 1103 | 12 | 1 | 2 |
| 845 | 9311848 | 351 | 2012 | 35 | 11 | 3 |
| 846 | 9311849 | 269 | 1303 | 21 | 4 | 2 |
| 847 | 9311850 | 298 | 1473 | 15 | 6 | 2 |
| 848 | 9311851 | 295 | 1528 | 27 | 7 | 4 |
| 849 | 9311852 | 266 | 1309 | 17 | 3 | 1 |
| 850 | 9311853 | 281 | 1151 | 15 | 5 | 3 |
| 851 | 9311854 | 289 | 1048 | 24 | 7 | 3 |
| 852 | 9311855 | 250 | 911 | 15 | 3 | 1 |
| 853 | 9311856 | 265 | 1048 | 16 | 4 | 1 |
| 854 | 9311857 | 240 | 1484 | 31 | 9 | 1 |
| 855 | 9311858 | 227 | 1106 | 25 | 8 | 5 |
| 856 | 9311859 | 288 | 1132 | 27 | 2 | 3 |
| 857 | 9311860 | 266 | 1234 | 30 | 3 | 2 |
| 858 | 9311861 | 350 | 1682 | 30 | 4 | 3 |
| 859 | 9311862 | 268 | 1390 | 23 | 5 | 3 |
| 860 | 9311863 | 342 | 1976 | 20 | 5 | 4 |
| 861 | 9311864 | 310 | 1685 | 30 | 20 | 3 |
| 862 | 9311865 | 307 | 1634 | 27 | 5 | 3 |
| 863 | 9311866 | 270 | 1285 | 24 | 5 | 2 |
| 864 | 9311867 | 286 | 1120 | 26 | 2 | 2 |
| 865 | 9311868 | 266 | 1394 | 24 | 2 | 2 |
| 866 | 9311869 | 326 | 1623 | 21 | 4 | 1 |
| 867 | 9311870 | 244 | 1138 | 26 | 4 | 5 |
| 868 | 9311871 | 266 | 1583 | 29 | 3 | 4 |
| 869 | 9311872 | 296 | 1601 | 18 | 5 | 2 |
| 870 | 9311873 | 262 | 1230 | 18 | 7 | 4 |
| 871 | 9311874 | 253 | 1234 | 21 | 1 | 0 |
| 872 | 9311875 | 277 | 1304 | 29 | 6 | 3 |
| 873 | 9311876 | 286 | 1410 | 21 | 3 | 3 |
| 874 | 9311877 | 286 | 1541 | 29 | 8 | 3 |
| 875 | 9311878 | 264 | 1235 | 24 | 4 | 6 |
| 876 | 9311879 | 296 | 1824 | 27 | 8 | 0 |
| 877 | 9311880 | 246 | 1216 | 20 | 7 | 4 |
| 878 | 9311881 | 300 | 1851 | 31 | 3 | 1 |
| 879 | 9311882 | 262 | 1287 | 25 | 3 | 3 |
| 880 | 9311883 | 294 | 1322 | 16 | 2 | 1 |
| 881 | 9311884 | 291 | 1621 | 25 | 8 | 2 |
| 882 | 9311885 | 267 | 1367 | 25 | 6 | 2 |
| 883 | 9311886 | 302 | 1616 | 27 | 2 | 3 |
| 884 | 9311887 | 322 | 1775 | 34 | 5 | 3 |
| 885 | 9311888 | 267 | 1331 | 24 | 3 | 2 |
| 886 | 9311889 | 269 | 1512 | 29 | 5 | 1 |
| 887 | 9311890 | 318 | 1831 | 33 | 5 | 2 |
| 888 | 9311891 | 276 | 1575 | 29 | 6 | 2 |
| 889 | 9311892 | 251 | 1387 | 27 | 3 | 4 |
| 890 | 9311893 | 240 | 1058 | 17 | 1 | 1 |
| 891 | 9311894 | 273 | 1426 | 25 | 6 | 3 |
| 892 | 9311895 | 249 | 1603 | 17 | 8 | 1 |
| 893 | 9311896 | 253 | 1598 | 31 | 6 | 4 |
| 894 | 9311897 | 330 | 1836 | 49 | 15 | 3 |
| 895 | 9311898 | 339 | 2020 | 35 | 3 | 3 |
| 896 | 9311899 | 265 | 1420 | 17 | 2 | 2 |
| 897 | 9311900 | 246 | 1254 | 15 | 9 | 3 |
| 898 | 9311901 | 259 | 1296 | 24 | 16 | 3 |
| 899 | 9311902 | 244 | 1536 | 36 | 4 | 5 |
| 900 | 9311903 | 246 | 1321 | 12 | 8 | 0 |
| 901 | 9311904 | 396 | 2597 | 31 | 8 | 4 |
| 902 | 9311905 | 280 | 1392 | 17 | 7 | 1 |
| 903 | 9311906 | 296 | 1908 | 29 | 3 | 2 |
| 904 | 9311907 | 202 | 1159 | 16 | 2 | 3 |
| 905 | 9311908 | 320 | 1635 | 24 | 4 | 3 |
| 906 | 9311909 | 291 | 1257 | 19 | 4 | 2 |
| 907 | 9311910 | 300 | 1621 | 32 | 5 | 5 |
| 908 | 9311911 | 268 | 1455 | 30 | 2 | 4 |
| 909 | 9311912 | 331 | 1991 | 36 | 6 | 3 |
| 910 | 9311913 | 266 | 1334 | 18 | 6 | 2 |
| 911 | 9311914 | 217 | 1036 | 21 | 8 | 2 |
| 912 | 9311915 | 244 | 1215 | 20 | 9 | 1 |
| 913 | 9311916 | 334 | 2012 | 23 | 5 | 3 |
| 914 | 9311917 | 226 | 1538 | 28 | 5 | 2 |
| 915 | 9311918 | 320 | 1913 | 24 | 5 | 2 |
| 916 | 9311919 | 254 | 1254 | 24 | 5 | 3 |
| 917 | 9311920 | 294 | 1612 | 29 | 4 | 2 |
| 918 | 9311921 | 297 | 1569 | 15 | 6 | 0 |
| 919 | 9311922 | 270 | 1350 | 32 | 3 | 2 |
| 920 | 9311923 | 253 | 1319 | 19 | 3 | 1 |
| 921 | 9311924 | 390 | 2320 | 30 | 13 | 4 |
| 922 | 9311925 | 281 | 1262 | 12 | 6 | 4 |
| 923 | 9311926 | 348 | 2061 | 31 | 6 | 2 |
| 924 | 9311927 | 364 | 2036 | 21 | 13 | 2 |
| 925 | 9311928 | 268 | 1673 | 23 | 9 | 3 |
| 926 | 9311929 | 427 | 2962 | 62 | 16 | 6 |
| 927 | 9311930 | 329 | 1997 | 26 | 5 | 3 |
| 928 | 9311931 | 309 | 1425 | 35 | 4 | 3 |
| 929 | 9311932 | 249 | 1063 | 17 | 6 | 2 |
| 930 | 9311933 | 223 | 1014 | 15 | 3 | 3 |
| 931 | 9311934 | 343 | 1986 | 37 | 4 | 3 |
| 932 | 9311935 | 255 | 1121 | 23 | 6 | 2 |
| 933 | 9311936 | 275 | 1340 | 31 | 2 | 4 |
| 934 | 9311937 | 330 | 1970 | 26 | 7 | 3 |
| 935 | 9311938 | 246 | 1154 | 22 | 4 | 2 |
| 936 | 9311939 | 286 | 1478 | 38 | 8 | 4 |
| 937 | 9311940 | 293 | 1504 | 12 | 12 | 1 |
| 938 | 9311941 | 289 | 1591 | 24 | 9 | 4 |
| 939 | 9311942 | 279 | 1438 | 24 | 11 | 1 |
| 940 | 9311943 | 357 | 2131 | 30 | 3 | 3 |
| 941 | 9311944 | 267 | 1157 | 20 | 4 | 2 |
| 942 | 9311945 | 278 | 1375 | 20 | 6 | 3 |
| 943 | 9311946 | 291 | 1283 | 27 | 5 | 4 |
| 944 | 9311947 | 295 | 1409 | 19 | 3 | 3 |
| 945 | 9311948 | 266 | 1315 | 26 | 4 | 3 |
| 946 | 9311949 | 272 | 1503 | 24 | 15 | 0 |
| 947 | 9311950 | 307 | 1297 | 36 | 5 | 4 |
| 948 | 9311951 | 285 | 1468 | 25 | 8 | 4 |
| 949 | 9311952 | 265 | 1178 | 31 | 4 | 4 |
| 950 | 9311953 | 383 | 1868 | 17 | 8 | 3 |
| 951 | 9311954 | 282 | 1266 | 26 | 4 | 3 |
| 952 | 9311955 | 287 | 1418 | 28 | 5 | 4 |
| 953 | 9311956 | 286 | 1377 | 16 | 8 | 4 |
| 954 | 9311957 | 212 | 844 | 16 | 4 | 3 |
| 955 | 9311958 | 285 | 1251 | 17 | 4 | 2 |
| 956 | 9311959 | 290 | 1623 | 20 | 10 | 3 |
| 957 | 9311960 | 288 | 1468 | 25 | 5 | 1 |
| 958 | 9311961 | 228 | 1009 | 18 | 2 | 3 |
| 959 | 9311962 | 313 | 1768 | 22 | 6 | 3 |
| 960 | 9311963 | 274 | 1323 | 32 | 7 | 4 |
| 961 | 9311964 | 236 | 944 | 18 | 4 | 4 |
| 962 | 9311965 | 252 | 1402 | 23 | 6 | 1 |
| 963 | 9311966 | 266 | 1455 | 29 | 8 | 1 |
| 964 | 9311967 | 267 | 1200 | 16 | 7 | 1 |
| 965 | 9311968 | 292 | 1505 | 23 | 7 | 2 |
| 966 | 9311969 | 300 | 1524 | 15 | 10 | 4 |
| 967 | 9311970 | 299 | 1549 | 21 | 2 | 3 |
| 968 | 9311971 | 250 | 1586 | 27 | 5 | 2 |
| 969 | 9311972 | 211 | 858 | 17 | 8 | 2 |
| 970 | 9311973 | 237 | 840 | 29 | 5 | 4 |
| 971 | 9311974 | 270 | 1192 | 21 | 2 | 3 |
| 972 | 9311975 | 272 | 1292 | 25 | 4 | 2 |
| 973 | 9311976 | 356 | 2004 | 38 | 9 | 3 |
| 974 | 9311977 | 271 | 1432 | 24 | 5 | 3 |
| 975 | 9311978 | 258 | 1278 | 28 | 3 | 4 |
| 976 | 9311979 | 261 | 1414 | 28 | 3 | 4 |
| 977 | 9311980 | 245 | 1372 | 20 | 5 | 3 |
| 978 | 9311981 | 279 | 1198 | 24 | 10 | 5 |
| 979 | 9311982 | 330 | 1691 | 31 | 1 | 4 |
| 980 | 9311983 | 231 | 1248 | 24 | 9 | 2 |
| 981 | 9311984 | 254 | 1029 | 20 | 0 | 3 |
| 982 | 9311985 | 277 | 1517 | 26 | 6 | 1 |
| 983 | 9311986 | 208 | 1029 | 21 | 2 | 5 |
| 984 | 9311987 | 276 | 1229 | 26 | 5 | 2 |
| 985 | 9311988 | 399 | 2095 | 35 | 8 | 3 |
| 986 | 9311989 | 217 | 845 | 17 | 2 | 4 |
| 987 | 9311990 | 256 | 1256 | 24 | 8 | 4 |
| 988 | 9311991 | 264 | 1204 | 29 | 6 | 2 |
| 989 | 9311992 | 234 | 899 | 8 | 1 | 1 |
| 990 | 9311993 | 383 | 1990 | 30 | 6 | 2 |
| 991 | 9311994 | 269 | 1129 | 24 | 7 | 2 |
| 992 | 9311995 | 253 | 1363 | 23 | 7 | 1 |
| 993 | 9311996 | 237 | 1210 | 25 | 3 | 5 |
| 994 | 9311997 | 189 | 1020 | 18 | 10 | 1 |
| 995 | 9311998 | 250 | 1237 | 23 | 10 | 3 |
| 996 | 9311999 | 235 | 1253 | 13 | 6 | 2 |
| 997 | 9312000 | 252 | 1180 | 20 | 3 | 0 |
| 998 | 9312001 | 252 | 1428 | 20 | 0 | 0 |
| 999 | 9312002 | 217 | 1020 | 13 | 7 | 1 |
| 1000 | 9312003 | 302 | 1332 | 28 | 12 | 3 |
| 1001 | 9312004 | 244 | 1112 | 20 | 2 | 3 |
| 1002 | 9312005 | 426 | 2849 | 38 | 8 | 1 |
| 1003 | 9312006 | 238 | 1236 | 23 | 7 | 3 |
| 1004 | 9312007 | 217 | 1132 | 19 | 5 | 2 |
| 1005 | 9312008 | 275 | 1644 | 38 | 8 | 2 |
| 1006 | 9312009 | 271 | 1472 | 24 | 3 | 3 |
| 1007 | 9312010 | 254 | 1449 | 21 | 3 | 2 |
| 1008 | 9312011 | 271 | 1179 | 29 | 9 | 4 |
| 1009 | 9312012 | 330 | 1921 | 24 | 0 | 2 |
| 1010 | 9312013 | 286 | 1829 | 33 | 4 | 2 |
| 1011 | 9312014 | 256 | 1320 | 22 | 4 | 2 |
| 1012 | 9312015 | 290 | 1782 | 28 | 5 | 2 |
| 1013 | 9312016 | 260 | 1341 | 26 | 8 | 2 |
| 1014 | 9312017 | 241 | 1059 | 15 | 5 | 1 |
| 1015 | 9312018 | 500 | 3549 | 49 | 15 | 2 |
| 1016 | 9312019 | 260 | 1100 | 18 | 5 | 2 |
| 1017 | 9312020 | 274 | 1322 | 30 | 11 | 4 |
| 1018 | 9312021 | 275 | 1434 | 33 | 12 | 3 |
| 1019 | 9312022 | 254 | 1088 | 16 | 5 | 3 |
| 1020 | 9312023 | 311 | 1813 | 18 | 6 | 2 |
| 1021 | 9312024 | 294 | 1610 | 18 | 1 | 2 |
| 1022 | 9312025 | 265 | 1459 | 16 | 5 | 2 |
| 1023 | 9312026 | 262 | 1380 | 15 | 2 | 3 |
| 1024 | 9312027 | 238 | 1480 | 22 | 8 | 2 |
| 1025 | 9312028 | 250 | 1495 | 24 | 4 | 1 |
| 1026 | 9312029 | 252 | 1221 | 21 | 13 | 2 |
| 1027 | 9312030 | 350 | 1973 | 30 | 16 | 4 |
| 1028 | 9312031 | 252 | 1536 | 17 | 12 | 3 |
| 1029 | 9312032 | 256 | 1409 | 30 | 11 | 3 |
| 1030 | 9312033 | 250 | 1122 | 16 | 3 | 3 |
| 1031 | 9312034 | 256 | 1680 | 18 | 6 | 2 |
| 1032 | 9312035 | 269 | 1715 | 30 | 3 | 2 |
| 1033 | 9312036 | 306 | 1503 | 26 | 8 | 2 |
| 1034 | 9312037 | 319 | 1451 | 26 | 3 | 4 |
| 1035 | 9312038 | 288 | 1571 | 23 | 0 | 3 |
| 1036 | 9312039 | 382 | 2218 | 40 | 2 | 1 |
| 1037 | 9312040 | 308 | 1379 | 25 | 12 | 3 |
| 1038 | 9312041 | 250 | 1119 | 18 | 6 | 3 |
| 1039 | 9312042 | 227 | 973 | 21 | 7 | 4 |
| 1040 | 9312043 | 292 | 1435 | 33 | 5 | 5 |
| 1041 | 9312044 | 278 | 915 | 19 | 4 | 1 |
| 1042 | 9312045 | 304 | 1622 | 36 | 8 | 4 |
| 1043 | 9312046 | 325 | 1918 | 28 | 5 | 2 |
| 1044 | 9312047 | 358 | 1919 | 49 | 1 | 3 |
| 1045 | 9312048 | 256 | 1213 | 31 | 9 | 4 |
| 1046 | 9312049 | 285 | 1285 | 21 | 2 | 5 |
| 1047 | 9312050 | 246 | 1012 | 14 | 7 | 3 |
| 1048 | 9312051 | 249 | 1089 | 21 | 5 | 3 |
| 1049 | 9312052 | 291 | 1546 | 39 | 6 | 5 |
| 1050 | 9312053 | 260 | 1351 | 26 | 1 | 3 |
| 1051 | 9312054 | 232 | 1255 | 13 | 3 | 3 |
| 1052 | 9312055 | 233 | 962 | 11 | 7 | 1 |
| 1053 | 9312056 | 267 | 1414 | 31 | 5 | 4 |
| 1054 | 9312057 | 245 | 1197 | 24 | 6 | 3 |
| 1055 | 9312058 | 248 | 1146 | 23 | 5 | 2 |
| 1056 | 9312059 | 334 | 1889 | 32 | 6 | 4 |
| 1057 | 9312060 | 340 | 1879 | 23 | 8 | 0 |
| 1058 | 9312061 | 294 | 1542 | 28 | 3 | 4 |
| 1059 | 9312062 | 230 | 1178 | 28 | 3 | 3 |
| 1060 | 9312063 | 308 | 1442 | 20 | 4 | 2 |
| 1061 | 9312064 | 338 | 2052 | 18 | 5 | 3 |
| 1062 | 9312065 | 282 | 1429 | 28 | 3 | 3 |
| 1063 | 9312066 | 253 | 1292 | 18 | 9 | 2 |
| 1064 | 9312067 | 259 | 1189 | 16 | 6 | 3 |
| 1065 | 9312068 | 269 | 1077 | 18 | 7 | 2 |
| 1066 | 9312069 | 272 | 1667 | 20 | 7 | 3 |
| 1067 | 9312070 | 331 | 1692 | 28 | 7 | 3 |
| 1068 | 9312071 | 290 | 1407 | 20 | 4 | 4 |
| 1069 | 9312072 | 243 | 1290 | 29 | 6 | 4 |
| 1070 | 9312073 | 264 | 1220 | 23 | 4 | 3 |
| 1071 | 9312074 | 299 | 1533 | 26 | 3 | 3 |
| 1072 | 9312075 | 230 | 1132 | 25 | 9 | 5 |
| 1073 | 9312076 | 252 | 1374 | 39 | 4 | 5 |
| 1074 | 9312077 | 247 | 1569 | 15 | 5 | 1 |
| 1075 | 9312078 | 254 | 1176 | 30 | 3 | 2 |
| 1076 | 9312079 | 362 | 2068 | 24 | 1 | 1 |
| 1077 | 9312080 | 225 | 923 | 8 | 5 | 4 |
| 1078 | 9312081 | 267 | 1427 | 25 | 4 | 4 |
| 1079 | 9312082 | 302 | 1465 | 14 | 9 | 2 |
| 1080 | 9312083 | 251 | 1554 | 32 | 1 | 2 |
| 1081 | 9312084 | 280 | 1476 | 23 | 4 | 2 |
| 1082 | 9312085 | 266 | 1670 | 31 | 3 | 2 |
| 1083 | 9312086 | 314 | 1774 | 33 | 4 | 0 |
| 1084 | 9312087 | 255 | 1505 | 29 | 4 | 5 |
| 1085 | 9312088 | 251 | 1177 | 29 | 2 | 3 |
| 1086 | 9312089 | 301 | 1366 | 35 | 12 | 4 |
| 1087 | 9312090 | 279 | 1371 | 30 | 4 | 3 |
| 1088 | 9312091 | 275 | 1356 | 13 | 13 | 1 |
| 1089 | 9312092 | 257 | 1202 | 25 | 7 | 2 |
| 1090 | 9312093 | 387 | 1998 | 36 | 5 | 2 |
| 1091 | 9312094 | 357 | 2082 | 40 | 6 | 3 |
| 1092 | 9312095 | 280 | 1291 | 11 | 5 | 2 |
| 1093 | 9312096 | 257 | 1204 | 20 | 13 | 0 |
| 1094 | 9312097 | 230 | 1154 | 19 | 9 | 3 |
| 1095 | 9312098 | 315 | 1627 | 36 | 3 | 4 |
| 1096 | 9312099 | 303 | 1481 | 26 | 6 | 2 |
| 1097 | 9312100 | 256 | 1203 | 20 | 6 | 4 |
| 1098 | 9312101 | 256 | 1411 | 18 | 2 | 1 |
| 1099 | 9312102 | 239 | 1057 | 22 | 7 | 4 |
| 1100 | 9312103 | 367 | 2254 | 34 | 11 | 0 |
| 1101 | 9312104 | 298 | 1695 | 31 | 9 | 1 |
| 1102 | 9312105 | 242 | 1229 | 20 | 7 | 2 |
| 1103 | 9312106 | 249 | 1389 | 22 | 4 | 2 |
| 1104 | 9312107 | 281 | 1637 | 26 | 3 | 2 |
| 1105 | 9312108 | 259 | 1273 | 19 | 8 | 2 |
| 1106 | 9312109 | 243 | 1128 | 20 | 1 | 1 |
| 1107 | 9312110 | 280 | 1656 | 38 | 7 | 2 |
| 1108 | 9312111 | 287 | 1842 | 32 | 4 | 1 |
| 1109 | 9312112 | 246 | 1280 | 25 | 6 | 3 |
| 1110 | 9312113 | 377 | 2425 | 37 | 4 | 2 |
| 1111 | 9312114 | 257 | 1482 | 24 | 7 | 3 |
| 1112 | 9312115 | 275 | 1541 | 28 | 1 | 3 |
| 1113 | 9312116 | 314 | 2062 | 34 | 11 | 2 |
| 1114 | 9312117 | 238 | 1327 | 24 | 6 | 3 |
| 1115 | 9312118 | 274 | 1232 | 29 | 9 | 4 |
| 1116 | 9312119 | 300 | 1508 | 35 | 7 | 4 |
| 1117 | 9312120 | 296 | 1624 | 30 | 4 | 3 |
| 1118 | 9312121 | 255 | 1281 | 20 | 12 | 2 |
| 1119 | 9312122 | 249 | 1333 | 26 | 2 | 4 |
| 1120 | 9312123 | 305 | 1901 | 21 | 7 | 3 |
| 1121 | 9312124 | 275 | 1535 | 21 | 5 | 1 |
| 1122 | 9312125 | 250 | 1613 | 26 | 6 | 1 |
| 1123 | 9312126 | 242 | 1269 | 27 | 5 | 3 |
| 1124 | 9312127 | 297 | 1805 | 22 | 14 | 2 |
| 1125 | 9312128 | 300 | 1526 | 29 | 1 | 4 |
| 1126 | 9312129 | 374 | 2307 | 41 | 8 | 3 |
| 1127 | 9312130 | 262 | 1339 | 19 | 9 | 2 |
| 1128 | 9312131 | 288 | 1542 | 18 | 6 | 0 |
| 1129 | 9312132 | 320 | 1980 | 26 | 7 | 2 |
| 1130 | 9312133 | 334 | 2021 | 32 | 14 | 1 |
| 1131 | 9312134 | 228 | 1233 | 18 | 5 | 3 |
| 1132 | 9312135 | 249 | 1269 | 25 | 3 | 3 |
| 1133 | 9312136 | 251 | 1425 | 17 | 6 | 2 |
| 1134 | 9312137 | 259 | 1383 | 23 | 6 | 1 |
| 1135 | 9312138 | 344 | 2275 | 35 | 7 | 3 |
| 1136 | 9312139 | 272 | 1375 | 12 | 1 | 1 |
| 1137 | 9312140 | 240 | 1149 | 20 | 8 | 3 |
| 1138 | 9312141 | 287 | 1271 | 14 | 4 | 1 |
| 1139 | 9312142 | 280 | 1379 | 23 | 8 | 2 |
| 1140 | 9312143 | 283 | 1502 | 28 | 6 | 4 |
| 1141 | 9312144 | 292 | 1304 | 22 | 5 | 0 |
| 1142 | 9312145 | 251 | 1243 | 27 | 6 | 4 |
| 1143 | 9312146 | 313 | 1512 | 27 | 4 | 3 |
| 1144 | 9312147 | 345 | 1580 | 26 | 8 | 2 |
| 1145 | 9312148 | 253 | 1149 | 8 | 7 | 3 |
| 1146 | 9312149 | 235 | 1125 | 17 | 5 | 1 |
| 1147 | 9312150 | 263 | 1068 | 25 | 3 | 3 |
| 1148 | 9312151 | 306 | 1668 | 12 | 18 | 3 |
| 1149 | 9312152 | 340 | 1892 | 21 | 10 | 2 |
| 1150 | 9312153 | 292 | 1372 | 15 | 2 | 3 |
| 1151 | 9312154 | 333 | 1954 | 19 | 11 | 2 |
| 1152 | 9312155 | 292 | 1236 | 20 | 3 | 4 |
| 1153 | 9312156 | 188 | 827 | 8 | 4 | 1 |
| 1154 | 9312157 | 296 | 1549 | 27 | 7 | 5 |
| 1155 | 9312158 | 339 | 1869 | 34 | 7 | 2 |
| 1156 | 9312159 | 379 | 2553 | 26 | 17 | 0 |
| 1157 | 9312160 | 335 | 1861 | 25 | 7 | 3 |
| 1158 | 9312161 | 265 | 1504 | 26 | 2 | 1 |
| 1159 | 9312162 | 283 | 1335 | 35 | 1 | 4 |
| 1160 | 9312163 | 271 | 1278 | 17 | 5 | 1 |
| 1161 | 9312164 | 305 | 1665 | 30 | 5 | 3 |
| 1162 | 9312165 | 254 | 1286 | 18 | 13 | 3 |
| 1163 | 9312166 | 234 | 1274 | 25 | 7 | 3 |
| 1164 | 9312167 | 253 | 1366 | 10 | 2 | 3 |
| 1165 | 9312168 | 296 | 1262 | 23 | 9 | 3 |
| 1166 | 9312169 | 276 | 1276 | 22 | 9 | 5 |
| 1167 | 9312170 | 262 | 1553 | 30 | 7 | 3 |
| 1168 | 9312171 | 272 | 1287 | 21 | 5 | 5 |
| 1169 | 9312172 | 253 | 1174 | 29 | 8 | 2 |
| 1170 | 9312173 | 256 | 1356 | 18 | 7 | 4 |
| 1171 | 9312174 | 275 | 1275 | 26 | 7 | 5 |
| 1172 | 9312175 | 287 | 1405 | 17 | 5 | 2 |
| 1173 | 9312176 | 284 | 1672 | 37 | 1 | 2 |
| 1174 | 9312177 | 241 | 1149 | 23 | 10 | 3 |
| 1175 | 9312178 | 264 | 1409 | 16 | 1 | 3 |
| 1176 | 9312179 | 297 | 1669 | 36 | 8 | 4 |
| 1177 | 9312180 | 313 | 2029 | 29 | 9 | 3 |
| 1178 | 9312181 | 343 | 1938 | 32 | 8 | 3 |
| 1179 | 9312182 | 249 | 1349 | 31 | 12 | 2 |
| 1180 | 9312183 | 271 | 1395 | 24 | 6 | 3 |
| 1181 | 9312184 | 326 | 1802 | 26 | 6 | 3 |
| 1182 | 9312185 | 243 | 1363 | 23 | 5 | 3 |
| 1183 | 9312186 | 468 | 3271 | 37 | 4 | 3 |
| 1184 | 9312187 | 244 | 1060 | 25 | 5 | 1 |
| 1185 | 9312188 | 292 | 1822 | 22 | 3 | 1 |
| 1186 | 9312189 | 392 | 2136 | 31 | 10 | 3 |
| 1187 | 9312190 | 264 | 1312 | 34 | 6 | 5 |
| 1188 | 9312191 | 243 | 1173 | 20 | 1 | 2 |
| 1189 | 9312192 | 244 | 1278 | 22 | 3 | 4 |
| 1190 | 9312193 | 275 | 1110 | 25 | 6 | 1 |
| 1191 | 9312194 | 317 | 1516 | 24 | 7 | 2 |
| 1192 | 9312195 | 242 | 929 | 12 | 5 | 3 |
| 1193 | 9312196 | 262 | 1026 | 26 | 1 | 4 |
| 1194 | 9312197 | 273 | 1112 | 20 | 3 | 5 |
| 1195 | 9312198 | 253 | 1141 | 19 | 3 | 3 |
| 1196 | 9312199 | 244 | 1102 | 22 | 5 | 3 |
| 1197 | 9312200 | 289 | 1599 | 38 | 10 | 3 |
| 1198 | 9312201 | 276 | 1298 | 19 | 6 | 2 |
| 1199 | 9312202 | 285 | 1380 | 35 | 4 | 4 |
| 1200 | 9312203 | 313 | 1083 | 16 | 6 | 2 |
| 1201 | 9312204 | 247 | 1257 | 15 | 2 | 1 |
| 1202 | 9312205 | 222 | 1248 | 21 | 5 | 3 |
| 1203 | 9312206 | 254 | 1130 | 21 | 11 | 2 |
| 1204 | 9312207 | 216 | 978 | 16 | 3 | 3 |
| 1205 | 9312208 | 312 | 1890 | 27 | 5 | 2 |
| 1206 | 9312209 | 307 | 1527 | 15 | 3 | 2 |
| 1207 | 9312210 | 305 | 2056 | 27 | 5 | 1 |
| 1208 | 9312211 | 275 | 1552 | 27 | 4 | 2 |
| 1209 | 9312212 | 251 | 1370 | 23 | 5 | 2 |
| 1210 | 9312213 | 296 | 1673 | 30 | 3 | 3 |
| 1211 | 9312214 | 281 | 1792 | 24 | 6 | 1 |
| 1212 | 9312215 | 286 | 1753 | 23 | 4 | 2 |
| 1213 | 9312216 | 224 | 982 | 17 | 2 | 2 |
| 1214 | 9312217 | 265 | 1217 | 34 | 5 | 3 |
| 1215 | 9312218 | 280 | 1735 | 24 | 6 | 2 |
| 1216 | 9312219 | 275 | 1574 | 31 | 3 | 3 |
| 1217 | 9312220 | 273 | 1696 | 21 | 5 | 2 |
| 1218 | 9312221 | 334 | 1763 | 29 | 1 | 1 |
| 1219 | 9312222 | 252 | 1552 | 26 | 8 | 3 |
| 1220 | 9312223 | 246 | 919 | 15 | 12 | 3 |
| 1221 | 9312224 | 301 | 1768 | 19 | 2 | 2 |
| 1222 | 9312225 | 305 | 1413 | 31 | 5 | 3 |
| 1223 | 9312226 | 268 | 1003 | 16 | 6 | 2 |
| 1224 | 9312227 | 302 | 1943 | 22 | 1 | 2 |
| 1225 | 9312228 | 317 | 1737 | 29 | 6 | 3 |
| 1226 | 9312229 | 313 | 1678 | 16 | 10 | 3 |
| 1227 | 9312230 | 262 | 1374 | 25 | 4 | 3 |
| 1228 | 9312231 | 249 | 1097 | 20 | 3 | 2 |
| 1229 | 9312232 | 256 | 1087 | 24 | 2 | 1 |
| 1230 | 9312233 | 216 | 1349 | 22 | 9 | 2 |
| 1231 | 9312234 | 350 | 2260 | 37 | 6 | 3 |
| 1232 | 9312235 | 246 | 1180 | 14 | 3 | 1 |
| 1233 | 9312236 | 221 | 1258 | 15 | 5 | 1 |
| 1234 | 9312237 | 337 | 2125 | 35 | 14 | 3 |
| 1235 | 9312238 | 231 | 1155 | 26 | 4 | 3 |
| 1236 | 9312239 | 269 | 1397 | 31 | 9 | 4 |
| 1237 | 9312240 | 262 | 1382 | 11 | 8 | 2 |
| 1238 | 9312241 | 315 | 1892 | 29 | 10 | 2 |
| 1239 | 9312242 | 247 | 1379 | 22 | 6 | 2 |
| 1240 | 9312243 | 270 | 1237 | 21 | 0 | 2 |
| 1241 | 9312244 | 273 | 1343 | 21 | 5 | 2 |
| 1242 | 9312245 | 310 | 1612 | 19 | 5 | 2 |
| 1243 | 9312246 | 356 | 2010 | 23 | 12 | 1 |
| 1244 | 9312247 | 255 | 1255 | 11 | 2 | 3 |
| 1245 | 9312248 | 254 | 1198 | 13 | 2 | 3 |
| 1246 | 9312249 | 312 | 1641 | 23 | 2 | 3 |
| 1247 | 9312250 | 246 | 1033 | 23 | 5 | 2 |
| 1248 | 9312251 | 331 | 1992 | 34 | 6 | 3 |
| 1249 | 9312252 | 361 | 1847 | 22 | 8 | 2 |
| 1250 | 9312253 | 276 | 1221 | 21 | 3 | 2 |
| 1251 | 9312254 | 301 | 1520 | 32 | 10 | 2 |
| 1252 | 9312255 | 234 | 949 | 18 | 7 | 2 |
| 1253 | 9312256 | 301 | 1552 | 30 | 3 | 4 |
| 1254 | 9312257 | 283 | 1253 | 21 | 6 | 3 |
| 1255 | 9312258 | 274 | 1569 | 19 | 13 | 2 |
| 1256 | 9312259 | 217 | 988 | 19 | 5 | 2 |
| 1257 | 9312260 | 215 | 999 | 21 | 5 | 4 |
| 1258 | 9312261 | 206 | 996 | 13 | 4 | 3 |
| 1259 | 9312262 | 251 | 1270 | 17 | 12 | 2 |
| 1260 | 9312263 | 266 | 1375 | 29 | 2 | 2 |
| 1261 | 9312264 | 261 | 1582 | 18 | 9 | 2 |
| 1262 | 9312265 | 236 | 1227 | 24 | 7 | 2 |
| 1263 | 9312266 | 275 | 1190 | 23 | 7 | 4 |
| 1264 | 9312267 | 330 | 1664 | 42 | 4 | 4 |
| 1265 | 9312268 | 227 | 986 | 11 | 1 | 2 |
| 1266 | 9312269 | 255 | 1209 | 18 | 5 | 3 |
| 1267 | 9312270 | 267 | 1205 | 9 | 6 | 1 |
| 1268 | 9312271 | 290 | 1418 | 11 | 12 | 3 |
| 1269 | 9312272 | 302 | 1574 | 25 | 7 | 2 |
| 1270 | 9312273 | 252 | 1272 | 13 | 14 | 1 |
| 1271 | 9312274 | 338 | 2062 | 35 | 5 | 4 |
| 1272 | 9312275 | 328 | 1491 | 17 | 7 | 2 |
| 1273 | 9312276 | 248 | 1076 | 18 | 2 | 5 |
| 1274 | 9312277 | 395 | 2516 | 41 | 4 | 2 |
| 1275 | 9312278 | 236 | 1131 | 30 | 4 | 6 |
| 1276 | 9312279 | 315 | 1816 | 24 | 8 | 2 |
| 1277 | 9312280 | 305 | 1625 | 16 | 9 | 3 |
| 1278 | 9312281 | 266 | 1290 | 21 | 4 | 2 |
| 1279 | 9312282 | 344 | 1836 | 23 | 13 | 2 |
| 1280 | 9312283 | 313 | 1438 | 38 | 5 | 3 |
| 1281 | 9312284 | 206 | 766 | 7 | 3 | 2 |
| 1282 | 9312285 | 258 | 1318 | 25 | 1 | 2 |
| 1283 | 9312286 | 268 | 1177 | 19 | 6 | 5 |
| 1284 | 9312287 | 264 | 1225 | 10 | 6 | 4 |
| 1285 | 9312288 | 344 | 1479 | 16 | 7 | 3 |
| 1286 | 9312289 | 195 | 959 | 23 | 3 | 5 |
| 1287 | 9312290 | 287 | 1677 | 30 | 3 | 3 |
| 1288 | 9312291 | 266 | 1476 | 27 | 4 | 4 |
| 1289 | 9312292 | 297 | 1380 | 35 | 11 | 5 |
| 1290 | 9312293 | 308 | 1796 | 36 | 7 | 4 |
| 1291 | 9312294 | 314 | 1476 | 35 | 1 | 0 |
| 1292 | 9312295 | 271 | 1567 | 24 | 9 | 2 |
| 1293 | 9312296 | 246 | 970 | 21 | 6 | 3 |
| 1294 | 9312297 | 267 | 1363 | 26 | 1 | 3 |
| 1295 | 9312298 | 238 | 1098 | 20 | 3 | 1 |
| 1296 | 9312299 | 266 | 1141 | 18 | 8 | 3 |
| 1297 | 9312300 | 384 | 2256 | 41 | 9 | 2 |
| 1298 | 9312301 | 234 | 1143 | 30 | 2 | 4 |
| 1299 | 9312302 | 254 | 1254 | 18 | 1 | 3 |
| 1300 | 9312303 | 283 | 1668 | 28 | 7 | 1 |
| 1301 | 9312304 | 344 | 1813 | 22 | 8 | 1 |
| 1302 | 9312305 | 297 | 1714 | 23 | 8 | 1 |
| 1303 | 9312306 | 230 | 1125 | 20 | 3 | 3 |
| 1304 | 9312307 | 248 | 1335 | 28 | 10 | 4 |
| 1305 | 9312308 | 317 | 1978 | 32 | 3 | 3 |
| 1306 | 9312309 | 266 | 1753 | 22 | 11 | 2 |
| 1307 | 9312310 | 283 | 1614 | 41 | 4 | 4 |
| 1308 | 9312311 | 500 | 3072 | 37 | 3 | 3 |
| 1309 | 9312312 | 267 | 1634 | 14 | 4 | 1 |
| 1310 | 9312313 | 255 | 1390 | 28 | 3 | 4 |
| 1311 | 9312314 | 237 | 1242 | 25 | 5 | 2 |
| 1312 | 9312315 | 290 | 1337 | 25 | 6 | 1 |
| 1313 | 9312316 | 297 | 1564 | 23 | 2 | 1 |
| 1314 | 9312317 | 305 | 1618 | 25 | 9 | 2 |
| 1315 | 9312318 | 276 | 1355 | 18 | 8 | 1 |
| 1316 | 9312319 | 307 | 1526 | 27 | 4 | 1 |
| 1317 | 9312320 | 317 | 1583 | 36 | 12 | 2 |
| 1318 | 9312321 | 356 | 2088 | 33 | 4 | 2 |
| 1319 | 9312322 | 294 | 1664 | 27 | 9 | 1 |
| 1320 | 9312323 | 344 | 2011 | 32 | 3 | 1 |
| 1321 | 9312324 | 224 | 950 | 9 | 9 | 1 |
| 1322 | 9312325 | 274 | 1575 | 26 | 12 | 4 |
| 1323 | 9312326 | 299 | 1458 | 31 | 5 | 1 |
| 1324 | 9312327 | 232 | 1160 | 18 | 3 | 2 |
| 1325 | 9312328 | 295 | 1607 | 37 | 4 | 4 |
| 1326 | 9312329 | 258 | 1345 | 25 | 8 | 3 |
| 1327 | 9312330 | 263 | 1535 | 29 | 6 | 2 |
| 1328 | 9312331 | 316 | 2033 | 35 | 13 | 1 |
| 1329 | 9312332 | 329 | 1931 | 35 | 7 | 4 |
| 1330 | 9312333 | 283 | 1340 | 24 | 4 | 2 |
| 1331 | 9312334 | 334 | 1856 | 9 | 5 | 2 |
| 1332 | 9312335 | 310 | 1726 | 17 | 7 | 2 |
| 1333 | 9312336 | 305 | 1706 | 33 | 3 | 2 |
| 1334 | 9312337 | 224 | 1103 | 15 | 1 | 2 |
| 1335 | 9312338 | 266 | 1551 | 20 | 6 | 1 |
| 1336 | 9312339 | 291 | 1544 | 19 | 9 | 2 |
| 1337 | 9312340 | 335 | 2299 | 35 | 7 | 3 |
| 1338 | 9312341 | 307 | 1938 | 39 | 9 | 3 |
| 1339 | 9312342 | 264 | 1680 | 30 | 6 | 3 |
| 1340 | 9312343 | 245 | 1417 | 22 | 6 | 1 |
| 1341 | 9312344 | 267 | 1564 | 26 | 8 | 4 |
| 1342 | 9312345 | 226 | 1284 | 21 | 4 | 2 |
| 1343 | 9312346 | 357 | 2363 | 44 | 13 | 3 |
| 1344 | 9312347 | 214 | 862 | 16 | 6 | 4 |
| 1345 | 9312348 | 353 | 1704 | 40 | 4 | 4 |
| 1346 | 9312349 | 325 | 1526 | 24 | 3 | 3 |
| 1347 | 9312350 | 290 | 1427 | 12 | 6 | 2 |
| 1348 | 9312351 | 241 | 1140 | 15 | 7 | 4 |
| 1349 | 9312352 | 268 | 1411 | 31 | 9 | 3 |
| 1350 | 9312353 | 348 | 1706 | 33 | 11 | 2 |
| 1351 | 9312354 | 277 | 1203 | 13 | 6 | 0 |
| 1352 | 9312355 | 320 | 1425 | 18 | 11 | 1 |
| 1353 | 9312356 | 327 | 1668 | 47 | 7 | 4 |
| 1354 | 9312357 | 265 | 1454 | 19 | 6 | 2 |
| 1355 | 9312358 | 254 | 1123 | 20 | 4 | 3 |
| 1356 | 9312359 | 303 | 1328 | 27 | 9 | 2 |
| 1357 | 9312360 | 368 | 1880 | 50 | 5 | 5 |
| 1358 | 9312361 | 253 | 1034 | 21 | 5 | 3 |
| 1359 | 9312362 | 364 | 2348 | 13 | 8 | 2 |
| 1360 | 9312363 | 262 | 1259 | 20 | 2 | 3 |
| 1361 | 9312364 | 246 | 1226 | 22 | 4 | 4 |
| 1362 | 9312365 | 284 | 1083 | 12 | 6 | 2 |
| 1363 | 9312366 | 267 | 1434 | 24 | 10 | 4 |
| 1364 | 9312367 | 261 | 1323 | 23 | 3 | 2 |
| 1365 | 9312368 | 279 | 1455 | 17 | 3 | 0 |
| 1366 | 9312369 | 294 | 1370 | 26 | 6 | 3 |
| 1367 | 9312370 | 260 | 1117 | 16 | 5 | 4 |
| 1368 | 9312371 | 280 | 1380 | 20 | 5 | 3 |
| 1369 | 9312372 | 327 | 1556 | 29 | 5 | 2 |
| 1370 | 9312373 | 379 | 1884 | 35 | 7 | 5 |
| 1371 | 9312374 | 339 | 1642 | 33 | 19 | 3 |
| 1372 | 9312375 | 301 | 1324 | 32 | 6 | 2 |
| 1373 | 9312376 | 294 | 1598 | 30 | 8 | 3 |
| 1374 | 9312377 | 319 | 1744 | 26 | 6 | 2 |
| 1375 | 9312378 | 225 | 1155 | 25 | 4 | 4 |
| 1376 | 9312379 | 333 | 1459 | 25 | 2 | 5 |
| 1377 | 9312380 | 310 | 1701 | 27 | 3 | 1 |
| 1378 | 9312381 | 242 | 856 | 28 | 9 | 5 |
| 1379 | 9312382 | 333 | 1675 | 29 | 6 | 2 |
| 1380 | 9312383 | 295 | 1249 | 21 | 2 | 2 |
| 1381 | 9312384 | 195 | 926 | 14 | 1 | 2 |
| 1382 | 9312385 | 308 | 1818 | 36 | 6 | 3 |
| 1383 | 9312386 | 347 | 1902 | 25 | 0 | 3 |
| 1384 | 9312387 | 220 | 1184 | 4 | 4 | 1 |
| 1385 | 9312388 | 273 | 1501 | 25 | 5 | 3 |
| 1386 | 9312389 | 256 | 1330 | 31 | 1 | 2 |
| 1387 | 9312390 | 240 | 1095 | 19 | 4 | 1 |
| 1388 | 9312391 | 303 | 1448 | 32 | 8 | 3 |
| 1389 | 9312392 | 243 | 1129 | 21 | 3 | 3 |
| 1390 | 9312393 | 266 | 1035 | 15 | 2 | 2 |
| 1391 | 9312394 | 310 | 1454 | 38 | 2 | 4 |
| 1392 | 9312395 | 267 | 1371 | 30 | 3 | 2 |
| 1393 | 9312396 | 300 | 1589 | 34 | 10 | 2 |
| 1394 | 9312397 | 267 | 1368 | 20 | 8 | 2 |
| 1395 | 9312398 | 371 | 1531 | 17 | 2 | 4 |
| 1396 | 9312399 | 262 | 1239 | 31 | 12 | 4 |
| 1397 | 9312400 | 327 | 1912 | 43 | 3 | 4 |
| 1398 | 9312401 | 302 | 1491 | 30 | 0 | 2 |
| 1399 | 9312402 | 273 | 1869 | 29 | 8 | 2 |
| 1400 | 9312403 | 278 | 1695 | 25 | 6 | 3 |
| 1401 | 9312404 | 337 | 1760 | 35 | 8 | 2 |
| 1402 | 9312405 | 277 | 1499 | 24 | 4 | 4 |
| 1403 | 9312406 | 358 | 1991 | 34 | 11 | 2 |
| 1404 | 9312407 | 246 | 1270 | 16 | 4 | 1 |
| 1405 | 9312408 | 258 | 1065 | 16 | 1 | 2 |
| 1406 | 9312409 | 280 | 1651 | 27 | 8 | 4 |
| 1407 | 9312410 | 231 | 1366 | 27 | 6 | 3 |
| 1408 | 9312411 | 240 | 1109 | 18 | 6 | 2 |
| 1409 | 9312412 | 230 | 1088 | 24 | 6 | 4 |
| 1410 | 9312413 | 315 | 1619 | 30 | 3 | 2 |
| 1411 | 9312414 | 267 | 1543 | 32 | 1 | 2 |
| 1412 | 9312415 | 275 | 1521 | 26 | 6 | 3 |
| 1413 | 9312416 | 266 | 1580 | 22 | 9 | 2 |
| 1414 | 9312417 | 257 | 1455 | 24 | 5 | 0 |
| 1415 | 9312418 | 314 | 1869 | 41 | 4 | 3 |
| 1416 | 9312419 | 268 | 1296 | 26 | 5 | 2 |
| 1417 | 9312420 | 198 | 1192 | 14 | 7 | 1 |
| 1418 | 9312421 | 258 | 1566 | 23 | 3 | 1 |
| 1419 | 9312422 | 278 | 1485 | 16 | 2 | 2 |
| 1420 | 9312423 | 204 | 993 | 8 | 4 | 1 |
| 1421 | 9312424 | 323 | 1916 | 29 | 5 | 1 |
| 1422 | 9312425 | 320 | 1838 | 36 | 21 | 3 |
| 1423 | 9312426 | 338 | 1873 | 25 | 7 | 2 |
| 1424 | 9312427 | 246 | 1264 | 24 | 2 | 2 |
| 1425 | 9312428 | 229 | 1184 | 16 | 8 | 1 |
| 1426 | 9312429 | 238 | 1330 | 15 | 5 | 2 |
| 1427 | 9312430 | 249 | 1404 | 24 | 1 | 2 |
| 1428 | 9312431 | 258 | 1439 | 28 | 4 | 4 |
| 1429 | 9312432 | 242 | 1124 | 22 | 5 | 1 |
| 1430 | 9312433 | 312 | 1791 | 37 | 4 | 4 |
| 1431 | 9312434 | 220 | 1259 | 18 | 4 | 3 |
| 1432 | 9312435 | 255 | 1306 | 30 | 3 | 2 |
| 1433 | 9312436 | 314 | 1759 | 30 | 8 | 2 |
| 1434 | 9312437 | 248 | 1033 | 14 | 8 | 2 |
| 1435 | 9312438 | 231 | 870 | 11 | 11 | 2 |
| 1436 | 9312439 | 295 | 1562 | 23 | 9 | 4 |
| 1437 | 9312440 | 350 | 2124 | 32 | 4 | 2 |
| 1438 | 9312441 | 244 | 1203 | 9 | 2 | 3 |
| 1439 | 9312442 | 294 | 1633 | 30 | 4 | 4 |
| 1440 | 9312443 | 230 | 1272 | 19 | 3 | 3 |
| 1441 | 9312444 | 270 | 1492 | 22 | 8 | 2 |
| 1442 | 9312445 | 266 | 1492 | 21 | 7 | 2 |
| 1443 | 9312446 | 247 | 1157 | 18 | 7 | 1 |
| 1444 | 9312447 | 312 | 1939 | 24 | 9 | 2 |
| 1445 | 9312448 | 371 | 2501 | 25 | 15 | 2 |
| 1446 | 9312449 | 207 | 1356 | 19 | 6 | 2 |
| 1447 | 9312450 | 186 | 886 | 11 | 1 | 2 |
| 1448 | 9312451 | 257 | 1136 | 29 | 3 | 6 |
| 1449 | 9312452 | 348 | 1782 | 48 | 3 | 3 |
| 1450 | 9312453 | 267 | 1292 | 12 | 14 | 2 |
| 1451 | 9312454 | 376 | 2131 | 31 | 8 | 1 |
| 1452 | 9312455 | 228 | 948 | 18 | 4 | 2 |
| 1453 | 9312456 | 277 | 1615 | 24 | 2 | 2 |
| 1454 | 9312457 | 315 | 2000 | 14 | 12 | 0 |
| 1455 | 9312458 | 261 | 1217 | 24 | 9 | 2 |
| 1456 | 9312459 | 300 | 1397 | 19 | 5 | 3 |
| 1457 | 9312460 | 268 | 1238 | 11 | 7 | 1 |
| 1458 | 9312461 | 266 | 1225 | 22 | 7 | 3 |
| 1459 | 9312462 | 250 | 1245 | 25 | 3 | 1 |
| 1460 | 9312463 | 315 | 1600 | 31 | 4 | 2 |
| 1461 | 9312464 | 281 | 1208 | 19 | 1 | 2 |
| 1462 | 9312465 | 267 | 1261 | 31 | 4 | 4 |
| 1463 | 9312466 | 238 | 1321 | 21 | 4 | 0 |
| 1464 | 9312467 | 247 | 1344 | 18 | 2 | 4 |
| 1465 | 9312468 | 266 | 1379 | 23 | 7 | 3 |
| 1466 | 9312469 | 226 | 1197 | 14 | 7 | 2 |
| 1467 | 9312470 | 348 | 1828 | 38 | 6 | 3 |
| 1468 | 9312471 | 340 | 1784 | 30 | 12 | 3 |
| 1469 | 9312472 | 236 | 962 | 19 | 6 | 2 |
| 1470 | 9312473 | 225 | 936 | 15 | 2 | 3 |
| 1471 | 9312474 | 316 | 1873 | 35 | 10 | 1 |
| 1472 | 9312475 | 275 | 1507 | 26 | 6 | 1 |
| 1473 | 9312476 | 283 | 1246 | 19 | 6 | 3 |
| 1474 | 9312477 | 294 | 1675 | 27 | 14 | 3 |
| 1475 | 9312478 | 306 | 1616 | 46 | 6 | 5 |
| 1476 | 9312479 | 289 | 1321 | 21 | 10 | 2 |
| 1477 | 9312480 | 262 | 1416 | 10 | 4 | 2 |
| 1478 | 9312481 | 289 | 1304 | 30 | 5 | 4 |
| 1479 | 9312482 | 266 | 1198 | 22 | 6 | 3 |
| 1480 | 9312483 | 286 | 1421 | 26 | 13 | 2 |
| 1481 | 9312484 | 259 | 1467 | 32 | 2 | 4 |
| 1482 | 9312485 | 233 | 1189 | 23 | 12 | 4 |
| 1483 | 9312486 | 276 | 1270 | 23 | 10 | 2 |
| 1484 | 9312487 | 321 | 1350 | 25 | 2 | 4 |
| 1485 | 9312488 | 324 | 1796 | 26 | 1 | 1 |
| 1486 | 9312489 | 244 | 1200 | 24 | 17 | 4 |
| 1487 | 9312490 | 326 | 1281 | 24 | 5 | 5 |
| 1488 | 9312491 | 218 | 1053 | 11 | 1 | 3 |
| 1489 | 9312492 | 321 | 1742 | 23 | 3 | 3 |
| 1490 | 9312493 | 346 | 2099 | 31 | 4 | 2 |
| 1491 | 9312494 | 337 | 1866 | 23 | 5 | 4 |
| 1492 | 9312495 | 239 | 845 | 9 | 2 | 3 |
| 1493 | 9312496 | 282 | 1481 | 24 | 7 | 1 |
| 1494 | 9312497 | 258 | 1277 | 31 | 8 | 6 |
| 1495 | 9312498 | 253 | 1366 | 27 | 11 | 4 |
| 1496 | 9312499 | 304 | 1526 | 31 | 12 | 2 |
| 1497 | 9312500 | 267 | 1244 | 18 | 4 | 2 |
| 1498 | 9312501 | 229 | 1132 | 24 | 4 | 3 |
| 1499 | 9312502 | 260 | 1290 | 31 | 7 | 4 |
| 1500 | 9312503 | 255 | 1076 | 23 | 3 | 3 |
| 1501 | 9312504 | 248 | 1094 | 23 | 10 | 4 |
| 1502 | 9312505 | 269 | 1487 | 30 | 2 | 3 |
| 1503 | 9312506 | 232 | 1351 | 21 | 10 | 3 |
| 1504 | 9312507 | 266 | 1175 | 16 | 6 | 4 |
| 1505 | 9312508 | 292 | 1564 | 25 | 9 | 2 |
| 1506 | 9312509 | 257 | 1437 | 28 | 3 | 2 |
| 1507 | 9312510 | 372 | 2154 | 39 | 3 | 2 |
| 1508 | 9312511 | 246 | 1069 | 20 | 6 | 2 |
| 1509 | 9312512 | 219 | 1108 | 21 | 2 | 2 |
| 1510 | 9312513 | 261 | 1453 | 19 | 7 | 1 |
| 1511 | 9312514 | 263 | 1331 | 22 | 4 | 2 |
| 1512 | 9312515 | 333 | 1962 | 38 | 10 | 2 |
| 1513 | 9312516 | 267 | 1514 | 20 | 5 | 1 |
| 1514 | 9312517 | 298 | 1858 | 21 | 4 | 2 |
| 1515 | 9312518 | 243 | 1233 | 18 | 4 | 3 |
| 1516 | 9312519 | 250 | 1283 | 17 | 4 | 1 |
| 1517 | 9312520 | 244 | 1441 | 37 | 10 | 2 |
| 1518 | 9312521 | 344 | 1752 | 35 | 8 | 2 |
| 1519 | 9312522 | 319 | 1863 | 36 | 9 | 4 |
| 1520 | 9312523 | 278 | 1505 | 18 | 9 | 2 |
| 1521 | 9312524 | 247 | 1558 | 17 | 8 | 2 |
| 1522 | 9312525 | 240 | 1363 | 20 | 4 | 2 |
| 1523 | 9312526 | 245 | 1377 | 28 | 3 | 4 |
| 1524 | 9312527 | 256 | 1262 | 13 | 5 | 0 |
| 1525 | 9312528 | 244 | 1123 | 26 | 7 | 4 |
| 1526 | 9312529 | 380 | 2431 | 41 | 10 | 0 |
| 1527 | 9312530 | 270 | 1452 | 25 | 3 | 1 |
| 1528 | 9312531 | 300 | 1320 | 23 | 10 | 4 |
| 1529 | 9312532 | 261 | 1713 | 31 | 2 | 3 |
| 1530 | 9312533 | 285 | 1534 | 24 | 4 | 3 |
| 1531 | 9312534 | 219 | 1155 | 23 | 5 | 2 |
| 1532 | 9312535 | 323 | 1992 | 40 | 6 | 3 |
| 1533 | 9312536 | 282 | 1681 | 34 | 8 | 2 |
| 1534 | 9312537 | 351 | 2543 | 38 | 1 | 4 |
| 1535 | 9312538 | 327 | 1771 | 19 | 9 | 4 |
| 1536 | 9312539 | 319 | 1368 | 19 | 3 | 3 |
| 1537 | 9312540 | 295 | 1410 | 25 | 8 | 3 |
| 1538 | 9312541 | 284 | 1478 | 22 | 3 | 2 |
| 1539 | 9312542 | 282 | 1660 | 18 | 4 | 2 |
| 1540 | 9312543 | 334 | 1871 | 43 | 8 | 4 |
| 1541 | 9312544 | 289 | 1669 | 38 | 3 | 2 |
| 1542 | 9312545 | 312 | 1438 | 14 | 6 | 2 |
| 1543 | 9312546 | 271 | 1617 | 27 | 3 | 3 |
| 1544 | 9312547 | 256 | 1401 | 19 | 9 | 2 |
| 1545 | 9312548 | 244 | 1276 | 9 | 7 | 2 |
| 1546 | 9312549 | 296 | 1775 | 23 | 4 | 1 |
| 1547 | 9312550 | 269 | 1271 | 16 | 5 | 2 |
| 1548 | 9312551 | 266 | 1383 | 32 | 5 | 5 |
| 1549 | 9312552 | 258 | 1192 | 29 | 10 | 3 |
| 1550 | 9312553 | 308 | 1856 | 17 | 9 | 3 |
| 1551 | 9312554 | 279 | 1609 | 28 | 10 | 1 |
| 1552 | 9312555 | 292 | 1475 | 28 | 6 | 1 |
| 1553 | 9312556 | 286 | 1621 | 37 | 6 | 4 |
| 1554 | 9312557 | 267 | 1113 | 26 | 10 | 4 |
| 1555 | 9312558 | 236 | 1119 | 20 | 5 | 3 |
| 1556 | 9312559 | 218 | 1073 | 16 | 3 | 2 |
| 1557 | 9312560 | 246 | 1000 | 21 | 9 | 3 |
| 1558 | 9312561 | 290 | 1485 | 29 | 6 | 4 |
| 1559 | 9312562 | 287 | 1243 | 27 | 1 | 4 |
| 1560 | 9312563 | 291 | 1270 | 13 | 6 | 1 |
| 1561 | 9312564 | 249 | 1190 | 28 | 9 | 5 |
| 1562 | 9312565 | 272 | 1446 | 25 | 4 | 1 |
| 1563 | 9312566 | 239 | 1063 | 23 | 4 | 3 |
| 1564 | 9312567 | 347 | 2196 | 37 | 9 | 3 |
| 1565 | 9312568 | 261 | 1546 | 33 | 4 | 2 |
| 1566 | 9312569 | 227 | 1130 | 12 | 6 | 4 |
| 1567 | 9312570 | 308 | 1454 | 45 | 9 | 5 |
| 1568 | 9312571 | 260 | 1267 | 28 | 0 | 4 |
| 1569 | 9312572 | 297 | 1632 | 39 | 4 | 4 |
| 1570 | 9312573 | 290 | 1279 | 17 | 10 | 3 |
| 1571 | 9312574 | 285 | 1330 | 24 | 8 | 1 |
| 1572 | 9312575 | 313 | 1796 | 34 | 5 | 3 |
| 1573 | 9312576 | 317 | 1500 | 26 | 6 | 2 |
| 1574 | 9312577 | 323 | 2026 | 39 | 12 | 1 |
| 1575 | 9312578 | 259 | 1256 | 17 | 12 | 0 |
| 1576 | 9312579 | 257 | 1137 | 20 | 6 | 3 |
| 1577 | 9312580 | 300 | 1621 | 21 | 4 | 3 |
| 1578 | 9312581 | 267 | 1172 | 16 | 6 | 1 |
| 1579 | 9312582 | 266 | 1298 | 15 | 3 | 3 |
| 1580 | 9312583 | 267 | 1122 | 26 | 5 | 1 |
| 1581 | 9312584 | 299 | 1639 | 34 | 5 | 2 |
| 1582 | 9312585 | 247 | 1000 | 15 | 3 | 3 |
| 1583 | 9312586 | 232 | 1212 | 11 | 5 | 2 |
| 1584 | 9312587 | 278 | 1586 | 24 | 4 | 1 |
| 1585 | 9312588 | 335 | 1777 | 36 | 12 | 5 |
| 1586 | 9312589 | 334 | 1662 | 28 | 8 | 5 |
| 1587 | 9312590 | 394 | 1541 | 26 | 8 | 4 |
| 1588 | 9312591 | 340 | 1842 | 26 | 6 | 2 |
| 1589 | 9312592 | 295 | 1637 | 20 | 3 | 1 |
| 1590 | 9312593 | 266 | 907 | 17 | 6 | 3 |
| 1591 | 9312594 | 268 | 1015 | 19 | 2 | 5 |
| 1592 | 9312595 | 223 | 988 | 27 | 6 | 4 |
| 1593 | 9312596 | 272 | 1123 | 10 | 11 | 3 |
| 1594 | 9312597 | 312 | 1240 | 27 | 2 | 4 |
| 1595 | 9312598 | 334 | 1942 | 22 | 2 | 1 |
| 1596 | 9312599 | 401 | 2485 | 45 | 8 | 2 |
| 1597 | 9312600 | 214 | 997 | 16 | 6 | 1 |
| 1598 | 9312601 | 267 | 1534 | 16 | 13 | 3 |
| 1599 | 9312602 | 367 | 1698 | 29 | 2 | 4 |
| 1600 | 9312603 | 266 | 1535 | 27 | 4 | 2 |
| 1601 | 9312604 | 247 | 1213 | 27 | 14 | 2 |
| 1602 | 9312605 | 268 | 1617 | 33 | 9 | 0 |
| 1603 | 9312606 | 215 | 1066 | 20 | 1 | 4 |
| 1604 | 9312607 | 266 | 1725 | 26 | 4 | 1 |
| 1605 | 9312608 | 276 | 1225 | 23 | 10 | 4 |
| 1606 | 9312609 | 352 | 1626 | 17 | 10 | 3 |
| 1607 | 9312610 | 454 | 2429 | 38 | 4 | 3 |
| 1608 | 9312611 | 266 | 1123 | 21 | 5 | 2 |
| 1609 | 9312612 | 302 | 1514 | 19 | 3 | 1 |
| 1610 | 9312613 | 233 | 1106 | 31 | 10 | 2 |
| 1611 | 9312614 | 336 | 1899 | 43 | 11 | 3 |
| 1612 | 9312615 | 244 | 1303 | 21 | 5 | 2 |
| 1613 | 9312616 | 259 | 1562 | 20 | 3 | 1 |
| 1614 | 9312617 | 254 | 1195 | 29 | 4 | 3 |
| 1615 | 9312618 | 271 | 1024 | 20 | 8 | 3 |
| 1616 | 9312619 | 276 | 1316 | 20 | 5 | 2 |
| 1617 | 9312620 | 283 | 1474 | 24 | 7 | 3 |
| 1618 | 9312621 | 352 | 2185 | 38 | 2 | 2 |
| 1619 | 9312622 | 351 | 2173 | 37 | 7 | 3 |
| 1620 | 9312623 | 240 | 1427 | 22 | 10 | 1 |
| 1621 | 9312624 | 279 | 1389 | 21 | 3 | 2 |
| 1622 | 9312625 | 250 | 1093 | 25 | 4 | 3 |
| 1623 | 9312626 | 248 | 1329 | 26 | 6 | 2 |
| 1624 | 9312627 | 282 | 1489 | 16 | 2 | 1 |
| 1625 | 9312628 | 277 | 1574 | 19 | 8 | 1 |
| 1626 | 9312629 | 248 | 1334 | 22 | 6 | 2 |
| 1627 | 9312630 | 271 | 1324 | 18 | 7 | 1 |
| 1628 | 9312631 | 290 | 1487 | 25 | 5 | 2 |
| 1629 | 9312632 | 328 | 1645 | 20 | 4 | 1 |
| 1630 | 9312633 | 334 | 2123 | 29 | 10 | 2 |
| 1631 | 9312634 | 383 | 2474 | 41 | 10 | 1 |
| 1632 | 9312635 | 288 | 1688 | 25 | 6 | 1 |
| 1633 | 9312636 | 245 | 1228 | 16 | 2 | 3 |
| 1634 | 9312637 | 277 | 1657 | 32 | 6 | 2 |
| 1635 | 9312638 | 346 | 2183 | 42 | 7 | 3 |
| 1636 | 9312639 | 336 | 1821 | 28 | 2 | 2 |
| 1637 | 9312640 | 395 | 2339 | 39 | 10 | 4 |
| 1638 | 9312641 | 306 | 1824 | 23 | 4 | 3 |
| 1639 | 9312642 | 275 | 1574 | 23 | 8 | 1 |
| 1640 | 9312643 | 354 | 2118 | 31 | 6 | 2 |
| 1641 | 9312644 | 349 | 1241 | 21 | 1 | 4 |
| 1642 | 9312645 | 255 | 1547 | 35 | 7 | 3 |
| 1643 | 9312646 | 331 | 1940 | 20 | 6 | 2 |
| 1644 | 9312647 | 237 | 1301 | 22 | 1 | 2 |
| 1645 | 9312648 | 335 | 1991 | 28 | 2 | 4 |
| 1646 | 9312649 | 240 | 1519 | 22 | 3 | 1 |
| 1647 | 9312650 | 268 | 1577 | 17 | 9 | 3 |
| 1648 | 9312651 | 243 | 1418 | 20 | 7 | 2 |
| 1649 | 9312652 | 252 | 898 | 19 | 10 | 3 |
| 1650 | 9312653 | 299 | 1596 | 21 | 7 | 2 |
| 1651 | 9312654 | 228 | 800 | 20 | 7 | 3 |
| 1652 | 9312655 | 284 | 1392 | 21 | 2 | 0 |
| 1653 | 9312656 | 332 | 2098 | 31 | 6 | 1 |
| 1654 | 9312657 | 237 | 1014 | 12 | 6 | 3 |
| 1655 | 9312658 | 306 | 1748 | 29 | 11 | 2 |
| 1656 | 9312659 | 255 | 1332 | 22 | 4 | 4 |
| 1657 | 9312660 | 232 | 950 | 13 | 6 | 2 |
| 1658 | 9312661 | 273 | 1414 | 19 | 2 | 2 |
| 1659 | 9312662 | 312 | 1754 | 35 | 3 | 3 |
| 1660 | 9312663 | 269 | 1273 | 13 | 2 | 2 |
| 1661 | 9312664 | 277 | 1387 | 22 | 11 | 2 |
| 1662 | 9312665 | 251 | 1089 | 17 | 7 | 4 |
| 1663 | 9312666 | 277 | 1267 | 22 | 4 | 3 |
| 1664 | 9312667 | 339 | 1867 | 27 | 2 | 3 |
| 1665 | 9312668 | 203 | 738 | 17 | 5 | 2 |
| 1666 | 9312669 | 296 | 1666 | 24 | 6 | 5 |
| 1667 | 9312670 | 497 | 3430 | 32 | 4 | 3 |
| 1668 | 9312671 | 236 | 1263 | 25 | 3 | 4 |
| 1669 | 9312672 | 259 | 1332 | 9 | 6 | 2 |
| 1670 | 9312673 | 320 | 1658 | 25 | 21 | 2 |
| 1671 | 9312674 | 277 | 1241 | 34 | 8 | 4 |
| 1672 | 9312675 | 308 | 1653 | 25 | 6 | 3 |
| 1673 | 9312676 | 324 | 1626 | 24 | 7 | 2 |
| 1674 | 9312677 | 232 | 1118 | 25 | 7 | 2 |
| 1675 | 9312678 | 276 | 1479 | 17 | 8 | 2 |
| 1676 | 9312679 | 322 | 1772 | 13 | 6 | 1 |
| 1677 | 9312680 | 266 | 1250 | 24 | 3 | 3 |
| 1678 | 9312681 | 315 | 1562 | 33 | 5 | 3 |
| 1679 | 9312682 | 278 | 1062 | 17 | 5 | 4 |
| 1680 | 9312683 | 266 | 1655 | 24 | 3 | 2 |
| 1681 | 9312684 | 358 | 1985 | 28 | 7 | 1 |
| 1682 | 9312685 | 301 | 1437 | 22 | 5 | 2 |
| 1683 | 9312686 | 262 | 1096 | 18 | 5 | 4 |
| 1684 | 9312687 | 379 | 2078 | 36 | 7 | 3 |
| 1685 | 9312688 | 310 | 1640 | 15 | 4 | 2 |
| 1686 | 9312689 | 242 | 1062 | 23 | 7 | 4 |
| 1687 | 9312690 | 219 | 872 | 15 | 5 | 3 |
| 1688 | 9312691 | 269 | 1431 | 23 | 5 | 4 |
| 1689 | 9312692 | 246 | 1187 | 23 | 2 | 4 |
| 1690 | 9312693 | 269 | 1383 | 23 | 6 | 3 |
| 1691 | 9312694 | 342 | 1752 | 29 | 3 | 1 |
| 1692 | 9312695 | 283 | 1425 | 32 | 10 | 1 |
| 1693 | 9312696 | 304 | 1268 | 14 | 6 | 3 |
| 1694 | 9312697 | 335 | 1865 | 24 | 12 | 3 |
| 1695 | 9312698 | 467 | 2536 | 47 | 13 | 4 |
| 1696 | 9312699 | 297 | 1357 | 34 | 3 | 3 |
| 1697 | 9312700 | 257 | 1040 | 15 | 1 | 4 |
| 1698 | 9312701 | 267 | 1410 | 21 | 7 | 4 |
| 1699 | 9312702 | 277 | 1329 | 26 | 6 | 2 |
| 1700 | 9312703 | 260 | 1338 | 16 | 4 | 4 |
| 1701 | 9312704 | 303 | 1168 | 33 | 6 | 3 |
| 1702 | 9312705 | 259 | 1487 | 13 | 3 | 1 |
| 1703 | 9312706 | 299 | 1681 | 32 | 1 | 2 |
| 1704 | 9312707 | 262 | 1047 | 18 | 4 | 3 |
| 1705 | 9312708 | 237 | 1128 | 23 | 6 | 4 |
| 1706 | 9312709 | 290 | 1509 | 28 | 1 | 2 |
| 1707 | 9312710 | 280 | 1231 | 33 | 6 | 5 |
| 1708 | 9312711 | 226 | 1051 | 23 | 2 | 3 |
| 1709 | 9312712 | 338 | 1886 | 39 | 8 | 4 |
| 1710 | 9312713 | 302 | 1311 | 16 | 5 | 2 |
| 1711 | 9312714 | 314 | 1417 | 31 | 3 | 4 |
| 1712 | 9312715 | 365 | 2486 | 42 | 8 | 4 |
| 1713 | 9312716 | 252 | 904 | 19 | 0 | 5 |
| 1714 | 9312717 | 233 | 1046 | 23 | 5 | 2 |
| 1715 | 9312718 | 257 | 1165 | 20 | 5 | 2 |
| 1716 | 9312719 | 334 | 1726 | 23 | 6 | 2 |
| 1717 | 9312720 | 312 | 1501 | 30 | 6 | 3 |
| 1718 | 9312721 | 262 | 1432 | 28 | 4 | 4 |
| 1719 | 9312722 | 241 | 1089 | 23 | 8 | 2 |
| 1720 | 9312723 | 298 | 1765 | 24 | 4 | 0 |
| 1721 | 9312724 | 223 | 1067 | 20 | 0 | 2 |
| 1722 | 9312725 | 222 | 1183 | 18 | 10 | 2 |
| 1723 | 9312726 | 267 | 1645 | 24 | 5 | 1 |
| 1724 | 9312727 | 281 | 1716 | 25 | 8 | 2 |
| 1725 | 9312728 | 257 | 1586 | 21 | 6 | 2 |
| 1726 | 9312729 | 211 | 1150 | 24 | 6 | 2 |
| 1727 | 9312730 | 287 | 1773 | 32 | 2 | 2 |
| 1728 | 9312731 | 269 | 1439 | 26 | 6 | 3 |
| 1729 | 9312732 | 257 | 1286 | 12 | 3 | 3 |
| 1730 | 9312733 | 290 | 1824 | 33 | 6 | 4 |
| 1731 | 9312734 | 342 | 1860 | 17 | 10 | 2 |
| 1732 | 9312735 | 411 | 2837 | 43 | 17 | 3 |
| 1733 | 9312736 | 265 | 1168 | 25 | 3 | 4 |
| 1734 | 9312737 | 209 | 1096 | 12 | 2 | 2 |
| 1735 | 9312738 | 441 | 3223 | 37 | 10 | 3 |
| 1736 | 9312739 | 234 | 1165 | 22 | 11 | 2 |
| 1737 | 9312740 | 237 | 850 | 16 | 8 | 1 |
| 1738 | 9312741 | 312 | 1852 | 31 | 7 | 3 |
| 1739 | 9312742 | 211 | 1261 | 32 | 1 | 5 |
| 1740 | 9312743 | 274 | 1682 | 29 | 1 | 5 |
| 1741 | 9312744 | 236 | 1376 | 26 | 4 | 4 |
| 1742 | 9312745 | 217 | 1383 | 18 | 6 | 3 |
| 1743 | 9312746 | 277 | 1355 | 16 | 0 | 2 |
| 1744 | 9312747 | 266 | 1152 | 21 | 5 | 3 |
| 1745 | 9312748 | 239 | 1189 | 20 | 2 | 1 |
| 1746 | 9312749 | 262 | 1282 | 12 | 3 | 2 |
| 1747 | 9312750 | 332 | 2067 | 39 | 6 | 2 |
| 1748 | 9312751 | 262 | 1212 | 17 | 2 | 3 |
| 1749 | 9312752 | 275 | 1753 | 17 | 11 | 2 |
| 1750 | 9312753 | 272 | 1711 | 17 | 1 | 2 |
| 1751 | 9312754 | 238 | 1435 | 18 | 3 | 1 |
| 1752 | 9312755 | 194 | 987 | 7 | 4 | 0 |
| 1753 | 9312756 | 369 | 2324 | 31 | 10 | 3 |
| 1754 | 9312757 | 253 | 1049 | 13 | 6 | 1 |
| 1755 | 9312758 | 294 | 1409 | 19 | 9 | 3 |
| 1756 | 9312759 | 325 | 1994 | 26 | 3 | 3 |
| 1757 | 9312760 | 291 | 1381 | 19 | 7 | 3 |
| 1758 | 9312761 | 275 | 1587 | 24 | 1 | 4 |
| 1759 | 9312762 | 265 | 1404 | 28 | 6 | 2 |
| 1760 | 9312763 | 306 | 1582 | 27 | 10 | 1 |
| 1761 | 9312764 | 442 | 2809 | 55 | 5 | 3 |
| 1762 | 9312765 | 206 | 757 | 16 | 3 | 1 |
| 1763 | 9312766 | 354 | 2131 | 38 | 7 | 4 |
| 1764 | 9312767 | 239 | 927 | 24 | 2 | 1 |
| 1765 | 9312768 | 267 | 1396 | 16 | 3 | 4 |
| 1766 | 9312769 | 262 | 1018 | 22 | 0 | 2 |
| 1767 | 9312770 | 220 | 1267 | 25 | 4 | 1 |
| 1768 | 9312771 | 290 | 1839 | 43 | 3 | 1 |
| 1769 | 9312772 | 283 | 1332 | 26 | 5 | 1 |
| 1770 | 9312773 | 351 | 2160 | 24 | 4 | 2 |
| 1771 | 9312774 | 259 | 1351 | 20 | 2 | 1 |
| 1772 | 9312775 | 275 | 1205 | 15 | 3 | 1 |
| 1773 | 9312776 | 318 | 1422 | 40 | 12 | 5 |
| 1774 | 9312777 | 274 | 1395 | 30 | 2 | 6 |
| 1775 | 9312778 | 281 | 1417 | 35 | 9 | 5 |
| 1776 | 9312779 | 269 | 1258 | 22 | 3 | 4 |
| 1777 | 9312780 | 285 | 1182 | 20 | 6 | 2 |
| 1778 | 9312781 | 267 | 1459 | 12 | 2 | 2 |
| 1779 | 9312782 | 281 | 1578 | 17 | 11 | 0 |
| 1780 | 9312783 | 300 | 1523 | 27 | 2 | 2 |
| 1781 | 9312784 | 296 | 1525 | 24 | 1 | 3 |
| 1782 | 9312785 | 279 | 1241 | 21 | 2 | 2 |
| 1783 | 9312786 | 281 | 1665 | 33 | 2 | 4 |
| 1784 | 9312787 | 267 | 1339 | 18 | 7 | 2 |
| 1785 | 9312788 | 265 | 1361 | 29 | 7 | 3 |
| 1786 | 9312789 | 267 | 1226 | 21 | 3 | 4 |
| 1787 | 9312790 | 247 | 1238 | 17 | 1 | 2 |
| 1788 | 9312791 | 206 | 1032 | 11 | 5 | 4 |
| 1789 | 9312792 | 294 | 1379 | 22 | 7 | 4 |
| 1790 | 9312793 | 260 | 1136 | 40 | 4 | 5 |
| 1791 | 9312794 | 298 | 1738 | 24 | 6 | 2 |
| 1792 | 9312795 | 248 | 1228 | 35 | 2 | 3 |
| 1793 | 9312796 | 307 | 1549 | 26 | 5 | 1 |
| 1794 | 9312797 | 280 | 1799 | 30 | 4 | 3 |
| 1795 | 9312798 | 351 | 2078 | 17 | 2 | 3 |
| 1796 | 9312799 | 356 | 1741 | 28 | 11 | 3 |
| 1797 | 9312800 | 293 | 1771 | 30 | 8 | 1 |
| 1798 | 9312801 | 234 | 1274 | 21 | 2 | 1 |
| 1799 | 9312802 | 290 | 1237 | 21 | 13 | 3 |
| 1800 | 9312803 | 224 | 905 | 15 | 5 | 4 |
| 1801 | 9312804 | 235 | 1178 | 31 | 3 | 3 |
| 1802 | 9312805 | 270 | 1054 | 20 | 0 | 5 |
| 1803 | 9312806 | 249 | 1114 | 16 | 5 | 1 |
| 1804 | 9312807 | 267 | 1128 | 26 | 5 | 2 |
| 1805 | 9312808 | 259 | 1224 | 26 | 11 | 3 |
| 1806 | 9312809 | 266 | 1109 | 16 | 10 | 3 |
| 1807 | 9312810 | 274 | 1166 | 22 | 6 | 2 |
| 1808 | 9312811 | 341 | 2093 | 33 | 7 | 3 |
| 1809 | 9312812 | 351 | 1829 | 27 | 4 | 2 |
| 1810 | 9312813 | 302 | 1552 | 33 | 10 | 3 |
| 1811 | 9312814 | 252 | 1131 | 15 | 3 | 2 |
| 1812 | 9312815 | 259 | 1349 | 15 | 5 | 1 |
| 1813 | 9312816 | 368 | 2112 | 35 | 6 | 5 |
| 1814 | 9312817 | 230 | 1184 | 17 | 6 | 3 |
| 1815 | 9312818 | 296 | 1553 | 23 | 8 | 3 |
| 1816 | 9312819 | 257 | 1172 | 33 | 7 | 5 |
| 1817 | 9312820 | 267 | 1182 | 22 | 4 | 4 |
| 1818 | 9312821 | 275 | 1339 | 26 | 2 | 3 |
| 1819 | 9312822 | 226 | 981 | 17 | 8 | 1 |
| 1820 | 9312823 | 419 | 2118 | 38 | 7 | 1 |
| 1821 | 9312824 | 272 | 1359 | 24 | 8 | 3 |
| 1822 | 9312825 | 196 | 959 | 12 | 4 | 1 |
| 1823 | 9312826 | 262 | 1145 | 18 | 3 | 2 |
| 1824 | 9312827 | 288 | 1748 | 29 | 7 | 1 |
| 1825 | 9312828 | 257 | 1380 | 26 | 3 | 2 |
| 1826 | 9312829 | 260 | 1265 | 34 | 8 | 1 |
| 1827 | 9312830 | 215 | 881 | 15 | 1 | 2 |
| 1828 | 9312831 | 210 | 1056 | 13 | 3 | 1 |
| 1829 | 9312832 | 271 | 1280 | 24 | 5 | 1 |
| 1830 | 9312833 | 236 | 1019 | 16 | 1 | 3 |
| 1831 | 9312834 | 257 | 1623 | 25 | 3 | 2 |
| 1832 | 9312835 | 287 | 1741 | 31 | 6 | 3 |
| 1833 | 9312836 | 241 | 1222 | 22 | 7 | 3 |
| 1834 | 9312837 | 328 | 1676 | 32 | 4 | 2 |
| 1835 | 9312838 | 279 | 1773 | 20 | 11 | 0 |
| 1836 | 9312839 | 213 | 987 | 17 | 2 | 2 |
| 1837 | 9312840 | 271 | 1375 | 28 | 5 | 3 |
| 1838 | 9312841 | 243 | 1419 | 27 | 4 | 0 |
| 1839 | 9312842 | 278 | 1586 | 20 | 3 | 2 |
| 1840 | 9312843 | 256 | 1351 | 33 | 4 | 4 |
| 1841 | 9312844 | 290 | 1416 | 18 | 11 | 3 |
| 1842 | 9312845 | 222 | 1239 | 14 | 8 | 2 |
| 1843 | 9312846 | 277 | 1778 | 21 | 3 | 3 |
| 1844 | 9312847 | 240 | 1231 | 28 | 3 | 4 |
| 1845 | 9312848 | 334 | 1728 | 30 | 6 | 2 |
| 1846 | 9312849 | 229 | 1128 | 26 | 2 | 3 |
| 1847 | 9312850 | 262 | 1022 | 17 | 2 | 3 |
| 1848 | 9312851 | 287 | 1591 | 23 | 1 | 2 |
| 1849 | 9312852 | 340 | 2070 | 42 | 3 | 5 |
| 1850 | 9312853 | 250 | 1383 | 14 | 4 | 1 |
| 1851 | 9312854 | 308 | 1038 | 12 | 3 | 3 |
| 1852 | 9312855 | 280 | 1367 | 26 | 6 | 1 |
| 1853 | 9312856 | 286 | 802 | 12 | 2 | 2 |
| 1854 | 9312857 | 258 | 1267 | 27 | 3 | 4 |
| 1855 | 9312858 | 299 | 1892 | 30 | 5 | 4 |
| 1856 | 9312859 | 304 | 1779 | 22 | 13 | 4 |
| 1857 | 9312860 | 263 | 1552 | 14 | 6 | 3 |
| 1858 | 9312861 | 301 | 1934 | 22 | 6 | 2 |
| 1859 | 9312862 | 326 | 2175 | 27 | 8 | 2 |
| 1860 | 9312863 | 230 | 1107 | 11 | 7 | 1 |
| 1861 | 9312864 | 270 | 1701 | 23 | 6 | 1 |
| 1862 | 9312865 | 279 | 1562 | 22 | 5 | 0 |
| 1863 | 9312866 | 345 | 1867 | 29 | 4 | 3 |
| 1864 | 9312867 | 303 | 1695 | 37 | 8 | 6 |
| 1865 | 9312868 | 271 | 1170 | 29 | 8 | 0 |
| 1866 | 9312869 | 303 | 1597 | 26 | 3 | 3 |
| 1867 | 9312870 | 258 | 1259 | 21 | 4 | 3 |
| 1868 | 9312871 | 270 | 1443 | 25 | 1 | 2 |
| 1869 | 9312872 | 249 | 1267 | 12 | 4 | 2 |
| 1870 | 9312873 | 289 | 1757 | 31 | 13 | 2 |
| 1871 | 9312874 | 284 | 1229 | 30 | 3 | 5 |
| 1872 | 9312875 | 339 | 2114 | 23 | 12 | 1 |
| 1873 | 9312876 | 310 | 1637 | 33 | 6 | 2 |
| 1874 | 9312877 | 244 | 1229 | 14 | 3 | 2 |
| 1875 | 9312878 | 304 | 1439 | 27 | 0 | 3 |
| 1876 | 9312879 | 297 | 1240 | 13 | 7 | 2 |
| 1877 | 9312880 | 258 | 1251 | 22 | 3 | 2 |
| 1878 | 9312881 | 356 | 2054 | 39 | 13 | 3 |
| 1879 | 9312882 | 247 | 1082 | 10 | 1 | 2 |
| 1880 | 9312883 | 254 | 1359 | 23 | 7 | 3 |
| 1881 | 9312884 | 364 | 2208 | 38 | 10 | 5 |
| 1882 | 9312885 | 268 | 1459 | 19 | 3 | 1 |
| 1883 | 9312886 | 312 | 1476 | 30 | 10 | 5 |
| 1884 | 9312887 | 286 | 1479 | 30 | 3 | 2 |
| 1885 | 9312888 | 278 | 1132 | 24 | 7 | 2 |
| 1886 | 9312889 | 266 | 1029 | 19 | 5 | 1 |
| 1887 | 9312890 | 248 | 1293 | 26 | 7 | 2 |
| 1888 | 9312891 | 275 | 1339 | 14 | 3 | 0 |
| 1889 | 9312892 | 295 | 1616 | 29 | 6 | 2 |
| 1890 | 9312893 | 309 | 1840 | 26 | 16 | 3 |
| 1891 | 9312894 | 259 | 1130 | 24 | 18 | 3 |
| 1892 | 9312895 | 311 | 1536 | 22 | 0 | 2 |
| 1893 | 9312896 | 265 | 1371 | 22 | 7 | 2 |
| 1894 | 9312897 | 288 | 1222 | 16 | 4 | 3 |
| 1895 | 9312898 | 365 | 1965 | 27 | 5 | 3 |
| 1896 | 9312899 | 283 | 1776 | 29 | 10 | 4 |
| 1897 | 9312900 | 254 | 1093 | 22 | 6 | 3 |
| 1898 | 9312901 | 274 | 1199 | 22 | 6 | 5 |
| 1899 | 9312902 | 216 | 1106 | 11 | 9 | 4 |
| 1900 | 9312903 | 359 | 2146 | 26 | 12 | 3 |
| 1901 | 9312904 | 253 | 1053 | 20 | 3 | 3 |
| 1902 | 9312905 | 256 | 1332 | 28 | 8 | 4 |
| 1903 | 9312906 | 297 | 1552 | 22 | 10 | 3 |
| 1904 | 9312907 | 353 | 2111 | 19 | 5 | 2 |
| 1905 | 9312908 | 253 | 1190 | 28 | 2 | 3 |
| 1906 | 9312909 | 190 | 949 | 27 | 4 | 4 |
| 1907 | 9312910 | 259 | 1345 | 19 | 2 | 3 |
| 1908 | 9312911 | 279 | 1316 | 24 | 8 | 3 |
| 1909 | 9312912 | 234 | 1111 | 19 | 2 | 3 |
| 1910 | 9312913 | 252 | 1232 | 29 | 5 | 6 |
| 1911 | 9312914 | 361 | 2283 | 30 | 6 | 3 |
| 1912 | 9312915 | 362 | 2208 | 43 | 4 | 4 |
| 1913 | 9312916 | 290 | 1617 | 37 | 3 | 3 |
| 1914 | 9312917 | 224 | 1111 | 29 | 2 | 5 |
| 1915 | 9312918 | 283 | 1088 | 25 | 6 | 2 |
| 1916 | 9312919 | 242 | 1141 | 23 | 3 | 2 |
| 1917 | 9312920 | 263 | 979 | 22 | 10 | 2 |
| 1918 | 9312921 | 223 | 914 | 20 | 4 | 2 |
| 1919 | 9312922 | 302 | 1427 | 27 | 10 | 0 |
| 1920 | 9312923 | 232 | 1220 | 24 | 1 | 3 |
| 1921 | 9312924 | 256 | 1101 | 18 | 10 | 3 |
| 1922 | 9312925 | 321 | 1344 | 23 | 1 | 2 |
| 1923 | 9312926 | 283 | 1437 | 23 | 4 | 5 |
| 1924 | 9312927 | 252 | 1035 | 21 | 2 | 2 |
| 1925 | 9312928 | 313 | 1834 | 39 | 2 | 3 |
| 1926 | 9312929 | 303 | 1471 | 27 | 5 | 1 |
| 1927 | 9312930 | 261 | 1126 | 23 | 0 | 4 |
| 1928 | 9312931 | 257 | 1501 | 38 | 1 | 4 |
| 1929 | 9312932 | 297 | 1590 | 22 | 5 | 2 |
| 1930 | 9312933 | 298 | 1624 | 20 | 6 | 1 |
| 1931 | 9312934 | 267 | 1461 | 24 | 8 | 1 |
| 1932 | 9312935 | 254 | 1064 | 14 | 9 | 4 |
| 1933 | 9312936 | 259 | 1601 | 17 | 9 | 1 |
| 1934 | 9312937 | 300 | 1627 | 17 | 2 | 3 |
| 1935 | 9312938 | 311 | 1532 | 20 | 3 | 2 |
| 1936 | 9312939 | 343 | 1879 | 26 | 8 | 2 |
| 1937 | 9312940 | 349 | 1857 | 35 | 9 | 3 |
| 1938 | 9312941 | 213 | 1304 | 27 | 3 | 3 |
| 1939 | 9312942 | 254 | 1742 | 30 | 3 | 1 |
| 1940 | 9312943 | 257 | 1398 | 23 | 0 | 3 |
| 1941 | 9312944 | 244 | 1316 | 23 | 4 | 3 |
| 1942 | 9312945 | 251 | 1658 | 26 | 4 | 1 |
| 1943 | 9312946 | 237 | 1218 | 14 | 3 | 1 |
| 1944 | 9312947 | 254 | 1488 | 26 | 2 | 3 |
| 1945 | 9312948 | 237 | 1030 | 15 | 4 | 0 |
| 1946 | 9312949 | 236 | 1122 | 19 | 5 | 3 |
| 1947 | 9312950 | 295 | 1569 | 35 | 10 | 3 |
| 1948 | 9312951 | 248 | 1406 | 21 | 3 | 4 |
| 1949 | 9312952 | 339 | 1806 | 34 | 4 | 3 |
| 1950 | 9312953 | 262 | 1408 | 15 | 4 | 1 |
| 1951 | 9312954 | 273 | 1524 | 23 | 3 | 2 |
| 1952 | 9312955 | 277 | 1507 | 23 | 8 | 3 |
| 1953 | 9312956 | 270 | 1579 | 31 | 6 | 3 |
| 1954 | 9312957 | 248 | 1122 | 13 | 3 | 3 |
| 1955 | 9312958 | 326 | 1595 | 22 | 8 | 1 |
| 1956 | 9312959 | 226 | 1086 | 21 | 3 | 3 |
| 1957 | 9312960 | 284 | 1765 | 24 | 10 | 3 |
| 1958 | 9312961 | 298 | 1696 | 16 | 11 | 3 |
| 1959 | 9312962 | 247 | 1328 | 20 | 3 | 2 |
| 1960 | 9312963 | 366 | 2320 | 32 | 4 | 2 |
| 1961 | 9312964 | 236 | 1192 | 24 | 8 | 3 |
| 1962 | 9312965 | 295 | 2009 | 24 | 6 | 2 |
| 1963 | 9312966 | 252 | 1484 | 18 | 7 | 0 |
| 1964 | 9312967 | 240 | 1308 | 12 | 8 | 0 |
| 1965 | 9312968 | 283 | 1641 | 34 | 5 | 3 |
| 1966 | 9312969 | 308 | 1599 | 25 | 6 | 3 |
| 1967 | 9312970 | 237 | 1007 | 16 | 4 | 2 |
| 1968 | 9312971 | 227 | 1172 | 9 | 2 | 2 |
| 1969 | 9312972 | 283 | 1201 | 17 | 8 | 1 |
| 1970 | 9312973 | 259 | 1284 | 22 | 1 | 2 |
| 1971 | 9312974 | 306 | 1412 | 22 | 8 | 3 |
| 1972 | 9312975 | 355 | 1732 | 32 | 4 | 3 |
| 1973 | 9312976 | 293 | 1326 | 24 | 3 | 2 |
| 1974 | 9312977 | 262 | 1162 | 21 | 1 | 2 |
| 1975 | 9312978 | 350 | 1743 | 32 | 7 | 1 |
| 1976 | 9312979 | 312 | 1465 | 19 | 8 | 1 |
| 1977 | 9312980 | 268 | 1348 | 17 | 3 | 2 |
| 1978 | 9312981 | 340 | 1769 | 27 | 4 | 3 |
| 1979 | 9312982 | 296 | 1116 | 20 | 3 | 2 |
| 1980 | 9312983 | 352 | 1780 | 31 | 3 | 3 |
| 1981 | 9312984 | 260 | 1353 | 21 | 2 | 2 |
| 1982 | 9312985 | 318 | 1315 | 25 | 5 | 3 |
| 1983 | 9312986 | 259 | 1286 | 13 | 1 | 2 |
| 1984 | 9312987 | 262 | 1227 | 19 | 9 | 2 |
| 1985 | 9312988 | 339 | 1922 | 34 | 1 | 3 |
| 1986 | 9312989 | 251 | 1273 | 11 | 4 | 4 |
| 1987 | 9312990 | 246 | 985 | 18 | 1 | 1 |
| 1988 | 9312991 | 268 | 1344 | 24 | 3 | 1 |
| 1989 | 9312992 | 280 | 1400 | 23 | 11 | 1 |
| 1990 | 9312993 | 364 | 2132 | 41 | 3 | 5 |
| 1991 | 9312994 | 282 | 1225 | 25 | 3 | 2 |
| 1992 | 9312995 | 341 | 1499 | 27 | 2 | 1 |
| 1993 | 9312996 | 266 | 1487 | 12 | 9 | 1 |
| 1994 | 9312997 | 226 | 979 | 4 | 7 | 2 |
| 1995 | 9312998 | 280 | 1393 | 38 | 5 | 5 |
| 1996 | 9312999 | 265 | 1421 | 32 | 9 | 5 |
| 1997 | 9313000 | 249 | 1303 | 17 | 3 | 4 |
| 1998 | 9313001 | 277 | 1312 | 18 | 10 | 3 |
| 1999 | 9313002 | 232 | 1222 | 26 | 9 | 4 |
| 2000 | 9313003 | 252 | 1255 | 16 | 3 | 2 |
| 2001 | 9313004 | 313 | 1465 | 19 | 3 | 2 |
| 2002 | 9313005 | 266 | 1306 | 28 | 3 | 2 |
| 2003 | 9313006 | 319 | 1492 | 23 | 6 | 3 |
| 2004 | 9313007 | 305 | 1287 | 34 | 5 | 5 |
| 2005 | 9313008 | 382 | 2275 | 32 | 8 | 3 |
| 2006 | 9313009 | 280 | 1158 | 34 | 12 | 3 |
| 2007 | 9313010 | 380 | 2307 | 48 | 5 | 5 |
| 2008 | 9313011 | 387 | 2485 | 30 | 1 | 3 |
| 2009 | 9313012 | 292 | 1632 | 32 | 3 | 3 |
| 2010 | 9313013 | 334 | 1690 | 27 | 11 | 3 |
| 2011 | 9313014 | 292 | 1206 | 25 | 10 | 4 |
| 2012 | 9313015 | 297 | 1302 | 24 | 3 | 2 |
| 2013 | 9313016 | 351 | 1978 | 39 | 6 | 4 |
| 2014 | 9313017 | 330 | 1888 | 20 | 8 | 5 |
| 2015 | 9313018 | 265 | 1415 | 20 | 8 | 4 |
| 2016 | 9313019 | 330 | 1651 | 21 | 4 | 3 |
| 2017 | 9313020 | 257 | 1276 | 21 | 12 | 2 |
| 2018 | 9313021 | 298 | 1032 | 23 | 6 | 2 |
| 2019 | 9313022 | 339 | 1752 | 38 | 1 | 3 |
| 2020 | 9313023 | 266 | 1661 | 29 | 6 | 3 |
| 2021 | 9313024 | 296 | 1679 | 41 | 7 | 4 |
| 2022 | 9313025 | 308 | 1780 | 36 | 11 | 4 |
| 2023 | 9313026 | 247 | 1256 | 20 | 3 | 3 |
| 2024 | 9313027 | 273 | 1591 | 30 | 1 | 4 |
| 2025 | 9313028 | 288 | 1528 | 37 | 4 | 3 |
| 2026 | 9313029 | 258 | 1112 | 31 | 3 | 3 |
| 2027 | 9313030 | 297 | 1637 | 32 | 11 | 3 |
| 2028 | 9313031 | 262 | 1284 | 33 | 5 | 3 |
| 2029 | 9313032 | 293 | 1421 | 26 | 6 | 4 |
| 2030 | 9313033 | 259 | 1262 | 28 | 7 | 3 |
| 2031 | 9313034 | 370 | 1863 | 33 | 6 | 3 |
| 2032 | 9313035 | 264 | 1517 | 31 | 2 | 2 |
| 2033 | 9313036 | 187 | 942 | 13 | 8 | 2 |
| 2034 | 9313037 | 280 | 1397 | 24 | 5 | 3 |
| 2035 | 9313038 | 310 | 2141 | 30 | 13 | 2 |
| 2036 | 9313039 | 249 | 1106 | 29 | 6 | 3 |
| 2037 | 9313040 | 266 | 1298 | 27 | 5 | 3 |
| 2038 | 9313041 | 266 | 1428 | 26 | 2 | 2 |
| 2039 | 9313042 | 284 | 1392 | 22 | 4 | 2 |
| 2040 | 9313043 | 203 | 1046 | 18 | 2 | 4 |
| 2041 | 9313044 | 264 | 1470 | 24 | 6 | 2 |
| 2042 | 9313045 | 256 | 1327 | 26 | 6 | 2 |
| 2043 | 9313046 | 303 | 1731 | 32 | 1 | 1 |
| 2044 | 9313047 | 291 | 1456 | 28 | 5 | 2 |
| 2045 | 9313048 | 242 | 1430 | 26 | 7 | 1 |
| 2046 | 9313049 | 273 | 1381 | 28 | 5 | 4 |
| 2047 | 9313050 | 334 | 2036 | 28 | 6 | 4 |
| 2048 | 9313051 | 279 | 1357 | 21 | 12 | 1 |
| 2049 | 9313052 | 394 | 2583 | 41 | 4 | 3 |
| 2050 | 9313053 | 285 | 1742 | 41 | 8 | 5 |
| 2051 | 9313054 | 280 | 1778 | 32 | 2 | 2 |
| 2052 | 9313055 | 251 | 1159 | 29 | 3 | 4 |
| 2053 | 9313056 | 282 | 1867 | 33 | 2 | 3 |
| 2054 | 9313057 | 248 | 1520 | 27 | 10 | 3 |
| 2055 | 9313058 | 301 | 1440 | 22 | 4 | 2 |
| 2056 | 9313059 | 270 | 1334 | 14 | 4 | 3 |
| 2057 | 9313060 | 260 | 1202 | 16 | 5 | 2 |
| 2058 | 9313061 | 220 | 1214 | 18 | 3 | 2 |
| 2059 | 9313062 | 272 | 1571 | 15 | 3 | 2 |
| 2060 | 9313063 | 394 | 2242 | 31 | 2 | 4 |
| 2061 | 9313064 | 325 | 1935 | 24 | 9 | 3 |
| 2062 | 9313065 | 277 | 1121 | 20 | 5 | 2 |
| 2063 | 9313066 | 256 | 1313 | 14 | 2 | 2 |
| 2064 | 9313067 | 259 | 1446 | 23 | 9 | 2 |
| 2065 | 9313068 | 284 | 1483 | 28 | 3 | 1 |
| 2066 | 9313069 | 351 | 1959 | 36 | 10 | 2 |
| 2067 | 9313070 | 273 | 1526 | 33 | 7 | 3 |
| 2068 | 9313071 | 215 | 809 | 9 | 10 | 2 |
| 2069 | 9313072 | 258 | 1456 | 14 | 9 | 1 |
| 2070 | 9313073 | 221 | 1276 | 17 | 5 | 1 |
| 2071 | 9313074 | 244 | 1251 | 23 | 7 | 2 |
| 2072 | 9313075 | 343 | 1961 | 31 | 11 | 2 |
| 2073 | 9313076 | 234 | 1081 | 27 | 7 | 4 |
| 2074 | 9313077 | 324 | 1785 | 19 | 5 | 3 |
| 2075 | 9313078 | 253 | 1443 | 33 | 5 | 5 |
| 2076 | 9313079 | 245 | 1472 | 20 | 6 | 2 |
| 2077 | 9313080 | 304 | 1616 | 25 | 8 | 4 |
| 2078 | 9313081 | 306 | 1390 | 23 | 8 | 0 |
| 2079 | 9313082 | 254 | 982 | 7 | 2 | 2 |

## Throughput

- Turns simulated: 586958 (first play of each game)
- Aggregate: 56.2 turns/s over 10442.9s wall
- Per game thread: 14.2 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
