# Simulation: census-thirteen-factions-rules130 (2026-12-10)

1040 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 4 threads, started 2026-12-10T13:16:44Z. Wall time 5960.3s.

Source checkout at run start: `117c020537892340a653eaf635b85b84225c1da6`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the cyclic rosters of eight over every faction (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["./target/release/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","1040","--seed","9311003","--threads","4","--label","census-thirteen-factions-rules130"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 1040 of 1040 |
| Game length, turns (mean / median / min-max) | 281.6 / 273 / 170-500 |
| Win reason mix | VP hold 98.0%, Capitals 1.7%, Turn limit 0.3% |
| Median end turn | 273 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 1.7% / 98.0% / 0.3% / 0.0% |
| Games reaching the World War era (any empire) | 1040 of 1040 (100.0%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 1585 / 404 / 1038 / 143 |
| Hold break rate | 25.5% of started; 28.0% of resolved (broken / (broken + completed)) |
| Hold wins | 1019 |
| First reach to win, turns (mean / median / min-max) | 11.4 / 9 / 9-198 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 105 |
| Wins by a team another team beat to its target | 125 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1019 | 280.8 / 273 / 170-497 |
| Capitals | 18 | 292.2 / 266 / 232-376 |
| Turn limit | 3 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 70 | 6.7% |
| India | 117 | 11.2% |
| Byzantium | 65 | 6.2% |
| Germany | 62 | 6.0% |
| Celts | 84 | 8.1% |
| Mongols | 93 | 8.9% |
| Sparta | 87 | 8.4% |
| Athens | 91 | 8.8% |
| Aztecs | 69 | 6.6% |
| Egypt | 91 | 8.8% |
| Rome | 60 | 5.8% |
| Russia | 113 | 10.9% |
| Inca | 38 | 3.7% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1019 | 98.0% |
| Conquest | 0 | 0.0% |
| Capitals | 18 | 1.7% |
| Turn limit | 3 | 0.3% |
| Draw | 0 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 640 | 70 | 10.9% |
| India | 640 | 117 | 18.3% |
| Byzantium | 640 | 65 | 10.2% |
| Germany | 640 | 62 | 9.7% |
| Celts | 640 | 84 | 13.1% |
| Mongols | 640 | 93 | 14.5% |
| Sparta | 640 | 87 | 13.6% |
| Athens | 640 | 91 | 14.2% |
| Aztecs | 640 | 69 | 10.8% |
| Egypt | 640 | 91 | 14.2% |
| Rome | 640 | 60 | 9.4% |
| Russia | 640 | 113 | 17.7% |
| Inca | 640 | 38 | 5.9% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 8320 | 1040 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 640 | 70 | 10.9% |
| India | Hard | 640 | 117 | 18.3% |
| Byzantium | Hard | 640 | 65 | 10.2% |
| Germany | Hard | 640 | 62 | 9.7% |
| Celts | Hard | 640 | 84 | 13.1% |
| Mongols | Hard | 640 | 93 | 14.5% |
| Sparta | Hard | 640 | 87 | 13.6% |
| Athens | Hard | 640 | 91 | 14.2% |
| Aztecs | Hard | 640 | 69 | 10.8% |
| Egypt | Hard | 640 | 91 | 14.2% |
| Rome | Hard | 640 | 60 | 9.4% |
| Russia | Hard | 640 | 113 | 17.7% |
| Inca | Hard | 640 | 38 | 5.9% |

## Faction goal progress

Per seat: how often the faction goal's VP was first awarded before the game ended (a goal that can later be lost still counts once), and the turn of that first award (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 640 | 113 | 17.7% | 134 | 174 | 223 | 300 | 469 |
| India | 640 | 561 | 87.7% | 72 | 89 | 117 | 184 | 318 |
| Byzantium | 640 | 587 | 91.7% | 69 | 91 | 119 | 138 | 208 |
| Germany | 640 | 106 | 16.6% | 110 | 159 | 225 | 329 | 382 |
| Celts | 640 | 284 | 44.4% | 31 | 228 | 285 | 285 | 310 |
| Mongols | 640 | 142 | 22.2% | 108 | 176 | 217 | 288 | 391 |
| Sparta | 640 | 129 | 20.2% | 107 | 190 | 236 | 306 | 399 |
| Athens | 640 | 389 | 60.8% | 163 | 236 | 255 | 255 | 255 |
| Aztecs | 640 | 330 | 51.6% | 161 | 240 | 240 | 256 | 340 |
| Egypt | 640 | 349 | 54.5% | 156 | 194 | 216 | 272 | 370 |
| Rome | 640 | 26 | 4.1% | 150 | 160 | 240 | 335 | 346 |
| Russia | 640 | 347 | 54.2% | 110 | 229 | 234 | 247 | 317 |
| Inca | 640 | 188 | 29.4% | 95 | 148 | 215 | 265 | 364 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 640 | 325 | 216 | 325 | 208 | 82 | 115 | 0 | - | - | 418 | 202 | 13.4 | 0.5 |
| Rome | 640 | 0 | - | 0 | 0 | 0 | 0 | 2 | 306 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 170 | 235 | 273 | 337 | 500 |
| Winning team VP | 5 | 10 | 10 | 12 | 15 |
| First Soldier completed (turn, per empire) | 2 | 8 | 31 | 70 | 334 |
| First Settler completed (turn, per empire) | 4 | 11 | 18 | 30 | 198 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 7 | 16 | 25 | 45 | 292 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 8320 observed empires in 1040 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 8052 | 268 |
| First Settler completed | 7491 | 829 |
| First city founded | 8320 | 0 |
| Second city founded | 7946 | 374 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 1395 |
| 1 | 1050 |
| 2 | 860 |
| 3 | 824 |
| 4 | 765 |
| 5 | 759 |
| 6 | 559 |
| 7 | 488 |
| 8 | 263 |
| 9 | 172 |
| 10 | 790 |
| 11 | 255 |
| 12 | 104 |
| 13 | 29 |
| 14 | 6 |
| 15 | 1 |

## End state

- Average game length: 281.6 turns
- Average cities per empire: 4.74
- Average techs per empire: 38.26
- Average eliminations per game: 2.51

## Strategy diversity: observed behavior (classifier v2)

1040 finished games; 8320 player seats; 1040 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4191** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 1956 | 113 | 5.8% | 23.5% | 10.9% |
| Wide | 3650 | 793 | 21.7% | 43.9% | 76.2% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 4 | 2 | 50.0% | 0.0% | 0.2% |
| Economic | 1101 | 124 | 11.3% | 13.2% | 11.9% |
| Generalist | 1609 | 8 | 0.5% | 19.3% | 0.8% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 21.1% / 3.2% (918) | n/a / n/a (0) | 25.0% / 0.0% (4) | 21.7% / 6.2% (601) | 70.4% / 2.4% (792) |
| Wide | 75.7% / 3.2% (918) | — | n/a / n/a (0) | 50.0% / 0.0% (3) | 54.3% / 5.6% (698) | 90.3% / 1.7% (904) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 75.0% / 0.0% (4) | 50.0% / 0.0% (3) | n/a / n/a (0) | — | 33.3% / 0.0% (3) | 75.0% / 0.0% (4) |
| Economic | 72.1% / 6.2% (601) | 40.1% / 5.6% (698) | n/a / n/a (0) | 66.7% / 0.0% (3) | — | 89.7% / 3.5% (593) |
| Generalist | 27.2% / 2.4% (792) | 8.0% / 1.7% (904) | n/a / n/a (0) | 25.0% / 0.0% (4) | 6.8% / 3.5% (593) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 1 / 59 | 58 / 320 | 0 / 0 | 0 / 0 | 11 / 147 | 0 / 114 |
| India | 10 / 115 | 106 / 403 | 0 / 0 | 0 / 0 | 1 / 21 | 0 / 101 |
| Byzantium | 3 / 65 | 52 / 325 | 0 / 0 | 0 / 1 | 10 / 149 | 0 / 100 |
| Germany | 5 / 169 | 43 / 258 | 0 / 0 | 0 / 0 | 14 / 104 | 0 / 109 |
| Celts | 4 / 78 | 77 / 389 | 0 / 0 | 0 / 0 | 3 / 80 | 0 / 93 |
| Mongols | 28 / 281 | 62 / 196 | 0 / 0 | 0 / 0 | 3 / 28 | 0 / 135 |
| Sparta | 27 / 340 | 26 / 101 | 0 / 0 | 2 / 3 | 32 / 108 | 0 / 88 |
| Athens | 4 / 79 | 70 / 317 | 0 / 0 | 0 / 0 | 16 / 94 | 1 / 150 |
| Aztecs | 2 / 108 | 60 / 290 | 0 / 0 | 0 / 0 | 7 / 106 | 0 / 136 |
| Egypt | 4 / 113 | 83 / 371 | 0 / 0 | 0 / 0 | 4 / 82 | 0 / 74 |
| Rome | 9 / 272 | 38 / 106 | 0 / 0 | 0 / 0 | 13 / 116 | 0 / 146 |
| Russia | 15 / 168 | 88 / 271 | 0 / 0 | 0 / 0 | 10 / 66 | 0 / 135 |
| Inca | 1 / 109 | 30 / 303 | 0 / 0 | 0 / 0 | 0 / 0 | 7 / 228 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 1040 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

1040 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 21335/1040 | 20.514 | 1040/1040 (100.0%) |
| Peace offers | 90445/1040 | 86.966 | 1040/1040 (100.0%) |
| Peace agreements | 20076/1040 | 19.304 | 1040/1040 (100.0%) |
| Battles | 1532337/1040 | 1473.401 | 1040/1040 (100.0%) |
| City captures | 26442/1040 | 25.425 | 1040/1040 (100.0%) |
| Settler captures | 6337/1040 | 6.093 | 1028/1040 (98.8%) |
| Eliminations | 2613/1040 | 2.513 | 1010/1040 (97.1%) |

## Terminal VP sources

1040 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 3612/8320 | 3612/8320 | 999/1040 |
| Faction goals | 5682/8320 | 5682/8320 | 1738/1040 |
| Era objectives | 23386/8320 | 23386/8320 | 6766/1040 |
| Capitals taken | 2268/8320 | 2268/8320 | 1419/1040 |
| Total VP | 34948/8320 | 34948/8320 | 10922/1040 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 87/526 (16.5%) | 0 |
| Tied leaders (winner in set) | 434/514 (84.4%) | 0 |
| Any leader set | 521/1040 (50.1%) | 0 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 7793/8320 | 23 | 45 | 53 | 63 | 223 | -2.5 (1040) |
| Medieval | 7778/8320 | 41 | 66 | 74 | 85 | 223 | -3.4 (1040) |
| Renaissance | 7633/8320 | 81 | 103 | 112 | 127 | 315 | -4.5 (1040) |
| Industrial | 7247/8320 | 93 | 111 | 140 | 164 | 269 | -11.8 (1040) |
| Machine Age | 6137/8320 | 145 | 173 | 189 | 217 | 330 | -9.8 (1040) |
| World War | 6096/8320 | 145 | 173 | 189 | 219 | 330 | -9.9 (1040) |
| Modern | 3905/8320 | 190 | 229 | 254 | 272 | 365 | -7.0 (961) |
| Future | 2171/8320 | 220 | 253 | 273 | 305 | 435 | -5.5 (634) |

Research idle turns (techs left, no research set): 3044, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 8020/8320 | 20 | 2035 BC | 6000 BC |
| Ancient | Bronze Working | 7586/8320 | 16 | 2449 BC | 3300 BC |
| Ancient | Masonry | 8189/8320 | 9 | 3173 BC | 3000 BC |
| Ancient | Sailing | 7794/8320 | 52 | 100 AD | 3100 BC |
| Ancient | Currency | 7203/8320 | 49 | 51 BC | 600 BC |
| Ancient | Writing | 8009/8320 | 23 | 1725 BC | 3200 BC |
| Classical | Mathematics | 7837/8320 | 39 | 551 BC | 300 BC |
| Classical | Engineering | 7806/8320 | 50 | 1 BC | n/a |
| Classical | Iron Working | 8005/8320 | 30 | 1000 BC | 1200 BC |
| Classical | Horsemanship | 7842/8320 | 72 | 860 AD | n/a |
| Classical | Code of Laws | 7781/8320 | 70 | 800 AD | 1754 BC |
| Classical | Philosophy | 7785/8320 | 56 | 300 AD | 500 BC |
| Medieval | Feudalism | 7767/8320 | 75 | 950 AD | n/a |
| Medieval | Machinery | 7783/8320 | 64 | 620 AD | n/a |
| Medieval | Guilds | 7661/8320 | 108 | 1580 AD | n/a |
| Medieval | Chivalry | 7147/8320 | 89 | 1370 AD | n/a |
| Medieval | Education | 7712/8320 | 78 | 1040 AD | 1088 AD |
| Medieval | Crop Rotation | 7641/8320 | 112 | 1620 AD | n/a |
| Renaissance | Gunpowder | 7751/8320 | 85 | 1250 AD | n/a |
| Renaissance | Metallurgy | 7705/8320 | 98 | 1480 AD | n/a |
| Renaissance | Military Engineering | 7704/8320 | 98 | 1480 AD | n/a |
| Renaissance | Banking | 6831/8320 | 116 | 1660 AD | 1397 AD |
| Renaissance | Printing Press | 7268/8320 | 140 | 1805 AD | 1440 AD |
| Industrial | Rifling | 7479/8320 | 133 | 1779 AD | n/a |
| Industrial | Military Science | 7515/8320 | 126 | 1753 AD | n/a |
| Industrial | Ballistics | 7378/8320 | 140 | 1805 AD | n/a |
| Industrial | Industrialization | 7349/8320 | 126 | 1753 AD | 1769 AD |
| Industrial | Steam Power | 6578/8320 | 180 | 1902 AD | n/a |
| Industrial | Railways | 6137/8320 | 189 | 1912 AD | 1825 AD |
| Machine Age | Replaceable Parts | 7097/8320 | 151 | 1846 AD | 1800 AD |
| Machine Age | Combustion | 6839/8320 | 163 | 1883 AD | 1876 AD |
| Machine Age | Steel | 6980/8320 | 157 | 1868 AD | 1856 AD |
| Machine Age | Assembly Line | 5761/8320 | 184 | 1907 AD | 1913 AD |
| Machine Age | Flight | 6642/8320 | 170 | 1891 AD | 1903 AD |
| Machine Age | Electricity | 6444/8320 | 177 | 1899 AD | 1879 AD |
| World War | Mass Mobilisation | 4935/8320 | 227 | 1978 AD | n/a |
| World War | Heavy Ordnance | 5689/8320 | 204 | 1934 AD | 1926 AD |
| World War | Armoured Warfare | 5229/8320 | 222 | 1966 AD | 1916 AD |
| World War | Air Power | 4030/8320 | 255 | 2031 AD | n/a |
| World War | Electronics | 5877/8320 | 197 | 1924 AD | n/a |
| Modern | Mechanised Warfare | 3958/8320 | 248 | 2022 AD | n/a |
| Modern | Composite Armour | 4180/8320 | 242 | 2013 AD | n/a |
| Modern | Guided Missiles | 5037/8320 | 225 | 1974 AD | n/a |
| Modern | Jet Engines | 2181/8320 | 272 | 2048 AD | 1939 AD |
| Modern | Green Revolution | 4918/8320 | 221 | 1964 AD | n/a |
| Future | Autonomous Systems | 2386/8320 | 272 | 2048 AD | n/a |
| Future | Robotics | 3134/8320 | 261 | 2037 AD | n/a |
| Future | Fusion Power | 1768/8320 | 257 | 2033 AD | n/a |
| Future | Stealth Technology | 1645/8320 | 284 | 2060 AD | n/a |
| Future | Recursive AI | 1146/8320 | 297 | 2073 AD | n/a |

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

1040 games with promotion telemetry. Promotions are UnitPromoted events by the level reached; final units are military units alive when the game ended.

| Level | Promotions / game | Final units / game |
| --- | --- | --- |
| 0 | 0.00 | 43.31 |
| 1 | 85.40 | 8.03 |
| 2 | 25.86 | 4.26 |
| 3 | 8.29 | 1.40 |
| 4 | 1.82 | 0.39 |
| 5 | 0.37 | 0.11 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 9311003 | 313 | 1807 | 46 | 1 | 2 |
| 1 | 9311004 | 292 | 1203 | 23 | 11 | 1 |
| 2 | 9311005 | 331 | 1625 | 27 | 3 | 2 |
| 3 | 9311006 | 246 | 1172 | 20 | 8 | 2 |
| 4 | 9311007 | 353 | 1441 | 26 | 7 | 3 |
| 5 | 9311008 | 280 | 1436 | 33 | 8 | 2 |
| 6 | 9311009 | 276 | 1622 | 29 | 7 | 2 |
| 7 | 9311010 | 250 | 1302 | 18 | 13 | 5 |
| 8 | 9311011 | 307 | 1402 | 19 | 7 | 0 |
| 9 | 9311012 | 338 | 1834 | 40 | 12 | 3 |
| 10 | 9311013 | 289 | 1631 | 32 | 6 | 2 |
| 11 | 9311014 | 263 | 1117 | 27 | 3 | 3 |
| 12 | 9311015 | 278 | 1432 | 21 | 3 | 2 |
| 13 | 9311016 | 250 | 1465 | 21 | 19 | 4 |
| 14 | 9311017 | 365 | 2014 | 45 | 6 | 2 |
| 15 | 9311018 | 328 | 1716 | 21 | 6 | 2 |
| 16 | 9311019 | 227 | 1006 | 28 | 7 | 6 |
| 17 | 9311020 | 304 | 1656 | 25 | 5 | 2 |
| 18 | 9311021 | 248 | 1325 | 23 | 20 | 4 |
| 19 | 9311022 | 268 | 1221 | 33 | 8 | 1 |
| 20 | 9311023 | 286 | 1360 | 29 | 4 | 5 |
| 21 | 9311024 | 292 | 1456 | 29 | 4 | 3 |
| 22 | 9311025 | 223 | 955 | 18 | 6 | 3 |
| 23 | 9311026 | 282 | 1526 | 30 | 14 | 3 |
| 24 | 9311027 | 266 | 1272 | 21 | 4 | 3 |
| 25 | 9311028 | 344 | 1661 | 28 | 4 | 3 |
| 26 | 9311029 | 290 | 1460 | 25 | 11 | 2 |
| 27 | 9311030 | 267 | 1058 | 22 | 2 | 2 |
| 28 | 9311031 | 314 | 1308 | 27 | 0 | 4 |
| 29 | 9311032 | 259 | 1058 | 14 | 5 | 3 |
| 30 | 9311033 | 245 | 1076 | 21 | 1 | 2 |
| 31 | 9311034 | 277 | 1495 | 30 | 3 | 1 |
| 32 | 9311035 | 244 | 1213 | 24 | 4 | 4 |
| 33 | 9311036 | 299 | 1404 | 23 | 3 | 3 |
| 34 | 9311037 | 231 | 992 | 17 | 7 | 1 |
| 35 | 9311038 | 271 | 1338 | 23 | 3 | 3 |
| 36 | 9311039 | 266 | 1240 | 23 | 5 | 2 |
| 37 | 9311040 | 274 | 1324 | 32 | 3 | 5 |
| 38 | 9311041 | 363 | 2101 | 32 | 9 | 1 |
| 39 | 9311042 | 241 | 1179 | 24 | 4 | 1 |
| 40 | 9311043 | 325 | 1822 | 30 | 13 | 2 |
| 41 | 9311044 | 280 | 1444 | 25 | 4 | 3 |
| 42 | 9311045 | 305 | 1625 | 32 | 10 | 2 |
| 43 | 9311046 | 273 | 1237 | 24 | 6 | 4 |
| 44 | 9311047 | 304 | 1734 | 32 | 2 | 3 |
| 45 | 9311048 | 261 | 1212 | 17 | 5 | 2 |
| 46 | 9311049 | 228 | 1096 | 23 | 2 | 5 |
| 47 | 9311050 | 322 | 1702 | 35 | 5 | 4 |
| 48 | 9311051 | 233 | 1021 | 17 | 3 | 2 |
| 49 | 9311052 | 325 | 1771 | 24 | 7 | 1 |
| 50 | 9311053 | 266 | 1401 | 31 | 6 | 5 |
| 51 | 9311054 | 339 | 1870 | 33 | 3 | 3 |
| 52 | 9311055 | 266 | 1460 | 40 | 6 | 5 |
| 53 | 9311056 | 271 | 1445 | 24 | 13 | 2 |
| 54 | 9311057 | 226 | 1154 | 20 | 4 | 2 |
| 55 | 9311058 | 255 | 1413 | 26 | 6 | 1 |
| 56 | 9311059 | 264 | 1387 | 31 | 14 | 1 |
| 57 | 9311060 | 325 | 1953 | 40 | 2 | 1 |
| 58 | 9311061 | 279 | 1558 | 20 | 4 | 2 |
| 59 | 9311062 | 291 | 1749 | 33 | 2 | 2 |
| 60 | 9311063 | 255 | 1296 | 28 | 3 | 4 |
| 61 | 9311064 | 208 | 1139 | 15 | 5 | 2 |
| 62 | 9311065 | 271 | 1460 | 33 | 7 | 2 |
| 63 | 9311066 | 264 | 1322 | 18 | 6 | 1 |
| 64 | 9311067 | 240 | 1222 | 23 | 5 | 4 |
| 65 | 9311068 | 195 | 1037 | 26 | 2 | 1 |
| 66 | 9311069 | 294 | 1518 | 27 | 8 | 3 |
| 67 | 9311070 | 244 | 1390 | 28 | 2 | 2 |
| 68 | 9311071 | 263 | 1173 | 15 | 5 | 1 |
| 69 | 9311072 | 304 | 1758 | 24 | 8 | 2 |
| 70 | 9311073 | 344 | 2033 | 33 | 5 | 2 |
| 71 | 9311074 | 278 | 1766 | 39 | 16 | 3 |
| 72 | 9311075 | 249 | 1464 | 24 | 8 | 3 |
| 73 | 9311076 | 239 | 1325 | 30 | 6 | 4 |
| 74 | 9311077 | 292 | 1554 | 20 | 13 | 2 |
| 75 | 9311078 | 255 | 1390 | 30 | 10 | 5 |
| 76 | 9311079 | 299 | 1682 | 25 | 12 | 2 |
| 77 | 9311080 | 269 | 1456 | 31 | 5 | 2 |
| 78 | 9311081 | 234 | 1336 | 31 | 4 | 4 |
| 79 | 9311082 | 244 | 1378 | 20 | 6 | 2 |
| 80 | 9311083 | 270 | 1408 | 30 | 8 | 4 |
| 81 | 9311084 | 362 | 2172 | 43 | 8 | 2 |
| 82 | 9311085 | 324 | 1855 | 40 | 4 | 4 |
| 83 | 9311086 | 255 | 1406 | 26 | 4 | 2 |
| 84 | 9311087 | 359 | 2291 | 47 | 5 | 3 |
| 85 | 9311088 | 226 | 1131 | 16 | 7 | 3 |
| 86 | 9311089 | 295 | 1761 | 31 | 5 | 2 |
| 87 | 9311090 | 288 | 1727 | 27 | 6 | 1 |
| 88 | 9311091 | 251 | 1363 | 17 | 12 | 1 |
| 89 | 9311092 | 230 | 1105 | 26 | 7 | 1 |
| 90 | 9311093 | 281 | 1472 | 33 | 9 | 2 |
| 91 | 9311094 | 273 | 1764 | 27 | 6 | 2 |
| 92 | 9311095 | 227 | 1132 | 22 | 4 | 4 |
| 93 | 9311096 | 311 | 2016 | 27 | 8 | 3 |
| 94 | 9311097 | 347 | 1817 | 28 | 11 | 1 |
| 95 | 9311098 | 223 | 1411 | 31 | 5 | 3 |
| 96 | 9311099 | 284 | 1167 | 24 | 5 | 3 |
| 97 | 9311100 | 272 | 1341 | 14 | 3 | 1 |
| 98 | 9311101 | 398 | 1911 | 28 | 9 | 4 |
| 99 | 9311102 | 319 | 1928 | 28 | 6 | 3 |
| 100 | 9311103 | 246 | 995 | 19 | 4 | 1 |
| 101 | 9311104 | 283 | 1595 | 21 | 4 | 2 |
| 102 | 9311105 | 337 | 2153 | 31 | 9 | 3 |
| 103 | 9311106 | 290 | 1604 | 14 | 9 | 1 |
| 104 | 9311107 | 264 | 1540 | 32 | 5 | 4 |
| 105 | 9311108 | 195 | 951 | 19 | 2 | 2 |
| 106 | 9311109 | 290 | 1466 | 34 | 4 | 2 |
| 107 | 9311110 | 292 | 1497 | 17 | 9 | 2 |
| 108 | 9311111 | 379 | 2258 | 34 | 14 | 4 |
| 109 | 9311112 | 252 | 1101 | 17 | 6 | 3 |
| 110 | 9311113 | 271 | 1451 | 30 | 6 | 3 |
| 111 | 9311114 | 292 | 1406 | 35 | 2 | 4 |
| 112 | 9311115 | 221 | 1074 | 18 | 2 | 1 |
| 113 | 9311116 | 257 | 1512 | 31 | 8 | 4 |
| 114 | 9311117 | 188 | 909 | 22 | 3 | 1 |
| 115 | 9311118 | 254 | 1342 | 19 | 5 | 1 |
| 116 | 9311119 | 291 | 1562 | 29 | 7 | 2 |
| 117 | 9311120 | 234 | 1127 | 25 | 3 | 2 |
| 118 | 9311121 | 250 | 1156 | 18 | 7 | 4 |
| 119 | 9311122 | 240 | 1240 | 25 | 4 | 2 |
| 120 | 9311123 | 267 | 1660 | 33 | 2 | 2 |
| 121 | 9311124 | 250 | 1321 | 10 | 7 | 1 |
| 122 | 9311125 | 271 | 1462 | 15 | 10 | 2 |
| 123 | 9311126 | 318 | 1504 | 16 | 5 | 1 |
| 124 | 9311127 | 294 | 1478 | 30 | 6 | 2 |
| 125 | 9311128 | 405 | 2255 | 32 | 1 | 2 |
| 126 | 9311129 | 203 | 767 | 8 | 8 | 2 |
| 127 | 9311130 | 239 | 1071 | 29 | 8 | 3 |
| 128 | 9311131 | 351 | 1790 | 35 | 8 | 4 |
| 129 | 9311132 | 265 | 1211 | 25 | 2 | 3 |
| 130 | 9311133 | 253 | 1298 | 22 | 3 | 3 |
| 131 | 9311134 | 310 | 1407 | 30 | 9 | 4 |
| 132 | 9311135 | 280 | 1203 | 20 | 2 | 4 |
| 133 | 9311136 | 273 | 1183 | 14 | 3 | 2 |
| 134 | 9311137 | 266 | 956 | 14 | 3 | 2 |
| 135 | 9311138 | 284 | 1383 | 28 | 6 | 3 |
| 136 | 9311139 | 264 | 1191 | 23 | 9 | 2 |
| 137 | 9311140 | 319 | 2023 | 39 | 2 | 2 |
| 138 | 9311141 | 236 | 1256 | 19 | 5 | 4 |
| 139 | 9311142 | 265 | 1397 | 19 | 3 | 2 |
| 140 | 9311143 | 246 | 1261 | 25 | 2 | 5 |
| 141 | 9311144 | 232 | 1057 | 29 | 7 | 4 |
| 142 | 9311145 | 232 | 1127 | 21 | 10 | 4 |
| 143 | 9311146 | 282 | 1369 | 22 | 2 | 3 |
| 144 | 9311147 | 282 | 1362 | 34 | 4 | 3 |
| 145 | 9311148 | 341 | 2086 | 35 | 6 | 2 |
| 146 | 9311149 | 300 | 1475 | 33 | 2 | 1 |
| 147 | 9311150 | 273 | 1318 | 26 | 8 | 1 |
| 148 | 9311151 | 251 | 1402 | 34 | 2 | 3 |
| 149 | 9311152 | 286 | 1391 | 28 | 8 | 3 |
| 150 | 9311153 | 302 | 1777 | 30 | 6 | 4 |
| 151 | 9311154 | 289 | 1394 | 18 | 8 | 2 |
| 152 | 9311155 | 246 | 1344 | 32 | 6 | 3 |
| 153 | 9311156 | 272 | 1202 | 28 | 5 | 3 |
| 154 | 9311157 | 296 | 1437 | 24 | 2 | 3 |
| 155 | 9311158 | 238 | 1096 | 24 | 7 | 1 |
| 156 | 9311159 | 219 | 875 | 14 | 3 | 2 |
| 157 | 9311160 | 257 | 1209 | 25 | 9 | 4 |
| 158 | 9311161 | 223 | 941 | 12 | 7 | 0 |
| 159 | 9311162 | 230 | 1107 | 19 | 5 | 3 |
| 160 | 9311163 | 346 | 2282 | 27 | 3 | 3 |
| 161 | 9311164 | 246 | 1404 | 33 | 5 | 0 |
| 162 | 9311165 | 276 | 1624 | 33 | 5 | 3 |
| 163 | 9311166 | 276 | 1255 | 27 | 9 | 3 |
| 164 | 9311167 | 262 | 1584 | 30 | 6 | 2 |
| 165 | 9311168 | 330 | 1857 | 31 | 4 | 4 |
| 166 | 9311169 | 247 | 1582 | 39 | 6 | 2 |
| 167 | 9311170 | 226 | 1360 | 23 | 1 | 3 |
| 168 | 9311171 | 263 | 1419 | 23 | 4 | 1 |
| 169 | 9311172 | 270 | 1129 | 29 | 5 | 3 |
| 170 | 9311173 | 254 | 1540 | 35 | 7 | 2 |
| 171 | 9311174 | 328 | 2080 | 28 | 4 | 1 |
| 172 | 9311175 | 218 | 1231 | 19 | 4 | 3 |
| 173 | 9311176 | 211 | 1001 | 17 | 2 | 1 |
| 174 | 9311177 | 243 | 1285 | 22 | 14 | 2 |
| 175 | 9311178 | 243 | 1122 | 14 | 3 | 3 |
| 176 | 9311179 | 250 | 1217 | 23 | 5 | 1 |
| 177 | 9311180 | 241 | 1344 | 32 | 4 | 1 |
| 178 | 9311181 | 271 | 1465 | 30 | 4 | 2 |
| 179 | 9311182 | 283 | 1504 | 25 | 8 | 2 |
| 180 | 9311183 | 217 | 1161 | 25 | 2 | 3 |
| 181 | 9311184 | 281 | 1524 | 23 | 7 | 2 |
| 182 | 9311185 | 263 | 1397 | 19 | 4 | 2 |
| 183 | 9311186 | 310 | 1744 | 22 | 7 | 1 |
| 184 | 9311187 | 275 | 1356 | 40 | 8 | 3 |
| 185 | 9311188 | 385 | 2155 | 19 | 15 | 3 |
| 186 | 9311189 | 310 | 1852 | 21 | 4 | 3 |
| 187 | 9311190 | 249 | 1120 | 14 | 6 | 3 |
| 188 | 9311191 | 288 | 1675 | 14 | 15 | 3 |
| 189 | 9311192 | 303 | 1826 | 33 | 3 | 3 |
| 190 | 9311193 | 256 | 1523 | 29 | 3 | 3 |
| 191 | 9311194 | 288 | 1762 | 28 | 4 | 2 |
| 192 | 9311195 | 295 | 2025 | 23 | 16 | 4 |
| 193 | 9311196 | 315 | 1856 | 32 | 7 | 1 |
| 194 | 9311197 | 250 | 1308 | 18 | 3 | 1 |
| 195 | 9311198 | 245 | 1094 | 18 | 14 | 2 |
| 196 | 9311199 | 288 | 1555 | 32 | 11 | 1 |
| 197 | 9311200 | 290 | 1582 | 26 | 7 | 4 |
| 198 | 9311201 | 239 | 1154 | 17 | 9 | 2 |
| 199 | 9311202 | 315 | 2052 | 28 | 5 | 0 |
| 200 | 9311203 | 322 | 1629 | 27 | 2 | 5 |
| 201 | 9311204 | 335 | 1888 | 24 | 3 | 3 |
| 202 | 9311205 | 337 | 1938 | 38 | 5 | 1 |
| 203 | 9311206 | 270 | 1529 | 24 | 19 | 1 |
| 204 | 9311207 | 340 | 1922 | 18 | 7 | 3 |
| 205 | 9311208 | 267 | 1377 | 26 | 4 | 1 |
| 206 | 9311209 | 270 | 789 | 26 | 2 | 6 |
| 207 | 9311210 | 247 | 1163 | 22 | 3 | 2 |
| 208 | 9311211 | 277 | 1501 | 34 | 8 | 2 |
| 209 | 9311212 | 370 | 2203 | 36 | 5 | 2 |
| 210 | 9311213 | 357 | 1871 | 36 | 6 | 2 |
| 211 | 9311214 | 284 | 1520 | 30 | 7 | 3 |
| 212 | 9311215 | 232 | 1208 | 24 | 19 | 3 |
| 213 | 9311216 | 295 | 1355 | 27 | 9 | 3 |
| 214 | 9311217 | 318 | 1693 | 27 | 8 | 1 |
| 215 | 9311218 | 307 | 1883 | 19 | 6 | 2 |
| 216 | 9311219 | 285 | 1340 | 28 | 18 | 3 |
| 217 | 9311220 | 314 | 1991 | 35 | 4 | 1 |
| 218 | 9311221 | 251 | 1470 | 26 | 3 | 2 |
| 219 | 9311222 | 208 | 759 | 8 | 4 | 2 |
| 220 | 9311223 | 311 | 1755 | 25 | 10 | 2 |
| 221 | 9311224 | 245 | 1342 | 8 | 6 | 2 |
| 222 | 9311225 | 256 | 1463 | 18 | 9 | 4 |
| 223 | 9311226 | 316 | 1767 | 24 | 6 | 4 |
| 224 | 9311227 | 258 | 1170 | 18 | 2 | 2 |
| 225 | 9311228 | 357 | 1809 | 34 | 6 | 5 |
| 226 | 9311229 | 263 | 1422 | 35 | 9 | 2 |
| 227 | 9311230 | 272 | 1305 | 17 | 3 | 2 |
| 228 | 9311231 | 235 | 803 | 21 | 6 | 5 |
| 229 | 9311232 | 363 | 1878 | 39 | 5 | 5 |
| 230 | 9311233 | 294 | 1466 | 32 | 3 | 2 |
| 231 | 9311234 | 266 | 1299 | 14 | 9 | 2 |
| 232 | 9311235 | 281 | 1614 | 32 | 6 | 2 |
| 233 | 9311236 | 297 | 1541 | 33 | 5 | 3 |
| 234 | 9311237 | 308 | 1617 | 38 | 3 | 3 |
| 235 | 9311238 | 254 | 1126 | 19 | 4 | 3 |
| 236 | 9311239 | 293 | 1225 | 17 | 4 | 2 |
| 237 | 9311240 | 266 | 1455 | 14 | 7 | 3 |
| 238 | 9311241 | 244 | 989 | 20 | 13 | 3 |
| 239 | 9311242 | 374 | 1873 | 39 | 2 | 2 |
| 240 | 9311243 | 249 | 1164 | 15 | 3 | 2 |
| 241 | 9311244 | 262 | 1198 | 21 | 8 | 4 |
| 242 | 9311245 | 226 | 1066 | 30 | 2 | 3 |
| 243 | 9311246 | 268 | 1351 | 22 | 2 | 3 |
| 244 | 9311247 | 357 | 2133 | 33 | 3 | 3 |
| 245 | 9311248 | 256 | 1451 | 30 | 5 | 4 |
| 246 | 9311249 | 231 | 1148 | 14 | 8 | 4 |
| 247 | 9311250 | 338 | 2108 | 59 | 6 | 3 |
| 248 | 9311251 | 287 | 1422 | 38 | 4 | 4 |
| 249 | 9311252 | 216 | 1030 | 17 | 0 | 3 |
| 250 | 9311253 | 365 | 2043 | 42 | 8 | 3 |
| 251 | 9311254 | 240 | 1116 | 19 | 6 | 2 |
| 252 | 9311255 | 266 | 1073 | 26 | 6 | 4 |
| 253 | 9311256 | 260 | 1510 | 29 | 2 | 3 |
| 254 | 9311257 | 266 | 1254 | 26 | 4 | 3 |
| 255 | 9311258 | 317 | 1718 | 27 | 3 | 4 |
| 256 | 9311259 | 479 | 2989 | 56 | 2 | 5 |
| 257 | 9311260 | 252 | 1175 | 22 | 1 | 2 |
| 258 | 9311261 | 322 | 1916 | 36 | 8 | 0 |
| 259 | 9311262 | 285 | 1522 | 22 | 4 | 1 |
| 260 | 9311263 | 289 | 1429 | 26 | 5 | 3 |
| 261 | 9311264 | 277 | 1434 | 13 | 2 | 1 |
| 262 | 9311265 | 278 | 1432 | 32 | 13 | 5 |
| 263 | 9311266 | 246 | 1028 | 22 | 4 | 1 |
| 264 | 9311267 | 224 | 1131 | 26 | 8 | 2 |
| 265 | 9311268 | 316 | 1549 | 18 | 7 | 1 |
| 266 | 9311269 | 235 | 1042 | 18 | 8 | 4 |
| 267 | 9311270 | 267 | 1338 | 20 | 3 | 2 |
| 268 | 9311271 | 236 | 1431 | 27 | 5 | 3 |
| 269 | 9311272 | 245 | 1136 | 17 | 3 | 3 |
| 270 | 9311273 | 206 | 1007 | 26 | 5 | 2 |
| 271 | 9311274 | 245 | 1321 | 30 | 3 | 3 |
| 272 | 9311275 | 268 | 1054 | 17 | 3 | 1 |
| 273 | 9311276 | 304 | 1712 | 32 | 5 | 2 |
| 274 | 9311277 | 262 | 1640 | 21 | 6 | 2 |
| 275 | 9311278 | 281 | 1769 | 34 | 11 | 4 |
| 276 | 9311279 | 500 | 3158 | 40 | 13 | 3 |
| 277 | 9311280 | 236 | 1302 | 22 | 7 | 4 |
| 278 | 9311281 | 276 | 1367 | 30 | 9 | 4 |
| 279 | 9311282 | 287 | 1612 | 36 | 6 | 1 |
| 280 | 9311283 | 381 | 2538 | 48 | 4 | 2 |
| 281 | 9311284 | 237 | 799 | 13 | 6 | 2 |
| 282 | 9311285 | 225 | 1461 | 26 | 7 | 2 |
| 283 | 9311286 | 238 | 1101 | 21 | 5 | 1 |
| 284 | 9311287 | 275 | 1432 | 33 | 3 | 2 |
| 285 | 9311288 | 383 | 2219 | 34 | 6 | 1 |
| 286 | 9311289 | 262 | 1441 | 13 | 8 | 2 |
| 287 | 9311290 | 289 | 1900 | 31 | 8 | 2 |
| 288 | 9311291 | 232 | 1139 | 27 | 7 | 5 |
| 289 | 9311292 | 323 | 1968 | 33 | 4 | 2 |
| 290 | 9311293 | 351 | 1828 | 22 | 3 | 3 |
| 291 | 9311294 | 324 | 2150 | 18 | 8 | 1 |
| 292 | 9311295 | 281 | 1421 | 18 | 2 | 2 |
| 293 | 9311296 | 278 | 1377 | 15 | 6 | 2 |
| 294 | 9311297 | 250 | 1406 | 23 | 6 | 3 |
| 295 | 9311298 | 318 | 1706 | 34 | 1 | 3 |
| 296 | 9311299 | 480 | 3124 | 33 | 13 | 3 |
| 297 | 9311300 | 274 | 1095 | 18 | 12 | 4 |
| 298 | 9311301 | 264 | 1497 | 19 | 5 | 2 |
| 299 | 9311302 | 280 | 1350 | 31 | 11 | 2 |
| 300 | 9311303 | 268 | 1591 | 24 | 4 | 3 |
| 301 | 9311304 | 248 | 1273 | 17 | 8 | 1 |
| 302 | 9311305 | 251 | 1304 | 16 | 8 | 3 |
| 303 | 9311306 | 287 | 1716 | 28 | 18 | 3 |
| 304 | 9311307 | 272 | 1023 | 14 | 1 | 3 |
| 305 | 9311308 | 311 | 1075 | 18 | 7 | 4 |
| 306 | 9311309 | 335 | 1677 | 29 | 22 | 4 |
| 307 | 9311310 | 260 | 1359 | 22 | 3 | 1 |
| 308 | 9311311 | 382 | 2234 | 43 | 10 | 3 |
| 309 | 9311312 | 281 | 1397 | 22 | 3 | 4 |
| 310 | 9311313 | 258 | 1303 | 24 | 10 | 4 |
| 311 | 9311314 | 264 | 1240 | 17 | 2 | 2 |
| 312 | 9311315 | 299 | 1536 | 37 | 4 | 4 |
| 313 | 9311316 | 299 | 1685 | 37 | 14 | 2 |
| 314 | 9311317 | 261 | 1305 | 22 | 2 | 1 |
| 315 | 9311318 | 259 | 1106 | 19 | 4 | 3 |
| 316 | 9311319 | 227 | 1163 | 23 | 5 | 3 |
| 317 | 9311320 | 269 | 1227 | 21 | 8 | 2 |
| 318 | 9311321 | 343 | 1951 | 28 | 4 | 1 |
| 319 | 9311322 | 271 | 1121 | 15 | 12 | 2 |
| 320 | 9311323 | 199 | 980 | 11 | 6 | 3 |
| 321 | 9311324 | 340 | 1811 | 19 | 5 | 2 |
| 322 | 9311325 | 400 | 2298 | 28 | 8 | 2 |
| 323 | 9311326 | 267 | 1131 | 22 | 5 | 2 |
| 324 | 9311327 | 330 | 1667 | 29 | 6 | 2 |
| 325 | 9311328 | 205 | 1027 | 31 | 4 | 4 |
| 326 | 9311329 | 281 | 1457 | 20 | 8 | 2 |
| 327 | 9311330 | 275 | 1368 | 23 | 8 | 2 |
| 328 | 9311331 | 290 | 1334 | 39 | 5 | 3 |
| 329 | 9311332 | 260 | 1146 | 27 | 8 | 3 |
| 330 | 9311333 | 266 | 1168 | 19 | 18 | 3 |
| 331 | 9311334 | 276 | 1500 | 28 | 13 | 3 |
| 332 | 9311335 | 302 | 1465 | 27 | 7 | 2 |
| 333 | 9311336 | 305 | 1740 | 22 | 8 | 1 |
| 334 | 9311337 | 208 | 1040 | 19 | 4 | 1 |
| 335 | 9311338 | 323 | 1833 | 43 | 8 | 3 |
| 336 | 9311339 | 359 | 2078 | 30 | 0 | 4 |
| 337 | 9311340 | 235 | 1127 | 26 | 0 | 4 |
| 338 | 9311341 | 326 | 1926 | 34 | 5 | 3 |
| 339 | 9311342 | 200 | 891 | 21 | 9 | 1 |
| 340 | 9311343 | 314 | 1448 | 31 | 3 | 4 |
| 341 | 9311344 | 248 | 1099 | 21 | 5 | 2 |
| 342 | 9311345 | 254 | 1082 | 17 | 2 | 2 |
| 343 | 9311346 | 256 | 1127 | 25 | 3 | 2 |
| 344 | 9311347 | 216 | 965 | 26 | 9 | 3 |
| 345 | 9311348 | 267 | 1404 | 22 | 8 | 4 |
| 346 | 9311349 | 232 | 1123 | 14 | 8 | 3 |
| 347 | 9311350 | 260 | 1279 | 22 | 5 | 5 |
| 348 | 9311351 | 266 | 1243 | 20 | 5 | 2 |
| 349 | 9311352 | 211 | 863 | 25 | 4 | 2 |
| 350 | 9311353 | 295 | 1223 | 20 | 2 | 2 |
| 351 | 9311354 | 314 | 1653 | 26 | 7 | 3 |
| 352 | 9311355 | 217 | 739 | 15 | 1 | 4 |
| 353 | 9311356 | 285 | 1410 | 22 | 6 | 2 |
| 354 | 9311357 | 257 | 1439 | 23 | 4 | 4 |
| 355 | 9311358 | 266 | 1271 | 32 | 10 | 4 |
| 356 | 9311359 | 216 | 869 | 17 | 3 | 2 |
| 357 | 9311360 | 281 | 1288 | 28 | 4 | 4 |
| 358 | 9311361 | 345 | 1966 | 37 | 3 | 4 |
| 359 | 9311362 | 248 | 1044 | 25 | 5 | 3 |
| 360 | 9311363 | 324 | 1565 | 30 | 7 | 3 |
| 361 | 9311364 | 262 | 1276 | 22 | 10 | 4 |
| 362 | 9311365 | 263 | 1581 | 20 | 3 | 3 |
| 363 | 9311366 | 267 | 1123 | 19 | 9 | 4 |
| 364 | 9311367 | 335 | 1518 | 24 | 3 | 2 |
| 365 | 9311368 | 330 | 1757 | 33 | 7 | 4 |
| 366 | 9311369 | 291 | 1390 | 26 | 2 | 2 |
| 367 | 9311370 | 319 | 1486 | 29 | 1 | 5 |
| 368 | 9311371 | 299 | 1863 | 32 | 6 | 1 |
| 369 | 9311372 | 250 | 1392 | 19 | 6 | 1 |
| 370 | 9311373 | 267 | 1394 | 30 | 3 | 3 |
| 371 | 9311374 | 233 | 1254 | 17 | 6 | 2 |
| 372 | 9311375 | 333 | 2018 | 24 | 12 | 2 |
| 373 | 9311376 | 286 | 1509 | 22 | 5 | 1 |
| 374 | 9311377 | 260 | 1350 | 26 | 6 | 1 |
| 375 | 9311378 | 308 | 1542 | 35 | 5 | 3 |
| 376 | 9311379 | 200 | 923 | 10 | 5 | 2 |
| 377 | 9311380 | 271 | 1584 | 19 | 5 | 0 |
| 378 | 9311381 | 301 | 1841 | 24 | 6 | 0 |
| 379 | 9311382 | 281 | 1408 | 22 | 4 | 3 |
| 380 | 9311383 | 320 | 1704 | 29 | 8 | 2 |
| 381 | 9311384 | 275 | 1765 | 18 | 13 | 1 |
| 382 | 9311385 | 279 | 1307 | 24 | 3 | 4 |
| 383 | 9311386 | 301 | 1765 | 27 | 6 | 2 |
| 384 | 9311387 | 212 | 1121 | 23 | 7 | 4 |
| 385 | 9311388 | 352 | 1560 | 32 | 4 | 3 |
| 386 | 9311389 | 317 | 1579 | 33 | 3 | 2 |
| 387 | 9311390 | 280 | 1152 | 22 | 3 | 1 |
| 388 | 9311391 | 244 | 1128 | 20 | 2 | 3 |
| 389 | 9311392 | 276 | 1591 | 30 | 3 | 4 |
| 390 | 9311393 | 221 | 1055 | 21 | 7 | 4 |
| 391 | 9311394 | 275 | 1515 | 21 | 3 | 2 |
| 392 | 9311395 | 270 | 1199 | 32 | 2 | 2 |
| 393 | 9311396 | 264 | 1470 | 11 | 9 | 3 |
| 394 | 9311397 | 251 | 1267 | 20 | 3 | 3 |
| 395 | 9311398 | 243 | 1224 | 22 | 5 | 1 |
| 396 | 9311399 | 255 | 1314 | 22 | 4 | 3 |
| 397 | 9311400 | 326 | 1581 | 32 | 6 | 4 |
| 398 | 9311401 | 245 | 1242 | 18 | 1 | 1 |
| 399 | 9311402 | 302 | 1708 | 23 | 4 | 2 |
| 400 | 9311403 | 332 | 1828 | 36 | 12 | 2 |
| 401 | 9311404 | 296 | 1850 | 31 | 4 | 2 |
| 402 | 9311405 | 241 | 1360 | 26 | 3 | 2 |
| 403 | 9311406 | 263 | 1408 | 13 | 13 | 1 |
| 404 | 9311407 | 324 | 1853 | 24 | 9 | 5 |
| 405 | 9311408 | 251 | 1222 | 27 | 8 | 1 |
| 406 | 9311409 | 323 | 1899 | 38 | 10 | 1 |
| 407 | 9311410 | 279 | 1473 | 23 | 14 | 2 |
| 408 | 9311411 | 341 | 1634 | 37 | 7 | 4 |
| 409 | 9311412 | 304 | 1262 | 23 | 4 | 3 |
| 410 | 9311413 | 253 | 1456 | 22 | 1 | 1 |
| 411 | 9311414 | 311 | 1692 | 21 | 12 | 2 |
| 412 | 9311415 | 373 | 1995 | 42 | 8 | 3 |
| 413 | 9311416 | 320 | 1880 | 21 | 10 | 2 |
| 414 | 9311417 | 289 | 1206 | 26 | 5 | 5 |
| 415 | 9311418 | 244 | 1244 | 32 | 8 | 4 |
| 416 | 9311419 | 224 | 889 | 16 | 12 | 3 |
| 417 | 9311420 | 241 | 984 | 24 | 7 | 2 |
| 418 | 9311421 | 280 | 1203 | 30 | 4 | 5 |
| 419 | 9311422 | 289 | 1386 | 29 | 6 | 4 |
| 420 | 9311423 | 282 | 1237 | 27 | 6 | 3 |
| 421 | 9311424 | 257 | 1247 | 19 | 3 | 2 |
| 422 | 9311425 | 242 | 1191 | 12 | 2 | 1 |
| 423 | 9311426 | 302 | 1512 | 23 | 7 | 3 |
| 424 | 9311427 | 244 | 1041 | 24 | 1 | 3 |
| 425 | 9311428 | 269 | 1144 | 31 | 6 | 3 |
| 426 | 9311429 | 263 | 1368 | 18 | 2 | 2 |
| 427 | 9311430 | 281 | 1343 | 27 | 3 | 3 |
| 428 | 9311431 | 306 | 1931 | 26 | 6 | 1 |
| 429 | 9311432 | 240 | 1282 | 18 | 13 | 1 |
| 430 | 9311433 | 267 | 1362 | 35 | 14 | 3 |
| 431 | 9311434 | 336 | 1920 | 31 | 12 | 3 |
| 432 | 9311435 | 334 | 1723 | 18 | 7 | 2 |
| 433 | 9311436 | 256 | 1266 | 16 | 15 | 1 |
| 434 | 9311437 | 291 | 1518 | 36 | 9 | 3 |
| 435 | 9311438 | 245 | 1431 | 6 | 7 | 2 |
| 436 | 9311439 | 377 | 1911 | 33 | 2 | 2 |
| 437 | 9311440 | 192 | 855 | 10 | 5 | 1 |
| 438 | 9311441 | 268 | 1421 | 29 | 8 | 4 |
| 439 | 9311442 | 240 | 1098 | 26 | 8 | 4 |
| 440 | 9311443 | 279 | 1580 | 34 | 4 | 3 |
| 441 | 9311444 | 279 | 1530 | 28 | 3 | 3 |
| 442 | 9311445 | 344 | 1792 | 44 | 7 | 4 |
| 443 | 9311446 | 290 | 1353 | 30 | 6 | 3 |
| 444 | 9311447 | 281 | 1305 | 28 | 3 | 5 |
| 445 | 9311448 | 286 | 1535 | 28 | 7 | 2 |
| 446 | 9311449 | 293 | 1659 | 26 | 4 | 5 |
| 447 | 9311450 | 320 | 1476 | 19 | 9 | 2 |
| 448 | 9311451 | 329 | 1776 | 25 | 9 | 2 |
| 449 | 9311452 | 295 | 1470 | 21 | 6 | 1 |
| 450 | 9311453 | 261 | 1163 | 25 | 3 | 4 |
| 451 | 9311454 | 277 | 1796 | 36 | 6 | 3 |
| 452 | 9311455 | 289 | 1255 | 26 | 2 | 4 |
| 453 | 9311456 | 296 | 1427 | 33 | 7 | 3 |
| 454 | 9311457 | 248 | 1393 | 27 | 2 | 4 |
| 455 | 9311458 | 266 | 1346 | 36 | 11 | 4 |
| 456 | 9311459 | 309 | 1415 | 28 | 7 | 3 |
| 457 | 9311460 | 241 | 1241 | 26 | 5 | 3 |
| 458 | 9311461 | 324 | 1322 | 32 | 9 | 4 |
| 459 | 9311462 | 228 | 972 | 28 | 3 | 4 |
| 460 | 9311463 | 247 | 1091 | 14 | 7 | 2 |
| 461 | 9311464 | 293 | 1559 | 34 | 10 | 3 |
| 462 | 9311465 | 261 | 1262 | 36 | 7 | 4 |
| 463 | 9311466 | 294 | 1731 | 23 | 7 | 3 |
| 464 | 9311467 | 292 | 1433 | 26 | 2 | 4 |
| 465 | 9311468 | 245 | 1273 | 24 | 6 | 2 |
| 466 | 9311469 | 247 | 1056 | 15 | 3 | 3 |
| 467 | 9311470 | 254 | 1176 | 24 | 4 | 2 |
| 468 | 9311471 | 250 | 1252 | 19 | 3 | 4 |
| 469 | 9311472 | 307 | 1692 | 37 | 5 | 3 |
| 470 | 9311473 | 271 | 1409 | 21 | 4 | 3 |
| 471 | 9311474 | 266 | 1199 | 18 | 5 | 2 |
| 472 | 9311475 | 267 | 1280 | 28 | 2 | 1 |
| 473 | 9311476 | 265 | 1700 | 25 | 4 | 3 |
| 474 | 9311477 | 342 | 2234 | 49 | 4 | 3 |
| 475 | 9311478 | 260 | 1445 | 25 | 3 | 3 |
| 476 | 9311479 | 252 | 1207 | 24 | 9 | 2 |
| 477 | 9311480 | 248 | 1018 | 20 | 3 | 1 |
| 478 | 9311481 | 273 | 1331 | 16 | 4 | 1 |
| 479 | 9311482 | 253 | 1325 | 25 | 4 | 1 |
| 480 | 9311483 | 277 | 1255 | 17 | 6 | 2 |
| 481 | 9311484 | 236 | 1122 | 27 | 4 | 1 |
| 482 | 9311485 | 289 | 1752 | 35 | 0 | 3 |
| 483 | 9311486 | 293 | 1354 | 24 | 15 | 3 |
| 484 | 9311487 | 300 | 1803 | 32 | 2 | 2 |
| 485 | 9311488 | 240 | 1300 | 25 | 7 | 3 |
| 486 | 9311489 | 239 | 1001 | 13 | 10 | 0 |
| 487 | 9311490 | 324 | 2078 | 35 | 2 | 0 |
| 488 | 9311491 | 170 | 525 | 8 | 9 | 2 |
| 489 | 9311492 | 364 | 2077 | 25 | 9 | 2 |
| 490 | 9311493 | 299 | 1866 | 34 | 6 | 3 |
| 491 | 9311494 | 326 | 1696 | 37 | 2 | 4 |
| 492 | 9311495 | 291 | 1652 | 30 | 7 | 3 |
| 493 | 9311496 | 354 | 2128 | 45 | 7 | 2 |
| 494 | 9311497 | 268 | 1277 | 27 | 8 | 3 |
| 495 | 9311498 | 362 | 2226 | 47 | 6 | 4 |
| 496 | 9311499 | 271 | 1411 | 20 | 2 | 3 |
| 497 | 9311500 | 253 | 1457 | 23 | 2 | 2 |
| 498 | 9311501 | 232 | 916 | 13 | 3 | 1 |
| 499 | 9311502 | 290 | 1672 | 26 | 2 | 1 |
| 500 | 9311503 | 259 | 1463 | 28 | 0 | 3 |
| 501 | 9311504 | 260 | 1421 | 22 | 3 | 2 |
| 502 | 9311505 | 272 | 1529 | 21 | 8 | 1 |
| 503 | 9311506 | 247 | 1245 | 8 | 4 | 1 |
| 504 | 9311507 | 243 | 1108 | 21 | 7 | 3 |
| 505 | 9311508 | 233 | 1158 | 24 | 10 | 3 |
| 506 | 9311509 | 307 | 1905 | 25 | 7 | 1 |
| 507 | 9311510 | 236 | 1321 | 20 | 8 | 2 |
| 508 | 9311511 | 264 | 1440 | 24 | 3 | 1 |
| 509 | 9311512 | 283 | 1607 | 19 | 5 | 1 |
| 510 | 9311513 | 262 | 1182 | 16 | 5 | 1 |
| 511 | 9311514 | 233 | 1223 | 16 | 5 | 2 |
| 512 | 9311515 | 337 | 1666 | 25 | 4 | 3 |
| 513 | 9311516 | 332 | 2110 | 21 | 18 | 2 |
| 514 | 9311517 | 358 | 1664 | 41 | 9 | 4 |
| 515 | 9311518 | 332 | 2150 | 36 | 3 | 2 |
| 516 | 9311519 | 294 | 1227 | 13 | 2 | 3 |
| 517 | 9311520 | 257 | 1408 | 14 | 3 | 1 |
| 518 | 9311521 | 234 | 1114 | 28 | 6 | 4 |
| 519 | 9311522 | 287 | 1085 | 20 | 2 | 2 |
| 520 | 9311523 | 277 | 1447 | 22 | 5 | 1 |
| 521 | 9311524 | 275 | 1484 | 26 | 8 | 2 |
| 522 | 9311525 | 262 | 1312 | 24 | 7 | 2 |
| 523 | 9311526 | 226 | 1250 | 6 | 4 | 2 |
| 524 | 9311527 | 334 | 1707 | 37 | 4 | 2 |
| 525 | 9311528 | 303 | 1855 | 36 | 7 | 3 |
| 526 | 9311529 | 349 | 2136 | 28 | 9 | 2 |
| 527 | 9311530 | 276 | 1415 | 25 | 8 | 2 |
| 528 | 9311531 | 275 | 1544 | 23 | 2 | 1 |
| 529 | 9311532 | 265 | 1217 | 20 | 2 | 1 |
| 530 | 9311533 | 260 | 1354 | 13 | 5 | 2 |
| 531 | 9311534 | 276 | 1217 | 16 | 4 | 4 |
| 532 | 9311535 | 259 | 1393 | 25 | 3 | 2 |
| 533 | 9311536 | 302 | 1784 | 25 | 2 | 3 |
| 534 | 9311537 | 260 | 994 | 19 | 2 | 1 |
| 535 | 9311538 | 391 | 2619 | 30 | 10 | 3 |
| 536 | 9311539 | 220 | 937 | 15 | 5 | 1 |
| 537 | 9311540 | 391 | 2338 | 43 | 7 | 3 |
| 538 | 9311541 | 286 | 1734 | 23 | 1 | 1 |
| 539 | 9311542 | 270 | 1270 | 13 | 11 | 4 |
| 540 | 9311543 | 224 | 1033 | 17 | 3 | 3 |
| 541 | 9311544 | 234 | 1063 | 26 | 1 | 5 |
| 542 | 9311545 | 269 | 1203 | 25 | 9 | 2 |
| 543 | 9311546 | 257 | 1373 | 24 | 3 | 0 |
| 544 | 9311547 | 278 | 1301 | 18 | 4 | 3 |
| 545 | 9311548 | 239 | 986 | 21 | 2 | 4 |
| 546 | 9311549 | 258 | 1415 | 27 | 3 | 3 |
| 547 | 9311550 | 302 | 1903 | 25 | 12 | 2 |
| 548 | 9311551 | 272 | 1473 | 30 | 5 | 4 |
| 549 | 9311552 | 284 | 1356 | 33 | 4 | 3 |
| 550 | 9311553 | 273 | 1085 | 12 | 6 | 1 |
| 551 | 9311554 | 318 | 1508 | 29 | 7 | 4 |
| 552 | 9311555 | 250 | 1203 | 28 | 0 | 5 |
| 553 | 9311556 | 241 | 1291 | 21 | 8 | 1 |
| 554 | 9311557 | 256 | 1009 | 27 | 5 | 5 |
| 555 | 9311558 | 306 | 1369 | 20 | 6 | 4 |
| 556 | 9311559 | 298 | 1631 | 30 | 5 | 2 |
| 557 | 9311560 | 285 | 1287 | 19 | 11 | 3 |
| 558 | 9311561 | 297 | 1368 | 19 | 6 | 2 |
| 559 | 9311562 | 262 | 1204 | 26 | 5 | 1 |
| 560 | 9311563 | 279 | 1587 | 32 | 12 | 2 |
| 561 | 9311564 | 366 | 2069 | 46 | 7 | 3 |
| 562 | 9311565 | 245 | 1179 | 24 | 2 | 2 |
| 563 | 9311566 | 246 | 1054 | 25 | 6 | 3 |
| 564 | 9311567 | 244 | 1021 | 21 | 2 | 3 |
| 565 | 9311568 | 254 | 1069 | 16 | 6 | 2 |
| 566 | 9311569 | 274 | 1383 | 28 | 5 | 1 |
| 567 | 9311570 | 262 | 1354 | 16 | 3 | 2 |
| 568 | 9311571 | 260 | 1162 | 23 | 8 | 4 |
| 569 | 9311572 | 240 | 1082 | 21 | 1 | 2 |
| 570 | 9311573 | 308 | 1910 | 35 | 4 | 1 |
| 571 | 9311574 | 264 | 1510 | 22 | 5 | 1 |
| 572 | 9311575 | 266 | 1264 | 27 | 6 | 3 |
| 573 | 9311576 | 285 | 1271 | 26 | 4 | 3 |
| 574 | 9311577 | 250 | 1396 | 19 | 11 | 2 |
| 575 | 9311578 | 266 | 1565 | 21 | 4 | 4 |
| 576 | 9311579 | 315 | 2022 | 38 | 11 | 4 |
| 577 | 9311580 | 271 | 1250 | 17 | 4 | 1 |
| 578 | 9311581 | 287 | 1291 | 24 | 12 | 4 |
| 579 | 9311582 | 265 | 1586 | 24 | 12 | 1 |
| 580 | 9311583 | 236 | 1289 | 24 | 4 | 3 |
| 581 | 9311584 | 274 | 1384 | 27 | 4 | 2 |
| 582 | 9311585 | 330 | 1861 | 44 | 14 | 5 |
| 583 | 9311586 | 203 | 808 | 14 | 5 | 1 |
| 584 | 9311587 | 239 | 1231 | 27 | 6 | 0 |
| 585 | 9311588 | 250 | 1084 | 17 | 8 | 4 |
| 586 | 9311589 | 335 | 1978 | 37 | 10 | 3 |
| 587 | 9311590 | 226 | 1033 | 22 | 10 | 3 |
| 588 | 9311591 | 289 | 1624 | 28 | 11 | 1 |
| 589 | 9311592 | 268 | 1343 | 25 | 6 | 1 |
| 590 | 9311593 | 226 | 1234 | 25 | 7 | 2 |
| 591 | 9311594 | 256 | 1338 | 18 | 8 | 1 |
| 592 | 9311595 | 364 | 2308 | 21 | 11 | 1 |
| 593 | 9311596 | 261 | 1447 | 26 | 1 | 3 |
| 594 | 9311597 | 316 | 2040 | 29 | 3 | 3 |
| 595 | 9311598 | 282 | 1579 | 17 | 6 | 1 |
| 596 | 9311599 | 281 | 1703 | 20 | 8 | 1 |
| 597 | 9311600 | 245 | 1571 | 17 | 7 | 0 |
| 598 | 9311601 | 276 | 1596 | 31 | 4 | 2 |
| 599 | 9311602 | 282 | 1510 | 37 | 8 | 1 |
| 600 | 9311603 | 247 | 1119 | 15 | 10 | 3 |
| 601 | 9311604 | 196 | 1097 | 16 | 2 | 2 |
| 602 | 9311605 | 317 | 1724 | 33 | 10 | 3 |
| 603 | 9311606 | 253 | 1484 | 21 | 3 | 2 |
| 604 | 9311607 | 271 | 1374 | 17 | 9 | 4 |
| 605 | 9311608 | 210 | 1055 | 19 | 6 | 2 |
| 606 | 9311609 | 309 | 1709 | 22 | 4 | 1 |
| 607 | 9311610 | 353 | 2183 | 28 | 2 | 1 |
| 608 | 9311611 | 500 | 3354 | 34 | 8 | 2 |
| 609 | 9311612 | 365 | 2279 | 39 | 12 | 2 |
| 610 | 9311613 | 244 | 1124 | 24 | 8 | 3 |
| 611 | 9311614 | 331 | 1711 | 33 | 19 | 4 |
| 612 | 9311615 | 270 | 1205 | 24 | 2 | 2 |
| 613 | 9311616 | 272 | 1541 | 30 | 7 | 5 |
| 614 | 9311617 | 243 | 1188 | 17 | 9 | 1 |
| 615 | 9311618 | 244 | 1272 | 24 | 4 | 3 |
| 616 | 9311619 | 329 | 1455 | 14 | 5 | 1 |
| 617 | 9311620 | 338 | 1700 | 22 | 8 | 2 |
| 618 | 9311621 | 363 | 2246 | 31 | 2 | 2 |
| 619 | 9311622 | 285 | 1752 | 23 | 6 | 4 |
| 620 | 9311623 | 319 | 1984 | 28 | 2 | 1 |
| 621 | 9311624 | 295 | 1633 | 19 | 4 | 2 |
| 622 | 9311625 | 258 | 1357 | 32 | 11 | 3 |
| 623 | 9311626 | 320 | 1422 | 33 | 6 | 3 |
| 624 | 9311627 | 354 | 2001 | 25 | 5 | 1 |
| 625 | 9311628 | 257 | 1393 | 18 | 3 | 0 |
| 626 | 9311629 | 271 | 1142 | 20 | 8 | 3 |
| 627 | 9311630 | 353 | 2180 | 23 | 3 | 1 |
| 628 | 9311631 | 254 | 1165 | 17 | 10 | 3 |
| 629 | 9311632 | 244 | 1097 | 27 | 6 | 1 |
| 630 | 9311633 | 287 | 1368 | 23 | 5 | 2 |
| 631 | 9311634 | 233 | 820 | 16 | 2 | 1 |
| 632 | 9311635 | 415 | 2189 | 33 | 6 | 1 |
| 633 | 9311636 | 268 | 1133 | 21 | 3 | 3 |
| 634 | 9311637 | 269 | 1278 | 13 | 2 | 4 |
| 635 | 9311638 | 365 | 1904 | 34 | 9 | 3 |
| 636 | 9311639 | 397 | 2074 | 38 | 4 | 4 |
| 637 | 9311640 | 285 | 1477 | 31 | 16 | 2 |
| 638 | 9311641 | 214 | 1149 | 23 | 4 | 3 |
| 639 | 9311642 | 285 | 1395 | 27 | 2 | 1 |
| 640 | 9311643 | 232 | 1352 | 26 | 3 | 3 |
| 641 | 9311644 | 266 | 1462 | 33 | 7 | 1 |
| 642 | 9311645 | 287 | 1364 | 24 | 8 | 5 |
| 643 | 9311646 | 259 | 1083 | 21 | 6 | 3 |
| 644 | 9311647 | 229 | 1139 | 23 | 6 | 4 |
| 645 | 9311648 | 349 | 2343 | 22 | 6 | 3 |
| 646 | 9311649 | 272 | 1377 | 21 | 2 | 2 |
| 647 | 9311650 | 272 | 1175 | 26 | 7 | 4 |
| 648 | 9311651 | 285 | 1769 | 33 | 4 | 2 |
| 649 | 9311652 | 339 | 1501 | 25 | 6 | 3 |
| 650 | 9311653 | 292 | 1416 | 31 | 6 | 1 |
| 651 | 9311654 | 223 | 1112 | 23 | 4 | 3 |
| 652 | 9311655 | 237 | 1056 | 12 | 4 | 2 |
| 653 | 9311656 | 251 | 985 | 18 | 5 | 3 |
| 654 | 9311657 | 314 | 1541 | 35 | 8 | 1 |
| 655 | 9311658 | 356 | 2140 | 30 | 0 | 3 |
| 656 | 9311659 | 263 | 1261 | 28 | 4 | 3 |
| 657 | 9311660 | 297 | 1842 | 25 | 10 | 2 |
| 658 | 9311661 | 264 | 1384 | 30 | 10 | 1 |
| 659 | 9311662 | 211 | 750 | 15 | 0 | 3 |
| 660 | 9311663 | 212 | 907 | 5 | 7 | 1 |
| 661 | 9311664 | 310 | 1437 | 32 | 12 | 5 |
| 662 | 9311665 | 336 | 1625 | 35 | 5 | 3 |
| 663 | 9311666 | 284 | 1466 | 24 | 4 | 2 |
| 664 | 9311667 | 318 | 1654 | 44 | 1 | 4 |
| 665 | 9311668 | 253 | 1177 | 28 | 3 | 2 |
| 666 | 9311669 | 271 | 1377 | 25 | 10 | 3 |
| 667 | 9311670 | 288 | 1200 | 28 | 3 | 6 |
| 668 | 9311671 | 314 | 1694 | 38 | 7 | 3 |
| 669 | 9311672 | 315 | 1240 | 22 | 4 | 3 |
| 670 | 9311673 | 239 | 1306 | 36 | 7 | 5 |
| 671 | 9311674 | 263 | 1234 | 35 | 2 | 2 |
| 672 | 9311675 | 270 | 1358 | 26 | 6 | 2 |
| 673 | 9311676 | 270 | 1187 | 15 | 6 | 2 |
| 674 | 9311677 | 261 | 1072 | 19 | 9 | 3 |
| 675 | 9311678 | 327 | 1668 | 35 | 7 | 3 |
| 676 | 9311679 | 294 | 1556 | 31 | 9 | 4 |
| 677 | 9311680 | 270 | 1244 | 16 | 5 | 5 |
| 678 | 9311681 | 309 | 1447 | 36 | 14 | 4 |
| 679 | 9311682 | 343 | 1678 | 34 | 5 | 3 |
| 680 | 9311683 | 336 | 2044 | 39 | 10 | 3 |
| 681 | 9311684 | 334 | 1811 | 33 | 9 | 2 |
| 682 | 9311685 | 331 | 1634 | 35 | 9 | 3 |
| 683 | 9311686 | 285 | 1755 | 25 | 2 | 1 |
| 684 | 9311687 | 320 | 1701 | 32 | 9 | 3 |
| 685 | 9311688 | 310 | 1851 | 29 | 7 | 2 |
| 686 | 9311689 | 228 | 1280 | 23 | 2 | 3 |
| 687 | 9311690 | 254 | 1374 | 30 | 2 | 2 |
| 688 | 9311691 | 251 | 1441 | 30 | 4 | 3 |
| 689 | 9311692 | 304 | 1624 | 26 | 1 | 2 |
| 690 | 9311693 | 247 | 1332 | 25 | 4 | 0 |
| 691 | 9311694 | 233 | 973 | 14 | 2 | 3 |
| 692 | 9311695 | 323 | 1888 | 24 | 14 | 0 |
| 693 | 9311696 | 313 | 1790 | 22 | 2 | 1 |
| 694 | 9311697 | 269 | 1477 | 21 | 7 | 1 |
| 695 | 9311698 | 295 | 1423 | 30 | 10 | 1 |
| 696 | 9311699 | 296 | 1824 | 18 | 4 | 2 |
| 697 | 9311700 | 353 | 2258 | 33 | 5 | 1 |
| 698 | 9311701 | 247 | 1355 | 18 | 7 | 1 |
| 699 | 9311702 | 283 | 1715 | 37 | 4 | 3 |
| 700 | 9311703 | 314 | 1766 | 44 | 4 | 5 |
| 701 | 9311704 | 280 | 1225 | 14 | 5 | 2 |
| 702 | 9311705 | 289 | 1896 | 29 | 9 | 2 |
| 703 | 9311706 | 348 | 1803 | 25 | 8 | 2 |
| 704 | 9311707 | 349 | 2318 | 15 | 1 | 0 |
| 705 | 9311708 | 232 | 941 | 8 | 7 | 2 |
| 706 | 9311709 | 334 | 1905 | 36 | 7 | 4 |
| 707 | 9311710 | 257 | 1368 | 16 | 2 | 2 |
| 708 | 9311711 | 281 | 1513 | 25 | 2 | 3 |
| 709 | 9311712 | 287 | 1597 | 33 | 7 | 5 |
| 710 | 9311713 | 340 | 1990 | 24 | 7 | 3 |
| 711 | 9311714 | 275 | 1486 | 22 | 6 | 4 |
| 712 | 9311715 | 264 | 1188 | 15 | 9 | 2 |
| 713 | 9311716 | 345 | 2161 | 35 | 6 | 3 |
| 714 | 9311717 | 334 | 1596 | 36 | 16 | 4 |
| 715 | 9311718 | 266 | 1345 | 23 | 6 | 3 |
| 716 | 9311719 | 298 | 1707 | 34 | 29 | 4 |
| 717 | 9311720 | 376 | 2108 | 54 | 8 | 5 |
| 718 | 9311721 | 497 | 3351 | 33 | 14 | 3 |
| 719 | 9311722 | 269 | 1598 | 20 | 5 | 1 |
| 720 | 9311723 | 251 | 1465 | 13 | 9 | 0 |
| 721 | 9311724 | 288 | 1450 | 20 | 5 | 2 |
| 722 | 9311725 | 197 | 886 | 13 | 7 | 3 |
| 723 | 9311726 | 428 | 2373 | 44 | 12 | 4 |
| 724 | 9311727 | 293 | 1603 | 25 | 7 | 4 |
| 725 | 9311728 | 320 | 1916 | 35 | 5 | 2 |
| 726 | 9311729 | 259 | 1328 | 18 | 1 | 1 |
| 727 | 9311730 | 251 | 1193 | 13 | 7 | 0 |
| 728 | 9311731 | 305 | 1461 | 19 | 5 | 2 |
| 729 | 9311732 | 262 | 1280 | 29 | 4 | 3 |
| 730 | 9311733 | 245 | 1193 | 20 | 6 | 3 |
| 731 | 9311734 | 336 | 1697 | 36 | 7 | 4 |
| 732 | 9311735 | 334 | 1944 | 39 | 3 | 3 |
| 733 | 9311736 | 349 | 1743 | 20 | 11 | 4 |
| 734 | 9311737 | 266 | 982 | 22 | 12 | 4 |
| 735 | 9311738 | 276 | 1363 | 26 | 7 | 2 |
| 736 | 9311739 | 312 | 1716 | 19 | 3 | 2 |
| 737 | 9311740 | 309 | 1601 | 19 | 12 | 2 |
| 738 | 9311741 | 290 | 1706 | 35 | 8 | 2 |
| 739 | 9311742 | 331 | 1756 | 23 | 6 | 2 |
| 740 | 9311743 | 348 | 1999 | 33 | 13 | 2 |
| 741 | 9311744 | 255 | 1154 | 19 | 3 | 0 |
| 742 | 9311745 | 266 | 1378 | 30 | 7 | 5 |
| 743 | 9311746 | 288 | 1371 | 22 | 9 | 3 |
| 744 | 9311747 | 240 | 1058 | 22 | 6 | 5 |
| 745 | 9311748 | 293 | 1697 | 22 | 7 | 2 |
| 746 | 9311749 | 244 | 946 | 19 | 10 | 4 |
| 747 | 9311750 | 274 | 1514 | 23 | 18 | 1 |
| 748 | 9311751 | 273 | 1345 | 28 | 5 | 4 |
| 749 | 9311752 | 296 | 1697 | 27 | 8 | 3 |
| 750 | 9311753 | 267 | 1579 | 17 | 7 | 1 |
| 751 | 9311754 | 262 | 1122 | 23 | 4 | 3 |
| 752 | 9311755 | 300 | 1148 | 22 | 9 | 4 |
| 753 | 9311756 | 307 | 2012 | 30 | 5 | 3 |
| 754 | 9311757 | 301 | 1538 | 23 | 8 | 2 |
| 755 | 9311758 | 289 | 1431 | 15 | 8 | 2 |
| 756 | 9311759 | 323 | 1496 | 33 | 9 | 3 |
| 757 | 9311760 | 257 | 1124 | 17 | 3 | 4 |
| 758 | 9311761 | 307 | 1580 | 37 | 7 | 5 |
| 759 | 9311762 | 379 | 2376 | 42 | 0 | 2 |
| 760 | 9311763 | 284 | 1467 | 21 | 5 | 4 |
| 761 | 9311764 | 291 | 1277 | 31 | 9 | 4 |
| 762 | 9311765 | 291 | 975 | 12 | 2 | 3 |
| 763 | 9311766 | 344 | 1924 | 41 | 5 | 4 |
| 764 | 9311767 | 402 | 2563 | 47 | 6 | 3 |
| 765 | 9311768 | 285 | 1643 | 23 | 7 | 1 |
| 766 | 9311769 | 265 | 1084 | 23 | 3 | 5 |
| 767 | 9311770 | 307 | 1374 | 28 | 3 | 4 |
| 768 | 9311771 | 325 | 1512 | 32 | 2 | 3 |
| 769 | 9311772 | 266 | 1407 | 31 | 10 | 1 |
| 770 | 9311773 | 250 | 1149 | 28 | 4 | 3 |
| 771 | 9311774 | 246 | 1161 | 15 | 4 | 3 |
| 772 | 9311775 | 268 | 1446 | 21 | 2 | 3 |
| 773 | 9311776 | 310 | 1830 | 33 | 15 | 3 |
| 774 | 9311777 | 269 | 1155 | 26 | 4 | 3 |
| 775 | 9311778 | 275 | 1638 | 19 | 2 | 1 |
| 776 | 9311779 | 284 | 1190 | 29 | 2 | 3 |
| 777 | 9311780 | 286 | 1364 | 35 | 13 | 1 |
| 778 | 9311781 | 248 | 1222 | 26 | 6 | 3 |
| 779 | 9311782 | 251 | 1108 | 20 | 1 | 2 |
| 780 | 9311783 | 272 | 1164 | 26 | 6 | 3 |
| 781 | 9311784 | 234 | 1482 | 22 | 5 | 1 |
| 782 | 9311785 | 329 | 1552 | 24 | 5 | 1 |
| 783 | 9311786 | 259 | 1293 | 24 | 3 | 3 |
| 784 | 9311787 | 291 | 1894 | 37 | 6 | 2 |
| 785 | 9311788 | 232 | 1438 | 24 | 4 | 1 |
| 786 | 9311789 | 279 | 1730 | 29 | 3 | 3 |
| 787 | 9311790 | 346 | 2071 | 35 | 5 | 3 |
| 788 | 9311791 | 291 | 1577 | 26 | 5 | 3 |
| 789 | 9311792 | 290 | 1571 | 31 | 10 | 3 |
| 790 | 9311793 | 385 | 2128 | 36 | 6 | 2 |
| 791 | 9311794 | 284 | 1622 | 20 | 3 | 1 |
| 792 | 9311795 | 471 | 3101 | 46 | 6 | 2 |
| 793 | 9311796 | 249 | 1324 | 28 | 2 | 1 |
| 794 | 9311797 | 264 | 1471 | 21 | 5 | 2 |
| 795 | 9311798 | 253 | 1261 | 23 | 4 | 2 |
| 796 | 9311799 | 275 | 1366 | 22 | 11 | 4 |
| 797 | 9311800 | 245 | 1440 | 24 | 2 | 3 |
| 798 | 9311801 | 221 | 1139 | 25 | 3 | 2 |
| 799 | 9311802 | 255 | 1494 | 28 | 7 | 2 |
| 800 | 9311803 | 227 | 1346 | 27 | 8 | 3 |
| 801 | 9311804 | 298 | 1628 | 34 | 7 | 5 |
| 802 | 9311805 | 265 | 1346 | 22 | 3 | 2 |
| 803 | 9311806 | 271 | 1435 | 11 | 5 | 1 |
| 804 | 9311807 | 365 | 2022 | 45 | 11 | 5 |
| 805 | 9311808 | 301 | 1853 | 32 | 7 | 6 |
| 806 | 9311809 | 242 | 1370 | 32 | 3 | 3 |
| 807 | 9311810 | 260 | 1533 | 20 | 3 | 1 |
| 808 | 9311811 | 266 | 1475 | 40 | 8 | 5 |
| 809 | 9311812 | 277 | 1744 | 27 | 4 | 2 |
| 810 | 9311813 | 235 | 1246 | 24 | 6 | 4 |
| 811 | 9311814 | 360 | 2330 | 34 | 8 | 2 |
| 812 | 9311815 | 228 | 1220 | 25 | 6 | 3 |
| 813 | 9311816 | 334 | 1986 | 24 | 6 | 2 |
| 814 | 9311817 | 303 | 1867 | 23 | 7 | 2 |
| 815 | 9311818 | 252 | 1270 | 25 | 7 | 2 |
| 816 | 9311819 | 310 | 1548 | 34 | 16 | 3 |
| 817 | 9311820 | 257 | 1210 | 12 | 2 | 0 |
| 818 | 9311821 | 364 | 2325 | 26 | 6 | 0 |
| 819 | 9311822 | 249 | 1146 | 24 | 4 | 3 |
| 820 | 9311823 | 311 | 1575 | 30 | 4 | 2 |
| 821 | 9311824 | 235 | 979 | 24 | 8 | 3 |
| 822 | 9311825 | 284 | 1376 | 25 | 5 | 2 |
| 823 | 9311826 | 252 | 1498 | 25 | 4 | 3 |
| 824 | 9311827 | 228 | 1018 | 19 | 6 | 3 |
| 825 | 9311828 | 270 | 1410 | 12 | 1 | 4 |
| 826 | 9311829 | 312 | 1604 | 34 | 8 | 3 |
| 827 | 9311830 | 281 | 1436 | 21 | 2 | 2 |
| 828 | 9311831 | 315 | 1463 | 30 | 7 | 2 |
| 829 | 9311832 | 307 | 1844 | 34 | 8 | 2 |
| 830 | 9311833 | 292 | 1390 | 34 | 5 | 3 |
| 831 | 9311834 | 300 | 1630 | 26 | 7 | 2 |
| 832 | 9311835 | 283 | 1428 | 26 | 10 | 2 |
| 833 | 9311836 | 330 | 1900 | 42 | 5 | 4 |
| 834 | 9311837 | 260 | 1121 | 19 | 11 | 3 |
| 835 | 9311838 | 364 | 2033 | 36 | 6 | 5 |
| 836 | 9311839 | 258 | 1237 | 21 | 12 | 3 |
| 837 | 9311840 | 262 | 1429 | 36 | 4 | 4 |
| 838 | 9311841 | 343 | 1890 | 24 | 5 | 3 |
| 839 | 9311842 | 264 | 1251 | 15 | 7 | 3 |
| 840 | 9311843 | 257 | 1201 | 34 | 6 | 3 |
| 841 | 9311844 | 249 | 1078 | 19 | 7 | 3 |
| 842 | 9311845 | 250 | 1387 | 13 | 5 | 5 |
| 843 | 9311846 | 224 | 961 | 17 | 11 | 3 |
| 844 | 9311847 | 246 | 1248 | 21 | 1 | 2 |
| 845 | 9311848 | 319 | 1667 | 33 | 8 | 3 |
| 846 | 9311849 | 263 | 1088 | 20 | 9 | 2 |
| 847 | 9311850 | 295 | 1262 | 17 | 5 | 1 |
| 848 | 9311851 | 328 | 1964 | 34 | 14 | 2 |
| 849 | 9311852 | 271 | 1231 | 13 | 8 | 1 |
| 850 | 9311853 | 292 | 1297 | 27 | 5 | 4 |
| 851 | 9311854 | 290 | 1339 | 23 | 6 | 3 |
| 852 | 9311855 | 262 | 1208 | 13 | 14 | 0 |
| 853 | 9311856 | 297 | 1383 | 25 | 6 | 2 |
| 854 | 9311857 | 244 | 1381 | 22 | 4 | 1 |
| 855 | 9311858 | 304 | 1498 | 36 | 2 | 6 |
| 856 | 9311859 | 222 | 945 | 15 | 3 | 1 |
| 857 | 9311860 | 273 | 1497 | 28 | 3 | 1 |
| 858 | 9311861 | 289 | 1635 | 30 | 5 | 4 |
| 859 | 9311862 | 237 | 1369 | 25 | 8 | 3 |
| 860 | 9311863 | 253 | 1460 | 21 | 12 | 3 |
| 861 | 9311864 | 265 | 1467 | 28 | 7 | 3 |
| 862 | 9311865 | 379 | 1916 | 29 | 13 | 4 |
| 863 | 9311866 | 333 | 1954 | 30 | 2 | 4 |
| 864 | 9311867 | 232 | 1504 | 24 | 3 | 1 |
| 865 | 9311868 | 246 | 1428 | 26 | 5 | 1 |
| 866 | 9311869 | 239 | 1172 | 12 | 8 | 3 |
| 867 | 9311870 | 237 | 1013 | 23 | 7 | 5 |
| 868 | 9311871 | 248 | 1053 | 16 | 2 | 2 |
| 869 | 9311872 | 315 | 1629 | 42 | 4 | 5 |
| 870 | 9311873 | 359 | 2323 | 37 | 8 | 3 |
| 871 | 9311874 | 267 | 1220 | 29 | 1 | 3 |
| 872 | 9311875 | 305 | 1218 | 27 | 9 | 4 |
| 873 | 9311876 | 271 | 1307 | 23 | 6 | 4 |
| 874 | 9311877 | 297 | 1515 | 32 | 17 | 4 |
| 875 | 9311878 | 260 | 1196 | 31 | 5 | 4 |
| 876 | 9311879 | 264 | 1348 | 33 | 2 | 1 |
| 877 | 9311880 | 235 | 1000 | 13 | 3 | 3 |
| 878 | 9311881 | 255 | 1199 | 24 | 4 | 3 |
| 879 | 9311882 | 263 | 1277 | 22 | 7 | 4 |
| 880 | 9311883 | 266 | 1533 | 29 | 2 | 3 |
| 881 | 9311884 | 255 | 1342 | 27 | 3 | 3 |
| 882 | 9311885 | 250 | 1295 | 23 | 5 | 1 |
| 883 | 9311886 | 333 | 1863 | 42 | 0 | 1 |
| 884 | 9311887 | 255 | 1312 | 21 | 9 | 3 |
| 885 | 9311888 | 289 | 1420 | 29 | 6 | 3 |
| 886 | 9311889 | 262 | 1396 | 26 | 6 | 1 |
| 887 | 9311890 | 311 | 1615 | 22 | 3 | 0 |
| 888 | 9311891 | 317 | 2050 | 34 | 2 | 2 |
| 889 | 9311892 | 266 | 1401 | 17 | 2 | 0 |
| 890 | 9311893 | 257 | 1555 | 23 | 4 | 0 |
| 891 | 9311894 | 311 | 1663 | 26 | 7 | 3 |
| 892 | 9311895 | 275 | 1713 | 30 | 3 | 1 |
| 893 | 9311896 | 262 | 1602 | 28 | 4 | 1 |
| 894 | 9311897 | 202 | 1088 | 24 | 10 | 2 |
| 895 | 9311898 | 341 | 2002 | 32 | 7 | 1 |
| 896 | 9311899 | 303 | 1782 | 32 | 14 | 2 |
| 897 | 9311900 | 251 | 1244 | 14 | 7 | 1 |
| 898 | 9311901 | 297 | 1665 | 37 | 14 | 1 |
| 899 | 9311902 | 317 | 1674 | 38 | 8 | 6 |
| 900 | 9311903 | 331 | 1973 | 34 | 6 | 1 |
| 901 | 9311904 | 411 | 2789 | 35 | 15 | 4 |
| 902 | 9311905 | 233 | 1234 | 30 | 2 | 3 |
| 903 | 9311906 | 265 | 1618 | 27 | 0 | 2 |
| 904 | 9311907 | 266 | 1488 | 30 | 5 | 4 |
| 905 | 9311908 | 281 | 1502 | 28 | 14 | 2 |
| 906 | 9311909 | 320 | 1995 | 33 | 9 | 2 |
| 907 | 9311910 | 326 | 1766 | 22 | 4 | 1 |
| 908 | 9311911 | 287 | 1736 | 37 | 2 | 3 |
| 909 | 9311912 | 343 | 1958 | 39 | 8 | 3 |
| 910 | 9311913 | 238 | 1164 | 26 | 7 | 5 |
| 911 | 9311914 | 406 | 2322 | 59 | 8 | 5 |
| 912 | 9311915 | 238 | 1129 | 17 | 7 | 2 |
| 913 | 9311916 | 296 | 1419 | 9 | 3 | 3 |
| 914 | 9311917 | 337 | 2415 | 33 | 10 | 4 |
| 915 | 9311918 | 313 | 1773 | 38 | 9 | 0 |
| 916 | 9311919 | 296 | 1583 | 29 | 6 | 2 |
| 917 | 9311920 | 207 | 1223 | 21 | 2 | 1 |
| 918 | 9311921 | 251 | 1227 | 17 | 4 | 1 |
| 919 | 9311922 | 260 | 1282 | 20 | 1 | 0 |
| 920 | 9311923 | 247 | 1410 | 21 | 11 | 1 |
| 921 | 9311924 | 319 | 1736 | 30 | 8 | 3 |
| 922 | 9311925 | 214 | 951 | 5 | 6 | 1 |
| 923 | 9311926 | 275 | 1809 | 28 | 4 | 2 |
| 924 | 9311927 | 252 | 1273 | 17 | 5 | 2 |
| 925 | 9311928 | 321 | 1809 | 22 | 9 | 3 |
| 926 | 9311929 | 268 | 1411 | 22 | 6 | 1 |
| 927 | 9311930 | 360 | 2258 | 31 | 7 | 2 |
| 928 | 9311931 | 220 | 898 | 22 | 4 | 3 |
| 929 | 9311932 | 239 | 1047 | 24 | 8 | 3 |
| 930 | 9311933 | 240 | 1223 | 21 | 4 | 2 |
| 931 | 9311934 | 322 | 1696 | 29 | 2 | 2 |
| 932 | 9311935 | 269 | 1449 | 28 | 8 | 2 |
| 933 | 9311936 | 339 | 1607 | 24 | 11 | 1 |
| 934 | 9311937 | 230 | 1240 | 19 | 2 | 1 |
| 935 | 9311938 | 288 | 1582 | 24 | 6 | 4 |
| 936 | 9311939 | 258 | 1054 | 15 | 5 | 2 |
| 937 | 9311940 | 209 | 1050 | 20 | 9 | 2 |
| 938 | 9311941 | 294 | 1736 | 18 | 6 | 0 |
| 939 | 9311942 | 301 | 1675 | 24 | 3 | 2 |
| 940 | 9311943 | 254 | 1175 | 22 | 7 | 1 |
| 941 | 9311944 | 273 | 1360 | 20 | 5 | 1 |
| 942 | 9311945 | 246 | 1178 | 22 | 7 | 2 |
| 943 | 9311946 | 312 | 1627 | 27 | 5 | 3 |
| 944 | 9311947 | 273 | 1420 | 17 | 5 | 2 |
| 945 | 9311948 | 267 | 1668 | 23 | 14 | 2 |
| 946 | 9311949 | 271 | 1309 | 25 | 16 | 2 |
| 947 | 9311950 | 289 | 1280 | 25 | 13 | 4 |
| 948 | 9311951 | 277 | 1498 | 25 | 11 | 2 |
| 949 | 9311952 | 265 | 1226 | 21 | 2 | 3 |
| 950 | 9311953 | 313 | 1396 | 15 | 3 | 1 |
| 951 | 9311954 | 174 | 693 | 13 | 3 | 2 |
| 952 | 9311955 | 306 | 1330 | 24 | 10 | 2 |
| 953 | 9311956 | 259 | 1455 | 22 | 2 | 5 |
| 954 | 9311957 | 251 | 1170 | 19 | 7 | 2 |
| 955 | 9311958 | 248 | 1154 | 16 | 6 | 3 |
| 956 | 9311959 | 221 | 1031 | 12 | 9 | 2 |
| 957 | 9311960 | 299 | 1617 | 21 | 4 | 2 |
| 958 | 9311961 | 231 | 1059 | 19 | 5 | 3 |
| 959 | 9311962 | 330 | 1547 | 32 | 8 | 3 |
| 960 | 9311963 | 244 | 1088 | 9 | 6 | 3 |
| 961 | 9311964 | 240 | 901 | 19 | 1 | 4 |
| 962 | 9311965 | 227 | 1036 | 20 | 5 | 3 |
| 963 | 9311966 | 379 | 2405 | 39 | 13 | 2 |
| 964 | 9311967 | 235 | 767 | 15 | 3 | 3 |
| 965 | 9311968 | 300 | 1731 | 30 | 3 | 3 |
| 966 | 9311969 | 308 | 1572 | 26 | 6 | 3 |
| 967 | 9311970 | 216 | 1124 | 23 | 5 | 4 |
| 968 | 9311971 | 266 | 1563 | 27 | 4 | 2 |
| 969 | 9311972 | 405 | 2355 | 43 | 7 | 2 |
| 970 | 9311973 | 245 | 1059 | 14 | 6 | 4 |
| 971 | 9311974 | 256 | 1381 | 20 | 5 | 4 |
| 972 | 9311975 | 250 | 1449 | 34 | 9 | 3 |
| 973 | 9311976 | 303 | 1555 | 29 | 15 | 3 |
| 974 | 9311977 | 266 | 1279 | 15 | 4 | 3 |
| 975 | 9311978 | 292 | 1506 | 21 | 5 | 2 |
| 976 | 9311979 | 250 | 1248 | 31 | 5 | 5 |
| 977 | 9311980 | 263 | 1374 | 25 | 7 | 2 |
| 978 | 9311981 | 243 | 1149 | 20 | 7 | 4 |
| 979 | 9311982 | 289 | 1416 | 25 | 4 | 3 |
| 980 | 9311983 | 267 | 1377 | 26 | 6 | 4 |
| 981 | 9311984 | 244 | 1002 | 19 | 5 | 3 |
| 982 | 9311985 | 239 | 1271 | 22 | 4 | 3 |
| 983 | 9311986 | 274 | 1121 | 20 | 5 | 2 |
| 984 | 9311987 | 258 | 1286 | 23 | 6 | 5 |
| 985 | 9311988 | 317 | 1472 | 22 | 7 | 3 |
| 986 | 9311989 | 227 | 1024 | 25 | 5 | 3 |
| 987 | 9311990 | 281 | 1350 | 17 | 12 | 2 |
| 988 | 9311991 | 320 | 1517 | 26 | 4 | 1 |
| 989 | 9311992 | 280 | 1397 | 19 | 7 | 3 |
| 990 | 9311993 | 321 | 1790 | 26 | 10 | 1 |
| 991 | 9311994 | 317 | 1335 | 26 | 18 | 1 |
| 992 | 9311995 | 271 | 1630 | 31 | 7 | 2 |
| 993 | 9311996 | 265 | 1586 | 25 | 4 | 3 |
| 994 | 9311997 | 268 | 1512 | 26 | 5 | 0 |
| 995 | 9311998 | 255 | 1370 | 17 | 12 | 1 |
| 996 | 9311999 | 245 | 1378 | 21 | 6 | 3 |
| 997 | 9312000 | 242 | 1284 | 20 | 8 | 1 |
| 998 | 9312001 | 235 | 1321 | 19 | 3 | 1 |
| 999 | 9312002 | 247 | 1367 | 22 | 10 | 3 |
| 1000 | 9312003 | 342 | 1665 | 29 | 5 | 2 |
| 1001 | 9312004 | 246 | 1361 | 23 | 2 | 2 |
| 1002 | 9312005 | 311 | 1574 | 31 | 5 | 2 |
| 1003 | 9312006 | 255 | 1527 | 18 | 6 | 3 |
| 1004 | 9312007 | 285 | 1730 | 26 | 3 | 2 |
| 1005 | 9312008 | 326 | 2224 | 35 | 6 | 2 |
| 1006 | 9312009 | 307 | 1579 | 24 | 2 | 1 |
| 1007 | 9312010 | 303 | 1733 | 29 | 5 | 3 |
| 1008 | 9312011 | 274 | 1425 | 30 | 12 | 2 |
| 1009 | 9312012 | 226 | 955 | 13 | 3 | 1 |
| 1010 | 9312013 | 298 | 1790 | 28 | 9 | 3 |
| 1011 | 9312014 | 397 | 2409 | 54 | 14 | 4 |
| 1012 | 9312015 | 290 | 1703 | 35 | 8 | 4 |
| 1013 | 9312016 | 232 | 1178 | 22 | 4 | 2 |
| 1014 | 9312017 | 280 | 1434 | 15 | 2 | 2 |
| 1015 | 9312018 | 261 | 1505 | 19 | 6 | 2 |
| 1016 | 9312019 | 302 | 1831 | 28 | 2 | 2 |
| 1017 | 9312020 | 311 | 1846 | 24 | 6 | 2 |
| 1018 | 9312021 | 314 | 1712 | 21 | 6 | 2 |
| 1019 | 9312022 | 348 | 1827 | 33 | 4 | 3 |
| 1020 | 9312023 | 500 | 2857 | 42 | 7 | 4 |
| 1021 | 9312024 | 311 | 1546 | 30 | 6 | 4 |
| 1022 | 9312025 | 274 | 1529 | 19 | 3 | 2 |
| 1023 | 9312026 | 256 | 1382 | 23 | 5 | 4 |
| 1024 | 9312027 | 321 | 2187 | 28 | 5 | 1 |
| 1025 | 9312028 | 244 | 1515 | 23 | 12 | 3 |
| 1026 | 9312029 | 274 | 1412 | 17 | 7 | 2 |
| 1027 | 9312030 | 263 | 1366 | 17 | 5 | 1 |
| 1028 | 9312031 | 260 | 1471 | 15 | 4 | 1 |
| 1029 | 9312032 | 254 | 1614 | 23 | 11 | 2 |
| 1030 | 9312033 | 252 | 1033 | 15 | 4 | 1 |
| 1031 | 9312034 | 277 | 1809 | 14 | 4 | 1 |
| 1032 | 9312035 | 232 | 1417 | 27 | 1 | 2 |
| 1033 | 9312036 | 248 | 1037 | 16 | 3 | 4 |
| 1034 | 9312037 | 294 | 1442 | 22 | 9 | 3 |
| 1035 | 9312038 | 260 | 1286 | 20 | 3 | 3 |
| 1036 | 9312039 | 254 | 1426 | 25 | 2 | 0 |
| 1037 | 9312040 | 221 | 866 | 10 | 2 | 2 |
| 1038 | 9312041 | 278 | 1409 | 16 | 7 | 3 |
| 1039 | 9312042 | 439 | 2172 | 17 | 10 | 2 |

## Throughput

- Turns simulated: 292861 (first play of each game)
- Aggregate: 49.1 turns/s over 5960.3s wall
- Per game thread: 12.4 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
