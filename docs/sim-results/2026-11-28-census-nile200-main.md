# Simulation: census-nile200-main (2026-11-28)

2112 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 8 threads, started 2026-11-28T18:26:38Z. Wall time 1842.3s.

Source checkout at run start: `0d54a50ebb189896772be9a15db1a278ed20db2e`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["/home/ubuntu/runs/census/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9311003","--threads","8","--label","census-nile200-main","--out-dir","/home/ubuntu/runs/census/out"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 251.6 / 245 / 143-500 |
| Win reason mix | VP hold 92.9%, Conquest 0.1%, Capitals 6.3%, Turn limit 0.5%, Draw 0.1% |
| Median end turn | 245 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 6.3% / 92.9% / 0.5% / 0.2% |
| Games reaching the World War era (any empire) | 2101 of 2112 (99.5%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 2880 / 777 / 1969 / 134 |
| Hold break rate | 27.0% of started; 28.3% of resolved (broken / (broken + completed)) |
| Hold wins | 1963 |
| First reach to win, turns (mean / median / min-max) | 13.7 / 9 / 9-292 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 287 |
| Wins by a team another team beat to its target | 132 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1963 | 247.4 / 242 / 143-480 |
| Conquest | 3 | 264.3 / 271 / 238-284 |
| Capitals | 133 | 289.7 / 283 / 201-462 |
| Turn limit | 11 | 500.0 / 500 / 500-500 |
| Draw | 2 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 126 | 6.0% |
| India | 142 | 6.7% |
| Byzantium | 173 | 8.2% |
| Germany | 200 | 9.5% |
| Celts | 255 | 12.1% |
| Mongols | 89 | 4.2% |
| Sparta | 165 | 7.8% |
| Athens | 189 | 9.0% |
| Aztecs | 130 | 6.2% |
| Egypt | 579 | 27.4% |
| Rome | 62 | 2.9% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1963 | 92.9% |
| Conquest | 3 | 0.1% |
| Capitals | 133 | 6.3% |
| Turn limit | 11 | 0.5% |
| Draw | 2 | 0.1% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 126 | 8.2% |
| India | 1536 | 142 | 9.2% |
| Byzantium | 1536 | 173 | 11.3% |
| Germany | 1536 | 200 | 13.0% |
| Celts | 1536 | 255 | 16.6% |
| Mongols | 1536 | 89 | 5.8% |
| Sparta | 1536 | 165 | 10.7% |
| Athens | 1536 | 189 | 12.3% |
| Aztecs | 1536 | 130 | 8.5% |
| Egypt | 1536 | 579 | 37.7% |
| Rome | 1536 | 62 | 4.0% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2110 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 126 | 8.2% |
| India | Hard | 1536 | 142 | 9.2% |
| Byzantium | Hard | 1536 | 173 | 11.3% |
| Germany | Hard | 1536 | 200 | 13.0% |
| Celts | Hard | 1536 | 255 | 16.6% |
| Mongols | Hard | 1536 | 89 | 5.8% |
| Sparta | Hard | 1536 | 165 | 10.7% |
| Athens | Hard | 1536 | 189 | 12.3% |
| Aztecs | Hard | 1536 | 130 | 8.5% |
| Egypt | Hard | 1536 | 579 | 37.7% |
| Rome | Hard | 1536 | 62 | 4.0% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 123 | 8.0% | 141 | 164 | 203 | 297 | 386 |
| India | 1536 | 549 | 35.7% | 48 | 89 | 127 | 224 | 384 |
| Byzantium | 1536 | 828 | 53.9% | 67 | 86 | 120 | 174 | 303 |
| Germany | 1536 | 392 | 25.5% | 99 | 134 | 177 | 243 | 412 |
| Celts | 1536 | 1019 | 66.3% | 27 | 187 | 210 | 210 | 319 |
| Mongols | 1536 | 113 | 7.4% | 119 | 161 | 209 | 279 | 320 |
| Sparta | 1536 | 165 | 10.7% | 137 | 174 | 223 | 303 | 390 |
| Athens | 1536 | 527 | 34.3% | 127 | 184 | 255 | 255 | 255 |
| Aztecs | 1536 | 460 | 29.9% | 134 | 204 | 225 | 240 | 300 |
| Egypt | 1536 | 601 | 39.1% | 118 | 170 | 214 | 274 | 449 |
| Rome | 1536 | 37 | 2.4% | 140 | 171 | 210 | 346 | 421 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 461 | 221 | 461 | 330 | 89 | 122 | 0 | - | - | 818 | 201 | 11.2 | 0.8 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 0 | - | - | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 143 | 193 | 245 | 315 | 500 |
| Winning team VP | 1 | 10 | 10 | 12 | 18 |
| First Soldier completed (turn, per empire) | 6 | 8 | 13 | 54 | 329 |
| First Settler completed (turn, per empire) | 2 | 9 | 16 | 29 | 226 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 5 | 15 | 23 | 52 | 262 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16150 | 746 |
| First Settler completed | 14623 | 2273 |
| First city founded | 16896 | 0 |
| Second city founded | 15606 | 1290 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 5443 |
| 1 | 2642 |
| 2 | 1783 |
| 3 | 1354 |
| 4 | 957 |
| 5 | 826 |
| 6 | 638 |
| 7 | 477 |
| 8 | 367 |
| 9 | 251 |
| 10 | 1075 |
| 11 | 576 |
| 12 | 307 |
| 13 | 134 |
| 14 | 46 |
| 15 | 12 |
| 16 | 5 |
| 17 | 1 |
| 18 | 2 |

## End state

- Average game length: 251.6 turns
- Average cities per empire: 4.17
- Average techs per empire: 29.04
- Average eliminations per game: 3.28

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2110 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4464** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 9313 | 575 | 6.2% | 55.1% | 27.3% |
| Wide | 4245 | 1415 | 33.3% | 25.1% | 67.1% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 18 | 2 | 11.1% | 0.1% | 0.1% |
| Economic | 713 | 113 | 15.8% | 4.2% | 5.4% |
| Generalist | 2607 | 5 | 0.2% | 15.4% | 0.2% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 16.2% / 2.4% (1942) | n/a / n/a (0) | 35.6% / 0.0% (18) | 21.0% / 4.5% (602) | 85.9% / 1.5% (1724) |
| Wide | 81.5% / 2.4% (1942) | — | n/a / n/a (0) | 59.4% / 2.1% (16) | 60.0% / 3.8% (544) | 97.0% / 0.5% (1586) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 64.4% / 0.0% (18) | 38.5% / 2.1% (16) | n/a / n/a (0) | — | 37.5% / 0.0% (4) | 83.3% / 0.0% (12) |
| Economic | 74.5% / 4.5% (602) | 36.2% / 3.8% (544) | n/a / n/a (0) | 62.5% / 0.0% (4) | — | 95.3% / 1.1% (464) |
| Generalist | 12.6% / 1.5% (1724) | 2.5% / 0.5% (1586) | n/a / n/a (0) | 16.7% / 0.0% (12) | 3.5% / 1.1% (464) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 17 / 600 | 92 / 451 | 0 / 0 | 0 / 0 | 17 / 162 | 0 / 323 |
| India | 62 / 914 | 78 / 294 | 0 / 0 | 0 / 0 | 1 / 6 | 1 / 322 |
| Byzantium | 52 / 684 | 104 / 433 | 0 / 0 | 0 / 6 | 17 / 105 | 0 / 308 |
| Germany | 35 / 653 | 154 / 497 | 0 / 0 | 0 / 2 | 10 / 52 | 1 / 332 |
| Celts | 41 / 588 | 207 / 608 | 0 / 0 | 0 / 0 | 7 / 73 | 0 / 267 |
| Mongols | 60 / 1190 | 27 / 80 | 0 / 0 | 0 / 0 | 2 / 14 | 0 / 252 |
| Sparta | 102 / 1291 | 54 / 195 | 0 / 0 | 1 / 5 | 7 / 33 | 1 / 12 |
| Athens | 25 / 628 | 149 / 458 | 0 / 0 | 0 / 1 | 13 / 98 | 2 / 351 |
| Aztecs | 26 / 760 | 91 / 375 | 0 / 0 | 1 / 3 | 12 / 73 | 0 / 325 |
| Egypt | 100 / 567 | 454 / 835 | 0 / 0 | 0 / 1 | 25 / 84 | 0 / 49 |
| Rome | 55 / 1438 | 5 / 19 | 0 / 0 | 0 / 0 | 2 / 13 | 0 / 66 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2110 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 32053/2112 | 15.177 | 2112/2112 (100.0%) |
| Peace offers | 209496/2112 | 99.193 | 2112/2112 (100.0%) |
| Peace agreements | 24948/2112 | 11.812 | 2112/2112 (100.0%) |
| Battles | 2285076/2112 | 1081.949 | 2112/2112 (100.0%) |
| City captures | 54242/2112 | 25.683 | 2112/2112 (100.0%) |
| Settler captures | 7098/2112 | 3.361 | 1945/2112 (92.1%) |
| Eliminations | 6929/2112 | 3.281 | 2097/2112 (99.3%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 12682/16896 | 12682/16896 | 6860/2110 |
| Faction goals | 7846/16896 | 7846/16896 | 3246/2110 |
| Era objectives | 28180/16896 | 28180/16896 | 9326/2110 |
| Capitals taken | 5351/16896 | 5351/16896 | 3321/2110 |
| Total VP | 54059/16896 | 54059/16896 | 22753/2110 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 197/1453 (13.6%) | 1 |
| Tied leaders (winner in set) | 425/659 (64.5%) | 1 |
| Any leader set | 622/2112 (29.5%) | 2 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15713/16896 | 5 | 20 | 28 | 33 | 256 | -2.6 (2110) |
| Medieval | 14848/16896 | 35 | 58 | 62 | 67 | 289 | -2.7 (2110) |
| Renaissance | 14641/16896 | 62 | 84 | 91 | 103 | 336 | -5.1 (2110) |
| Industrial | 13866/16896 | 84 | 111 | 122 | 142 | 266 | -8.3 (2110) |
| Machine Age | 12073/16896 | 106 | 140 | 155 | 180 | 296 | -11.7 (2110) |
| World War | 9361/16896 | 126 | 163 | 183 | 212 | 345 | -13.2 (2096) |
| Modern | 6354/16896 | 138 | 186 | 212 | 248 | 408 | -12.7 (1880) |
| Future | 3577/16896 | 162 | 208 | 241 | 272 | 460 | -9.6 (1375) |

Research idle turns (techs left, no research set): 21, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16814/16896 | 9 | 3173 BC | 6000 BC |
| Ancient | Bronze Working | 14953/16896 | 18 | 2242 BC | 3300 BC |
| Ancient | Masonry | 16892/16896 | 12 | 2863 BC | 3000 BC |
| Ancient | Currency | 15939/16896 | 27 | 1311 BC | 600 BC |
| Ancient | Writing | 16017/16896 | 24 | 1621 BC | 3200 BC |
| Classical | Mathematics | 15041/16896 | 44 | 301 BC | 300 BC |
| Classical | Engineering | 14923/16896 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15207/16896 | 38 | 601 BC | 1200 BC |
| Classical | Code of Laws | 14869/16896 | 59 | 450 AD | 1754 BC |
| Classical | Philosophy | 14855/16896 | 61 | 530 AD | 500 BC |
| Medieval | Feudalism | 14778/16896 | 76 | 980 AD | n/a |
| Medieval | Machinery | 14814/16896 | 70 | 800 AD | n/a |
| Medieval | Chivalry | 13421/16896 | 81 | 1130 AD | n/a |
| Medieval | Education | 14690/16896 | 88 | 1340 AD | 1088 AD |
| Medieval | Crop Rotation | 14645/16896 | 90 | 1400 AD | n/a |
| Renaissance | Gunpowder | 14568/16896 | 98 | 1480 AD | n/a |
| Renaissance | Metallurgy | 14332/16896 | 109 | 1590 AD | n/a |
| Renaissance | Military Engineering | 14406/16896 | 106 | 1560 AD | n/a |
| Renaissance | Banking | 14032/16896 | 119 | 1690 AD | 1397 AD |
| Renaissance | Printing Press | 13917/16896 | 120 | 1700 AD | 1440 AD |
| Industrial | Rifling | 12729/16896 | 144 | 1820 AD | n/a |
| Industrial | Military Science | 13195/16896 | 136 | 1790 AD | n/a |
| Industrial | Ballistics | 12899/16896 | 147 | 1831 AD | n/a |
| Industrial | Industrialization | 13554/16896 | 131 | 1772 AD | 1769 AD |
| Industrial | Railways | 12077/16896 | 155 | 1861 AD | 1825 AD |
| Machine Age | Replaceable Parts | 10778/16896 | 169 | 1890 AD | 1800 AD |
| Machine Age | Combustion | 11368/16896 | 163 | 1883 AD | 1876 AD |
| Machine Age | Steel | 10847/16896 | 168 | 1889 AD | 1856 AD |
| Machine Age | Flight | 9906/16896 | 177 | 1899 AD | 1903 AD |
| Machine Age | Electricity | 9413/16896 | 183 | 1906 AD | 1879 AD |
| World War | Mass Mobilisation | 7811/16896 | 197 | 1924 AD | n/a |
| World War | Rocketry | 7383/16896 | 201 | 1929 AD | 1926 AD |
| World War | Armoured Warfare | 6988/16896 | 206 | 1937 AD | 1916 AD |
| World War | Air Power | 6647/16896 | 210 | 1942 AD | n/a |
| World War | Electronics | 8662/16896 | 189 | 1912 AD | n/a |
| Modern | Mechanised Warfare | 4837/16896 | 225 | 1974 AD | n/a |
| Modern | Composite Armour | 4391/16896 | 230 | 1986 AD | n/a |
| Modern | Guided Missiles | 4119/16896 | 234 | 1995 AD | n/a |
| Modern | Jet Engines | 3997/16896 | 238 | 2005 AD | 1939 AD |
| Modern | Green Revolution | 5528/16896 | 219 | 1959 AD | n/a |
| Future | Autonomous Systems | 2517/16896 | 254 | 2030 AD | n/a |
| Future | Robotics | 2115/16896 | 256 | 2032 AD | n/a |
| Future | Fusion Power | 2013/16896 | 256 | 2032 AD | n/a |
| Future | Stealth Technology | 2895/16896 | 249 | 2024 AD | n/a |
| Future | Recursive AI | 1757/16896 | 256 | 2032 AD | n/a |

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

2112 games with promotion telemetry. Promotions are UnitPromoted events by the level reached; final units are military units alive when the game ended.

| Level | Promotions / game | Final units / game |
| --- | --- | --- |
| 0 | 0.00 | 38.10 |
| 1 | 68.16 | 8.09 |
| 2 | 19.88 | 3.04 |
| 3 | 4.97 | 0.73 |
| 4 | 0.95 | 0.17 |
| 5 | 0.18 | 0.04 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 9311003 | 260 | 1185 | 24 | 3 | 2 |
| 1 | 9311004 | 189 | 739 | 10 | 7 | 1 |
| 2 | 9311005 | 268 | 1106 | 22 | 2 | 2 |
| 3 | 9311006 | 260 | 1298 | 21 | 4 | 2 |
| 4 | 9311007 | 222 | 924 | 17 | 4 | 3 |
| 5 | 9311008 | 211 | 935 | 20 | 7 | 5 |
| 6 | 9311009 | 266 | 1178 | 34 | 2 | 5 |
| 7 | 9311010 | 211 | 793 | 19 | 2 | 2 |
| 8 | 9311011 | 220 | 747 | 19 | 3 | 3 |
| 9 | 9311012 | 283 | 1017 | 30 | 2 | 3 |
| 10 | 9311013 | 294 | 1464 | 40 | 3 | 3 |
| 11 | 9311014 | 216 | 829 | 25 | 4 | 3 |
| 12 | 9311015 | 243 | 1053 | 22 | 7 | 3 |
| 13 | 9311016 | 284 | 1215 | 25 | 2 | 6 |
| 14 | 9311017 | 238 | 899 | 15 | 3 | 5 |
| 15 | 9311018 | 187 | 708 | 15 | 5 | 3 |
| 16 | 9311019 | 197 | 731 | 23 | 0 | 3 |
| 17 | 9311020 | 250 | 1172 | 25 | 4 | 1 |
| 18 | 9311021 | 245 | 995 | 27 | 7 | 4 |
| 19 | 9311022 | 200 | 830 | 20 | 7 | 2 |
| 20 | 9311023 | 286 | 1348 | 31 | 8 | 3 |
| 21 | 9311024 | 228 | 916 | 20 | 3 | 2 |
| 22 | 9311025 | 210 | 807 | 10 | 4 | 4 |
| 23 | 9311026 | 280 | 1237 | 19 | 6 | 5 |
| 24 | 9311027 | 251 | 756 | 10 | 3 | 6 |
| 25 | 9311028 | 276 | 1023 | 21 | 2 | 3 |
| 26 | 9311029 | 256 | 871 | 26 | 13 | 1 |
| 27 | 9311030 | 194 | 657 | 13 | 1 | 2 |
| 28 | 9311031 | 319 | 1268 | 38 | 2 | 5 |
| 29 | 9311032 | 178 | 786 | 19 | 4 | 3 |
| 30 | 9311033 | 212 | 577 | 21 | 1 | 5 |
| 31 | 9311034 | 350 | 1521 | 30 | 9 | 3 |
| 32 | 9311035 | 268 | 1456 | 25 | 2 | 3 |
| 33 | 9311036 | 203 | 999 | 12 | 6 | 2 |
| 34 | 9311037 | 289 | 1506 | 26 | 12 | 4 |
| 35 | 9311038 | 190 | 823 | 8 | 1 | 3 |
| 36 | 9311039 | 143 | 553 | 15 | 2 | 1 |
| 37 | 9311040 | 189 | 613 | 20 | 1 | 2 |
| 38 | 9311041 | 377 | 1586 | 34 | 8 | 4 |
| 39 | 9311042 | 356 | 1221 | 29 | 7 | 5 |
| 40 | 9311043 | 260 | 1119 | 28 | 2 | 4 |
| 41 | 9311044 | 281 | 1179 | 34 | 3 | 5 |
| 42 | 9311045 | 203 | 821 | 16 | 1 | 2 |
| 43 | 9311046 | 190 | 754 | 19 | 3 | 4 |
| 44 | 9311047 | 275 | 1075 | 21 | 3 | 4 |
| 45 | 9311048 | 253 | 1044 | 30 | 3 | 2 |
| 46 | 9311049 | 260 | 1053 | 36 | 1 | 5 |
| 47 | 9311050 | 194 | 981 | 15 | 1 | 3 |
| 48 | 9311051 | 219 | 1000 | 32 | 0 | 4 |
| 49 | 9311052 | 500 | 1965 | 54 | 1 | 6 |
| 50 | 9311053 | 257 | 1019 | 29 | 2 | 3 |
| 51 | 9311054 | 221 | 650 | 26 | 2 | 5 |
| 52 | 9311055 | 208 | 982 | 23 | 2 | 3 |
| 53 | 9311056 | 246 | 960 | 20 | 6 | 3 |
| 54 | 9311057 | 193 | 887 | 19 | 6 | 1 |
| 55 | 9311058 | 217 | 907 | 17 | 2 | 5 |
| 56 | 9311059 | 263 | 1004 | 27 | 10 | 2 |
| 57 | 9311060 | 283 | 1504 | 30 | 6 | 3 |
| 58 | 9311061 | 228 | 855 | 30 | 0 | 3 |
| 59 | 9311062 | 223 | 1035 | 21 | 5 | 2 |
| 60 | 9311063 | 234 | 908 | 24 | 5 | 2 |
| 61 | 9311064 | 192 | 699 | 21 | 3 | 2 |
| 62 | 9311065 | 424 | 1979 | 38 | 7 | 2 |
| 63 | 9311066 | 256 | 1090 | 35 | 5 | 3 |
| 64 | 9311067 | 233 | 1143 | 25 | 3 | 3 |
| 65 | 9311068 | 227 | 742 | 16 | 7 | 3 |
| 66 | 9311069 | 306 | 1426 | 29 | 1 | 4 |
| 67 | 9311070 | 257 | 1234 | 50 | 1 | 2 |
| 68 | 9311071 | 268 | 1305 | 31 | 3 | 4 |
| 69 | 9311072 | 312 | 1541 | 25 | 3 | 2 |
| 70 | 9311073 | 258 | 1213 | 23 | 7 | 4 |
| 71 | 9311074 | 308 | 1668 | 41 | 3 | 3 |
| 72 | 9311075 | 282 | 1386 | 20 | 6 | 3 |
| 73 | 9311076 | 320 | 1212 | 19 | 7 | 4 |
| 74 | 9311077 | 270 | 1436 | 34 | 0 | 3 |
| 75 | 9311078 | 198 | 863 | 17 | 3 | 4 |
| 76 | 9311079 | 252 | 1060 | 29 | 4 | 4 |
| 77 | 9311080 | 308 | 1418 | 47 | 6 | 4 |
| 78 | 9311081 | 252 | 897 | 29 | 5 | 4 |
| 79 | 9311082 | 187 | 725 | 24 | 4 | 5 |
| 80 | 9311083 | 289 | 1323 | 34 | 0 | 3 |
| 81 | 9311084 | 277 | 1384 | 28 | 2 | 1 |
| 82 | 9311085 | 254 | 986 | 34 | 5 | 4 |
| 83 | 9311086 | 211 | 915 | 20 | 4 | 4 |
| 84 | 9311087 | 243 | 1027 | 27 | 1 | 3 |
| 85 | 9311088 | 258 | 992 | 16 | 1 | 3 |
| 86 | 9311089 | 203 | 918 | 19 | 2 | 1 |
| 87 | 9311090 | 245 | 1153 | 32 | 7 | 6 |
| 88 | 9311091 | 195 | 826 | 3 | 5 | 4 |
| 89 | 9311092 | 262 | 802 | 35 | 5 | 3 |
| 90 | 9311093 | 287 | 972 | 21 | 2 | 6 |
| 91 | 9311094 | 249 | 1002 | 22 | 1 | 2 |
| 92 | 9311095 | 249 | 930 | 26 | 5 | 5 |
| 93 | 9311096 | 245 | 884 | 31 | 5 | 2 |
| 94 | 9311097 | 252 | 986 | 26 | 3 | 4 |
| 95 | 9311098 | 257 | 1028 | 21 | 2 | 3 |
| 96 | 9311099 | 324 | 1310 | 22 | 6 | 3 |
| 97 | 9311100 | 213 | 793 | 19 | 4 | 4 |
| 98 | 9311101 | 207 | 725 | 18 | 2 | 2 |
| 99 | 9311102 | 216 | 963 | 16 | 1 | 4 |
| 100 | 9311103 | 227 | 925 | 11 | 4 | 3 |
| 101 | 9311104 | 286 | 1396 | 30 | 4 | 5 |
| 102 | 9311105 | 250 | 1082 | 33 | 6 | 2 |
| 103 | 9311106 | 366 | 1558 | 43 | 2 | 5 |
| 104 | 9311107 | 180 | 657 | 13 | 3 | 2 |
| 105 | 9311108 | 249 | 1141 | 19 | 2 | 3 |
| 106 | 9311109 | 187 | 792 | 15 | 1 | 2 |
| 107 | 9311110 | 313 | 931 | 35 | 4 | 4 |
| 108 | 9311111 | 238 | 842 | 20 | 3 | 4 |
| 109 | 9311112 | 245 | 1099 | 21 | 0 | 3 |
| 110 | 9311113 | 209 | 1156 | 23 | 7 | 4 |
| 111 | 9311114 | 260 | 921 | 34 | 6 | 5 |
| 112 | 9311115 | 285 | 1494 | 31 | 2 | 3 |
| 113 | 9311116 | 272 | 1307 | 36 | 6 | 3 |
| 114 | 9311117 | 284 | 1226 | 22 | 3 | 4 |
| 115 | 9311118 | 195 | 836 | 10 | 2 | 3 |
| 116 | 9311119 | 222 | 963 | 15 | 5 | 3 |
| 117 | 9311120 | 336 | 1417 | 29 | 4 | 5 |
| 118 | 9311121 | 295 | 1203 | 37 | 4 | 2 |
| 119 | 9311122 | 216 | 759 | 14 | 1 | 3 |
| 120 | 9311123 | 213 | 877 | 20 | 2 | 3 |
| 121 | 9311124 | 254 | 997 | 26 | 4 | 5 |
| 122 | 9311125 | 256 | 851 | 24 | 1 | 5 |
| 123 | 9311126 | 361 | 1809 | 33 | 4 | 3 |
| 124 | 9311127 | 232 | 1088 | 25 | 0 | 2 |
| 125 | 9311128 | 282 | 1314 | 20 | 0 | 3 |
| 126 | 9311129 | 500 | 1822 | 31 | 0 | 5 |
| 127 | 9311130 | 276 | 1275 | 30 | 8 | 3 |
| 128 | 9311131 | 242 | 1113 | 22 | 5 | 2 |
| 129 | 9311132 | 246 | 868 | 29 | 0 | 4 |
| 130 | 9311133 | 184 | 877 | 17 | 1 | 1 |
| 131 | 9311134 | 236 | 1149 | 29 | 4 | 4 |
| 132 | 9311135 | 277 | 666 | 21 | 2 | 6 |
| 133 | 9311136 | 244 | 1000 | 27 | 3 | 3 |
| 134 | 9311137 | 191 | 848 | 25 | 1 | 2 |
| 135 | 9311138 | 241 | 1228 | 28 | 2 | 5 |
| 136 | 9311139 | 199 | 722 | 25 | 2 | 2 |
| 137 | 9311140 | 242 | 502 | 12 | 1 | 3 |
| 138 | 9311141 | 254 | 1268 | 27 | 5 | 4 |
| 139 | 9311142 | 185 | 828 | 19 | 5 | 3 |
| 140 | 9311143 | 343 | 1372 | 34 | 3 | 3 |
| 141 | 9311144 | 190 | 786 | 10 | 2 | 3 |
| 142 | 9311145 | 259 | 953 | 34 | 1 | 5 |
| 143 | 9311146 | 244 | 1033 | 30 | 5 | 3 |
| 144 | 9311147 | 290 | 1349 | 34 | 4 | 4 |
| 145 | 9311148 | 236 | 1268 | 23 | 5 | 2 |
| 146 | 9311149 | 231 | 1102 | 30 | 6 | 2 |
| 147 | 9311150 | 207 | 905 | 29 | 3 | 3 |
| 148 | 9311151 | 204 | 804 | 19 | 4 | 2 |
| 149 | 9311152 | 181 | 794 | 16 | 2 | 3 |
| 150 | 9311153 | 227 | 952 | 26 | 9 | 3 |
| 151 | 9311154 | 220 | 1089 | 27 | 2 | 4 |
| 152 | 9311155 | 184 | 1008 | 21 | 3 | 3 |
| 153 | 9311156 | 203 | 1094 | 24 | 2 | 3 |
| 154 | 9311157 | 197 | 988 | 20 | 6 | 3 |
| 155 | 9311158 | 279 | 1291 | 25 | 4 | 5 |
| 156 | 9311159 | 189 | 766 | 9 | 1 | 1 |
| 157 | 9311160 | 221 | 1059 | 16 | 4 | 2 |
| 158 | 9311161 | 260 | 1274 | 21 | 7 | 4 |
| 159 | 9311162 | 216 | 1117 | 19 | 1 | 3 |
| 160 | 9311163 | 231 | 974 | 21 | 3 | 3 |
| 161 | 9311164 | 500 | 1843 | 56 | 4 | 6 |
| 162 | 9311165 | 243 | 1051 | 27 | 4 | 3 |
| 163 | 9311166 | 421 | 2287 | 40 | 3 | 4 |
| 164 | 9311167 | 269 | 1120 | 26 | 4 | 4 |
| 165 | 9311168 | 260 | 1311 | 29 | 3 | 3 |
| 166 | 9311169 | 257 | 1413 | 41 | 4 | 2 |
| 167 | 9311170 | 244 | 1335 | 32 | 5 | 2 |
| 168 | 9311171 | 258 | 1144 | 31 | 0 | 2 |
| 169 | 9311172 | 206 | 882 | 27 | 0 | 3 |
| 170 | 9311173 | 210 | 954 | 19 | 2 | 1 |
| 171 | 9311174 | 387 | 1214 | 22 | 4 | 5 |
| 172 | 9311175 | 181 | 786 | 13 | 3 | 4 |
| 173 | 9311176 | 240 | 1136 | 19 | 0 | 5 |
| 174 | 9311177 | 287 | 1302 | 20 | 2 | 4 |
| 175 | 9311178 | 214 | 1016 | 23 | 5 | 2 |
| 176 | 9311179 | 338 | 1345 | 21 | 19 | 4 |
| 177 | 9311180 | 214 | 731 | 15 | 1 | 2 |
| 178 | 9311181 | 280 | 1234 | 36 | 2 | 3 |
| 179 | 9311182 | 247 | 959 | 27 | 6 | 2 |
| 180 | 9311183 | 215 | 929 | 23 | 4 | 2 |
| 181 | 9311184 | 210 | 856 | 18 | 3 | 3 |
| 182 | 9311185 | 231 | 914 | 20 | 2 | 5 |
| 183 | 9311186 | 257 | 808 | 33 | 10 | 4 |
| 184 | 9311187 | 221 | 1015 | 34 | 8 | 2 |
| 185 | 9311188 | 217 | 714 | 23 | 2 | 4 |
| 186 | 9311189 | 266 | 1374 | 21 | 4 | 2 |
| 187 | 9311190 | 145 | 439 | 10 | 1 | 2 |
| 188 | 9311191 | 249 | 1152 | 27 | 4 | 1 |
| 189 | 9311192 | 219 | 941 | 20 | 4 | 1 |
| 190 | 9311193 | 179 | 629 | 11 | 5 | 3 |
| 191 | 9311194 | 307 | 1197 | 23 | 5 | 3 |
| 192 | 9311195 | 269 | 979 | 31 | 11 | 4 |
| 193 | 9311196 | 260 | 1273 | 24 | 5 | 3 |
| 194 | 9311197 | 250 | 1125 | 30 | 3 | 3 |
| 195 | 9311198 | 282 | 1326 | 30 | 3 | 3 |
| 196 | 9311199 | 223 | 875 | 17 | 8 | 2 |
| 197 | 9311200 | 292 | 1387 | 34 | 10 | 3 |
| 198 | 9311201 | 190 | 912 | 23 | 2 | 2 |
| 199 | 9311202 | 500 | 2100 | 56 | 6 | 5 |
| 200 | 9311203 | 224 | 1113 | 18 | 2 | 2 |
| 201 | 9311204 | 230 | 837 | 28 | 4 | 3 |
| 202 | 9311205 | 223 | 896 | 30 | 0 | 3 |
| 203 | 9311206 | 279 | 1401 | 18 | 7 | 3 |
| 204 | 9311207 | 201 | 896 | 18 | 2 | 4 |
| 205 | 9311208 | 352 | 1703 | 44 | 8 | 5 |
| 206 | 9311209 | 194 | 697 | 14 | 2 | 3 |
| 207 | 9311210 | 259 | 994 | 29 | 4 | 5 |
| 208 | 9311211 | 287 | 1244 | 30 | 10 | 5 |
| 209 | 9311212 | 500 | 1767 | 34 | 5 | 2 |
| 210 | 9311213 | 200 | 941 | 21 | 2 | 0 |
| 211 | 9311214 | 239 | 1088 | 16 | 3 | 6 |
| 212 | 9311215 | 303 | 1398 | 21 | 3 | 3 |
| 213 | 9311216 | 227 | 907 | 25 | 1 | 1 |
| 214 | 9311217 | 391 | 1383 | 32 | 1 | 5 |
| 215 | 9311218 | 252 | 994 | 21 | 6 | 3 |
| 216 | 9311219 | 255 | 1267 | 28 | 0 | 4 |
| 217 | 9311220 | 194 | 913 | 24 | 1 | 4 |
| 218 | 9311221 | 186 | 875 | 15 | 4 | 1 |
| 219 | 9311222 | 220 | 1145 | 20 | 2 | 2 |
| 220 | 9311223 | 281 | 1147 | 37 | 1 | 4 |
| 221 | 9311224 | 278 | 1051 | 38 | 3 | 4 |
| 222 | 9311225 | 290 | 1149 | 32 | 4 | 5 |
| 223 | 9311226 | 326 | 1129 | 35 | 2 | 5 |
| 224 | 9311227 | 446 | 1586 | 36 | 6 | 6 |
| 225 | 9311228 | 214 | 802 | 25 | 0 | 4 |
| 226 | 9311229 | 230 | 1064 | 25 | 3 | 4 |
| 227 | 9311230 | 206 | 795 | 20 | 1 | 3 |
| 228 | 9311231 | 178 | 594 | 16 | 2 | 3 |
| 229 | 9311232 | 279 | 1425 | 32 | 5 | 5 |
| 230 | 9311233 | 260 | 970 | 31 | 2 | 5 |
| 231 | 9311234 | 265 | 1178 | 22 | 1 | 3 |
| 232 | 9311235 | 259 | 1305 | 37 | 5 | 2 |
| 233 | 9311236 | 308 | 1527 | 56 | 4 | 5 |
| 234 | 9311237 | 228 | 1090 | 23 | 5 | 3 |
| 235 | 9311238 | 304 | 1210 | 46 | 3 | 3 |
| 236 | 9311239 | 285 | 1279 | 29 | 11 | 3 |
| 237 | 9311240 | 195 | 906 | 22 | 2 | 3 |
| 238 | 9311241 | 238 | 1149 | 33 | 2 | 4 |
| 239 | 9311242 | 197 | 740 | 14 | 3 | 2 |
| 240 | 9311243 | 198 | 1025 | 26 | 1 | 4 |
| 241 | 9311244 | 225 | 864 | 18 | 4 | 3 |
| 242 | 9311245 | 293 | 1380 | 28 | 4 | 5 |
| 243 | 9311246 | 276 | 1350 | 32 | 3 | 3 |
| 244 | 9311247 | 225 | 1058 | 22 | 5 | 3 |
| 245 | 9311248 | 236 | 1364 | 20 | 4 | 5 |
| 246 | 9311249 | 250 | 1304 | 25 | 1 | 3 |
| 247 | 9311250 | 204 | 800 | 27 | 3 | 3 |
| 248 | 9311251 | 226 | 886 | 35 | 1 | 4 |
| 249 | 9311252 | 225 | 834 | 25 | 4 | 4 |
| 250 | 9311253 | 294 | 1260 | 29 | 4 | 3 |
| 251 | 9311254 | 302 | 1443 | 26 | 1 | 4 |
| 252 | 9311255 | 264 | 974 | 29 | 7 | 3 |
| 253 | 9311256 | 205 | 1020 | 29 | 2 | 2 |
| 254 | 9311257 | 200 | 750 | 20 | 6 | 6 |
| 255 | 9311258 | 234 | 1185 | 25 | 9 | 5 |
| 256 | 9311259 | 203 | 799 | 19 | 4 | 4 |
| 257 | 9311260 | 256 | 1016 | 23 | 1 | 4 |
| 258 | 9311261 | 199 | 777 | 10 | 1 | 3 |
| 259 | 9311262 | 362 | 1086 | 40 | 4 | 6 |
| 260 | 9311263 | 279 | 855 | 23 | 0 | 4 |
| 261 | 9311264 | 305 | 1025 | 24 | 0 | 6 |
| 262 | 9311265 | 259 | 790 | 21 | 1 | 4 |
| 263 | 9311266 | 280 | 1120 | 26 | 3 | 3 |
| 264 | 9311267 | 328 | 1352 | 15 | 4 | 5 |
| 265 | 9311268 | 190 | 694 | 17 | 3 | 2 |
| 266 | 9311269 | 266 | 1220 | 24 | 10 | 4 |
| 267 | 9311270 | 297 | 1460 | 25 | 9 | 4 |
| 268 | 9311271 | 192 | 763 | 19 | 3 | 4 |
| 269 | 9311272 | 271 | 1459 | 19 | 1 | 4 |
| 270 | 9311273 | 220 | 952 | 20 | 5 | 3 |
| 271 | 9311274 | 271 | 1002 | 30 | 1 | 3 |
| 272 | 9311275 | 316 | 1311 | 22 | 1 | 5 |
| 273 | 9311276 | 193 | 852 | 18 | 6 | 4 |
| 274 | 9311277 | 232 | 876 | 28 | 3 | 4 |
| 275 | 9311278 | 226 | 1119 | 27 | 4 | 4 |
| 276 | 9311279 | 197 | 742 | 15 | 10 | 2 |
| 277 | 9311280 | 244 | 896 | 27 | 1 | 4 |
| 278 | 9311281 | 209 | 862 | 21 | 1 | 4 |
| 279 | 9311282 | 421 | 2139 | 28 | 7 | 3 |
| 280 | 9311283 | 205 | 944 | 30 | 4 | 4 |
| 281 | 9311284 | 202 | 803 | 15 | 6 | 5 |
| 282 | 9311285 | 238 | 1165 | 33 | 0 | 4 |
| 283 | 9311286 | 271 | 1034 | 28 | 4 | 3 |
| 284 | 9311287 | 325 | 889 | 23 | 3 | 5 |
| 285 | 9311288 | 292 | 1252 | 42 | 5 | 4 |
| 286 | 9311289 | 197 | 775 | 18 | 8 | 3 |
| 287 | 9311290 | 187 | 759 | 10 | 2 | 1 |
| 288 | 9311291 | 201 | 842 | 19 | 2 | 3 |
| 289 | 9311292 | 318 | 1306 | 28 | 6 | 3 |
| 290 | 9311293 | 251 | 1026 | 28 | 1 | 5 |
| 291 | 9311294 | 212 | 889 | 21 | 9 | 3 |
| 292 | 9311295 | 254 | 1078 | 21 | 2 | 5 |
| 293 | 9311296 | 204 | 894 | 12 | 5 | 3 |
| 294 | 9311297 | 323 | 1396 | 35 | 3 | 3 |
| 295 | 9311298 | 272 | 1358 | 35 | 2 | 3 |
| 296 | 9311299 | 219 | 1018 | 32 | 0 | 4 |
| 297 | 9311300 | 309 | 995 | 29 | 6 | 5 |
| 298 | 9311301 | 292 | 978 | 24 | 8 | 6 |
| 299 | 9311302 | 246 | 977 | 12 | 1 | 6 |
| 300 | 9311303 | 151 | 602 | 14 | 1 | 2 |
| 301 | 9311304 | 292 | 1110 | 23 | 1 | 4 |
| 302 | 9311305 | 277 | 1142 | 14 | 4 | 5 |
| 303 | 9311306 | 235 | 1075 | 25 | 2 | 3 |
| 304 | 9311307 | 170 | 529 | 18 | 2 | 5 |
| 305 | 9311308 | 480 | 2777 | 52 | 5 | 4 |
| 306 | 9311309 | 188 | 728 | 16 | 1 | 5 |
| 307 | 9311310 | 212 | 757 | 22 | 3 | 4 |
| 308 | 9311311 | 211 | 1131 | 28 | 2 | 4 |
| 309 | 9311312 | 235 | 943 | 21 | 4 | 4 |
| 310 | 9311313 | 260 | 889 | 33 | 0 | 4 |
| 311 | 9311314 | 193 | 556 | 15 | 0 | 5 |
| 312 | 9311315 | 325 | 1520 | 43 | 2 | 4 |
| 313 | 9311316 | 233 | 1032 | 27 | 6 | 2 |
| 314 | 9311317 | 248 | 840 | 15 | 2 | 2 |
| 315 | 9311318 | 186 | 826 | 22 | 2 | 4 |
| 316 | 9311319 | 278 | 963 | 26 | 3 | 3 |
| 317 | 9311320 | 299 | 1477 | 28 | 5 | 3 |
| 318 | 9311321 | 160 | 811 | 16 | 2 | 2 |
| 319 | 9311322 | 210 | 841 | 19 | 4 | 5 |
| 320 | 9311323 | 234 | 1081 | 19 | 7 | 1 |
| 321 | 9311324 | 249 | 1162 | 31 | 2 | 3 |
| 322 | 9311325 | 260 | 1386 | 37 | 6 | 4 |
| 323 | 9311326 | 212 | 755 | 23 | 4 | 3 |
| 324 | 9311327 | 255 | 893 | 29 | 4 | 5 |
| 325 | 9311328 | 242 | 1084 | 21 | 4 | 2 |
| 326 | 9311329 | 287 | 1355 | 33 | 5 | 3 |
| 327 | 9311330 | 174 | 735 | 15 | 0 | 2 |
| 328 | 9311331 | 255 | 1078 | 22 | 4 | 3 |
| 329 | 9311332 | 285 | 1411 | 42 | 4 | 2 |
| 330 | 9311333 | 239 | 1256 | 25 | 1 | 4 |
| 331 | 9311334 | 245 | 1109 | 29 | 3 | 5 |
| 332 | 9311335 | 263 | 1296 | 36 | 4 | 4 |
| 333 | 9311336 | 185 | 968 | 16 | 2 | 2 |
| 334 | 9311337 | 196 | 955 | 20 | 4 | 2 |
| 335 | 9311338 | 306 | 1580 | 47 | 0 | 4 |
| 336 | 9311339 | 266 | 1184 | 29 | 6 | 3 |
| 337 | 9311340 | 265 | 1168 | 36 | 4 | 5 |
| 338 | 9311341 | 182 | 786 | 23 | 1 | 2 |
| 339 | 9311342 | 238 | 1100 | 22 | 2 | 3 |
| 340 | 9311343 | 235 | 1228 | 27 | 3 | 3 |
| 341 | 9311344 | 257 | 1217 | 25 | 4 | 5 |
| 342 | 9311345 | 241 | 1044 | 38 | 3 | 3 |
| 343 | 9311346 | 189 | 788 | 21 | 4 | 3 |
| 344 | 9311347 | 245 | 1126 | 26 | 3 | 3 |
| 345 | 9311348 | 365 | 1528 | 36 | 2 | 5 |
| 346 | 9311349 | 208 | 928 | 12 | 1 | 2 |
| 347 | 9311350 | 282 | 1244 | 27 | 2 | 2 |
| 348 | 9311351 | 293 | 1128 | 29 | 2 | 4 |
| 349 | 9311352 | 348 | 1545 | 18 | 4 | 6 |
| 350 | 9311353 | 295 | 1064 | 16 | 0 | 3 |
| 351 | 9311354 | 262 | 1080 | 38 | 0 | 1 |
| 352 | 9311355 | 361 | 1255 | 46 | 1 | 5 |
| 353 | 9311356 | 216 | 742 | 12 | 2 | 4 |
| 354 | 9311357 | 231 | 773 | 10 | 3 | 3 |
| 355 | 9311358 | 279 | 1136 | 38 | 4 | 1 |
| 356 | 9311359 | 234 | 845 | 22 | 10 | 3 |
| 357 | 9311360 | 300 | 1145 | 33 | 2 | 4 |
| 358 | 9311361 | 259 | 1098 | 27 | 2 | 3 |
| 359 | 9311362 | 265 | 1080 | 22 | 1 | 5 |
| 360 | 9311363 | 193 | 773 | 14 | 6 | 3 |
| 361 | 9311364 | 230 | 954 | 20 | 2 | 1 |
| 362 | 9311365 | 279 | 1244 | 30 | 3 | 4 |
| 363 | 9311366 | 259 | 769 | 26 | 2 | 3 |
| 364 | 9311367 | 301 | 1237 | 28 | 1 | 2 |
| 365 | 9311368 | 304 | 992 | 37 | 4 | 3 |
| 366 | 9311369 | 189 | 799 | 18 | 0 | 2 |
| 367 | 9311370 | 299 | 1286 | 23 | 2 | 3 |
| 368 | 9311371 | 158 | 610 | 13 | 4 | 2 |
| 369 | 9311372 | 206 | 771 | 19 | 2 | 2 |
| 370 | 9311373 | 242 | 981 | 16 | 3 | 4 |
| 371 | 9311374 | 188 | 739 | 13 | 5 | 1 |
| 372 | 9311375 | 270 | 1200 | 29 | 5 | 2 |
| 373 | 9311376 | 219 | 782 | 28 | 4 | 5 |
| 374 | 9311377 | 270 | 1065 | 18 | 2 | 4 |
| 375 | 9311378 | 209 | 914 | 24 | 6 | 4 |
| 376 | 9311379 | 257 | 1242 | 18 | 5 | 4 |
| 377 | 9311380 | 289 | 1160 | 43 | 3 | 2 |
| 378 | 9311381 | 204 | 870 | 24 | 1 | 2 |
| 379 | 9311382 | 246 | 902 | 29 | 1 | 4 |
| 380 | 9311383 | 215 | 1156 | 25 | 5 | 2 |
| 381 | 9311384 | 265 | 1227 | 34 | 4 | 3 |
| 382 | 9311385 | 279 | 1173 | 21 | 1 | 4 |
| 383 | 9311386 | 199 | 776 | 23 | 2 | 4 |
| 384 | 9311387 | 324 | 944 | 31 | 2 | 6 |
| 385 | 9311388 | 279 | 1125 | 35 | 7 | 5 |
| 386 | 9311389 | 242 | 1070 | 22 | 4 | 4 |
| 387 | 9311390 | 217 | 816 | 18 | 1 | 2 |
| 388 | 9311391 | 293 | 1481 | 25 | 2 | 4 |
| 389 | 9311392 | 187 | 763 | 20 | 1 | 2 |
| 390 | 9311393 | 272 | 1074 | 23 | 0 | 4 |
| 391 | 9311394 | 420 | 1542 | 49 | 9 | 6 |
| 392 | 9311395 | 265 | 1221 | 38 | 0 | 4 |
| 393 | 9311396 | 251 | 1171 | 23 | 1 | 3 |
| 394 | 9311397 | 218 | 1000 | 28 | 2 | 2 |
| 395 | 9311398 | 293 | 1364 | 40 | 2 | 4 |
| 396 | 9311399 | 287 | 1460 | 48 | 5 | 4 |
| 397 | 9311400 | 222 | 879 | 18 | 0 | 3 |
| 398 | 9311401 | 253 | 927 | 31 | 3 | 3 |
| 399 | 9311402 | 271 | 959 | 22 | 2 | 4 |
| 400 | 9311403 | 275 | 1090 | 39 | 4 | 4 |
| 401 | 9311404 | 244 | 985 | 29 | 5 | 2 |
| 402 | 9311405 | 215 | 730 | 21 | 2 | 5 |
| 403 | 9311406 | 221 | 988 | 17 | 8 | 3 |
| 404 | 9311407 | 231 | 774 | 21 | 2 | 4 |
| 405 | 9311408 | 201 | 604 | 23 | 2 | 2 |
| 406 | 9311409 | 266 | 1197 | 24 | 2 | 5 |
| 407 | 9311410 | 193 | 763 | 22 | 2 | 5 |
| 408 | 9311411 | 232 | 1087 | 24 | 6 | 4 |
| 409 | 9311412 | 174 | 852 | 18 | 4 | 1 |
| 410 | 9311413 | 179 | 852 | 20 | 2 | 3 |
| 411 | 9311414 | 250 | 1147 | 31 | 5 | 4 |
| 412 | 9311415 | 210 | 1058 | 26 | 0 | 3 |
| 413 | 9311416 | 286 | 1441 | 34 | 2 | 4 |
| 414 | 9311417 | 230 | 1116 | 44 | 5 | 5 |
| 415 | 9311418 | 188 | 735 | 15 | 3 | 1 |
| 416 | 9311419 | 267 | 1012 | 24 | 2 | 5 |
| 417 | 9311420 | 433 | 2559 | 48 | 17 | 4 |
| 418 | 9311421 | 233 | 1051 | 23 | 5 | 4 |
| 419 | 9311422 | 251 | 1269 | 31 | 3 | 5 |
| 420 | 9311423 | 273 | 1341 | 14 | 0 | 4 |
| 421 | 9311424 | 250 | 1373 | 26 | 2 | 4 |
| 422 | 9311425 | 204 | 982 | 32 | 4 | 2 |
| 423 | 9311426 | 248 | 939 | 30 | 1 | 4 |
| 424 | 9311427 | 278 | 1455 | 20 | 4 | 2 |
| 425 | 9311428 | 271 | 1365 | 32 | 2 | 4 |
| 426 | 9311429 | 236 | 1209 | 22 | 3 | 4 |
| 427 | 9311430 | 265 | 1389 | 41 | 8 | 2 |
| 428 | 9311431 | 301 | 1494 | 47 | 12 | 4 |
| 429 | 9311432 | 233 | 1011 | 31 | 9 | 5 |
| 430 | 9311433 | 210 | 1182 | 17 | 4 | 1 |
| 431 | 9311434 | 262 | 1260 | 33 | 2 | 4 |
| 432 | 9311435 | 272 | 988 | 37 | 2 | 4 |
| 433 | 9311436 | 295 | 1210 | 29 | 6 | 4 |
| 434 | 9311437 | 182 | 898 | 24 | 2 | 4 |
| 435 | 9311438 | 295 | 1149 | 40 | 4 | 4 |
| 436 | 9311439 | 331 | 1646 | 24 | 2 | 4 |
| 437 | 9311440 | 266 | 938 | 30 | 4 | 3 |
| 438 | 9311441 | 369 | 1352 | 32 | 1 | 3 |
| 439 | 9311442 | 293 | 1424 | 24 | 4 | 3 |
| 440 | 9311443 | 212 | 884 | 12 | 4 | 1 |
| 441 | 9311444 | 245 | 979 | 28 | 6 | 5 |
| 442 | 9311445 | 201 | 956 | 24 | 5 | 2 |
| 443 | 9311446 | 293 | 1425 | 31 | 5 | 3 |
| 444 | 9311447 | 277 | 1225 | 38 | 2 | 4 |
| 445 | 9311448 | 214 | 911 | 22 | 2 | 2 |
| 446 | 9311449 | 272 | 1323 | 27 | 4 | 3 |
| 447 | 9311450 | 186 | 730 | 16 | 2 | 3 |
| 448 | 9311451 | 231 | 942 | 17 | 7 | 4 |
| 449 | 9311452 | 196 | 759 | 15 | 5 | 2 |
| 450 | 9311453 | 214 | 906 | 21 | 2 | 2 |
| 451 | 9311454 | 201 | 683 | 15 | 2 | 1 |
| 452 | 9311455 | 274 | 1139 | 26 | 2 | 4 |
| 453 | 9311456 | 249 | 982 | 23 | 5 | 3 |
| 454 | 9311457 | 315 | 1503 | 24 | 3 | 5 |
| 455 | 9311458 | 323 | 1159 | 26 | 8 | 2 |
| 456 | 9311459 | 220 | 717 | 16 | 2 | 3 |
| 457 | 9311460 | 260 | 1402 | 23 | 6 | 4 |
| 458 | 9311461 | 207 | 746 | 17 | 5 | 3 |
| 459 | 9311462 | 186 | 670 | 18 | 0 | 4 |
| 460 | 9311463 | 297 | 1370 | 35 | 4 | 4 |
| 461 | 9311464 | 372 | 1724 | 37 | 6 | 4 |
| 462 | 9311465 | 255 | 885 | 24 | 4 | 5 |
| 463 | 9311466 | 293 | 1280 | 26 | 5 | 4 |
| 464 | 9311467 | 237 | 937 | 13 | 8 | 5 |
| 465 | 9311468 | 181 | 818 | 18 | 4 | 1 |
| 466 | 9311469 | 267 | 1119 | 28 | 0 | 2 |
| 467 | 9311470 | 237 | 854 | 25 | 2 | 3 |
| 468 | 9311471 | 264 | 1121 | 27 | 3 | 3 |
| 469 | 9311472 | 210 | 820 | 19 | 4 | 4 |
| 470 | 9311473 | 258 | 1004 | 24 | 4 | 5 |
| 471 | 9311474 | 260 | 1153 | 14 | 2 | 4 |
| 472 | 9311475 | 250 | 639 | 17 | 2 | 3 |
| 473 | 9311476 | 210 | 829 | 22 | 4 | 3 |
| 474 | 9311477 | 262 | 1135 | 44 | 4 | 4 |
| 475 | 9311478 | 196 | 804 | 21 | 4 | 3 |
| 476 | 9311479 | 323 | 1443 | 31 | 1 | 4 |
| 477 | 9311480 | 300 | 1415 | 43 | 2 | 4 |
| 478 | 9311481 | 287 | 1379 | 21 | 4 | 4 |
| 479 | 9311482 | 227 | 798 | 14 | 1 | 1 |
| 480 | 9311483 | 239 | 1067 | 19 | 3 | 2 |
| 481 | 9311484 | 262 | 1380 | 43 | 2 | 5 |
| 482 | 9311485 | 227 | 1068 | 26 | 3 | 3 |
| 483 | 9311486 | 214 | 877 | 27 | 2 | 3 |
| 484 | 9311487 | 229 | 1085 | 29 | 2 | 4 |
| 485 | 9311488 | 244 | 862 | 19 | 1 | 2 |
| 486 | 9311489 | 275 | 1248 | 29 | 2 | 4 |
| 487 | 9311490 | 190 | 912 | 20 | 3 | 3 |
| 488 | 9311491 | 243 | 948 | 18 | 3 | 4 |
| 489 | 9311492 | 270 | 1048 | 33 | 4 | 3 |
| 490 | 9311493 | 215 | 734 | 25 | 1 | 5 |
| 491 | 9311494 | 306 | 1572 | 38 | 2 | 5 |
| 492 | 9311495 | 189 | 781 | 14 | 3 | 3 |
| 493 | 9311496 | 173 | 668 | 20 | 2 | 3 |
| 494 | 9311497 | 233 | 925 | 26 | 1 | 4 |
| 495 | 9311498 | 174 | 1034 | 17 | 1 | 2 |
| 496 | 9311499 | 255 | 1096 | 32 | 1 | 2 |
| 497 | 9311500 | 233 | 822 | 20 | 3 | 0 |
| 498 | 9311501 | 218 | 853 | 19 | 3 | 2 |
| 499 | 9311502 | 227 | 1077 | 21 | 2 | 3 |
| 500 | 9311503 | 292 | 1546 | 23 | 6 | 4 |
| 501 | 9311504 | 262 | 1160 | 29 | 7 | 4 |
| 502 | 9311505 | 241 | 1201 | 31 | 4 | 4 |
| 503 | 9311506 | 318 | 1430 | 26 | 0 | 2 |
| 504 | 9311507 | 252 | 1093 | 24 | 3 | 3 |
| 505 | 9311508 | 258 | 1107 | 23 | 4 | 1 |
| 506 | 9311509 | 254 | 1062 | 29 | 6 | 5 |
| 507 | 9311510 | 187 | 932 | 18 | 1 | 4 |
| 508 | 9311511 | 185 | 759 | 29 | 1 | 3 |
| 509 | 9311512 | 237 | 912 | 27 | 3 | 3 |
| 510 | 9311513 | 255 | 834 | 22 | 2 | 3 |
| 511 | 9311514 | 266 | 1269 | 24 | 4 | 2 |
| 512 | 9311515 | 289 | 1546 | 29 | 4 | 4 |
| 513 | 9311516 | 235 | 1351 | 24 | 4 | 1 |
| 514 | 9311517 | 183 | 701 | 15 | 3 | 3 |
| 515 | 9311518 | 207 | 973 | 17 | 1 | 2 |
| 516 | 9311519 | 229 | 871 | 25 | 4 | 3 |
| 517 | 9311520 | 252 | 1143 | 22 | 7 | 3 |
| 518 | 9311521 | 253 | 1040 | 20 | 3 | 1 |
| 519 | 9311522 | 315 | 1825 | 42 | 7 | 4 |
| 520 | 9311523 | 215 | 947 | 15 | 1 | 3 |
| 521 | 9311524 | 277 | 1180 | 46 | 0 | 5 |
| 522 | 9311525 | 181 | 678 | 18 | 1 | 3 |
| 523 | 9311526 | 197 | 801 | 18 | 0 | 5 |
| 524 | 9311527 | 226 | 785 | 22 | 3 | 4 |
| 525 | 9311528 | 229 | 864 | 29 | 3 | 4 |
| 526 | 9311529 | 252 | 878 | 27 | 0 | 4 |
| 527 | 9311530 | 270 | 1068 | 31 | 2 | 5 |
| 528 | 9311531 | 244 | 972 | 28 | 2 | 3 |
| 529 | 9311532 | 203 | 855 | 27 | 3 | 1 |
| 530 | 9311533 | 206 | 756 | 19 | 4 | 3 |
| 531 | 9311534 | 241 | 898 | 23 | 4 | 4 |
| 532 | 9311535 | 305 | 1374 | 31 | 4 | 2 |
| 533 | 9311536 | 371 | 1334 | 31 | 2 | 3 |
| 534 | 9311537 | 237 | 1117 | 11 | 2 | 3 |
| 535 | 9311538 | 303 | 1034 | 27 | 2 | 4 |
| 536 | 9311539 | 229 | 969 | 21 | 2 | 4 |
| 537 | 9311540 | 212 | 817 | 27 | 2 | 3 |
| 538 | 9311541 | 201 | 637 | 14 | 2 | 4 |
| 539 | 9311542 | 274 | 1087 | 28 | 3 | 4 |
| 540 | 9311543 | 192 | 811 | 13 | 4 | 3 |
| 541 | 9311544 | 186 | 728 | 19 | 1 | 3 |
| 542 | 9311545 | 187 | 728 | 19 | 2 | 3 |
| 543 | 9311546 | 419 | 1572 | 51 | 5 | 3 |
| 544 | 9311547 | 227 | 825 | 24 | 2 | 2 |
| 545 | 9311548 | 236 | 1440 | 19 | 11 | 2 |
| 546 | 9311549 | 216 | 980 | 11 | 9 | 4 |
| 547 | 9311550 | 290 | 1118 | 26 | 4 | 5 |
| 548 | 9311551 | 234 | 731 | 17 | 2 | 3 |
| 549 | 9311552 | 266 | 1157 | 39 | 2 | 3 |
| 550 | 9311553 | 193 | 800 | 19 | 4 | 2 |
| 551 | 9311554 | 248 | 1020 | 24 | 0 | 3 |
| 552 | 9311555 | 248 | 1014 | 15 | 2 | 5 |
| 553 | 9311556 | 181 | 877 | 16 | 3 | 0 |
| 554 | 9311557 | 262 | 1164 | 38 | 0 | 4 |
| 555 | 9311558 | 218 | 1017 | 23 | 1 | 4 |
| 556 | 9311559 | 203 | 692 | 23 | 3 | 6 |
| 557 | 9311560 | 253 | 1139 | 32 | 2 | 5 |
| 558 | 9311561 | 219 | 930 | 21 | 1 | 2 |
| 559 | 9311562 | 160 | 597 | 11 | 1 | 2 |
| 560 | 9311563 | 274 | 1301 | 24 | 2 | 4 |
| 561 | 9311564 | 288 | 1156 | 29 | 3 | 5 |
| 562 | 9311565 | 240 | 892 | 21 | 4 | 3 |
| 563 | 9311566 | 252 | 1180 | 10 | 2 | 2 |
| 564 | 9311567 | 194 | 913 | 17 | 3 | 2 |
| 565 | 9311568 | 328 | 1376 | 35 | 4 | 4 |
| 566 | 9311569 | 305 | 1454 | 31 | 4 | 6 |
| 567 | 9311570 | 226 | 797 | 12 | 3 | 2 |
| 568 | 9311571 | 282 | 1180 | 30 | 5 | 3 |
| 569 | 9311572 | 257 | 1374 | 32 | 0 | 4 |
| 570 | 9311573 | 293 | 1251 | 26 | 2 | 5 |
| 571 | 9311574 | 268 | 1073 | 25 | 4 | 4 |
| 572 | 9311575 | 328 | 1396 | 46 | 3 | 6 |
| 573 | 9311576 | 380 | 1719 | 42 | 7 | 2 |
| 574 | 9311577 | 228 | 1103 | 22 | 1 | 2 |
| 575 | 9311578 | 217 | 760 | 16 | 2 | 3 |
| 576 | 9311579 | 173 | 676 | 18 | 3 | 3 |
| 577 | 9311580 | 255 | 1112 | 26 | 0 | 4 |
| 578 | 9311581 | 253 | 1623 | 33 | 4 | 3 |
| 579 | 9311582 | 276 | 1284 | 38 | 3 | 4 |
| 580 | 9311583 | 352 | 1595 | 44 | 1 | 4 |
| 581 | 9311584 | 243 | 932 | 28 | 2 | 3 |
| 582 | 9311585 | 256 | 1217 | 37 | 4 | 4 |
| 583 | 9311586 | 210 | 708 | 22 | 0 | 4 |
| 584 | 9311587 | 257 | 1067 | 32 | 3 | 2 |
| 585 | 9311588 | 270 | 1210 | 37 | 2 | 3 |
| 586 | 9311589 | 261 | 1560 | 36 | 0 | 3 |
| 587 | 9311590 | 227 | 699 | 21 | 6 | 2 |
| 588 | 9311591 | 233 | 822 | 25 | 2 | 2 |
| 589 | 9311592 | 249 | 1068 | 32 | 3 | 3 |
| 590 | 9311593 | 182 | 1162 | 24 | 6 | 2 |
| 591 | 9311594 | 247 | 1388 | 31 | 2 | 2 |
| 592 | 9311595 | 244 | 1484 | 31 | 3 | 2 |
| 593 | 9311596 | 258 | 1138 | 17 | 1 | 2 |
| 594 | 9311597 | 283 | 1193 | 34 | 5 | 4 |
| 595 | 9311598 | 206 | 905 | 20 | 3 | 3 |
| 596 | 9311599 | 286 | 1440 | 34 | 2 | 1 |
| 597 | 9311600 | 239 | 970 | 30 | 6 | 5 |
| 598 | 9311601 | 228 | 1141 | 30 | 5 | 4 |
| 599 | 9311602 | 231 | 1192 | 25 | 1 | 4 |
| 600 | 9311603 | 221 | 1110 | 19 | 5 | 3 |
| 601 | 9311604 | 217 | 1055 | 18 | 5 | 3 |
| 602 | 9311605 | 244 | 1223 | 21 | 4 | 3 |
| 603 | 9311606 | 220 | 1143 | 24 | 4 | 2 |
| 604 | 9311607 | 202 | 1054 | 18 | 0 | 2 |
| 605 | 9311608 | 236 | 1275 | 30 | 3 | 4 |
| 606 | 9311609 | 224 | 1046 | 16 | 1 | 1 |
| 607 | 9311610 | 228 | 1052 | 32 | 5 | 4 |
| 608 | 9311611 | 318 | 1392 | 34 | 0 | 3 |
| 609 | 9311612 | 282 | 1022 | 26 | 4 | 2 |
| 610 | 9311613 | 302 | 933 | 20 | 2 | 4 |
| 611 | 9311614 | 218 | 807 | 14 | 2 | 1 |
| 612 | 9311615 | 371 | 1254 | 34 | 5 | 4 |
| 613 | 9311616 | 269 | 1249 | 31 | 1 | 2 |
| 614 | 9311617 | 359 | 1366 | 25 | 2 | 4 |
| 615 | 9311618 | 291 | 1504 | 31 | 2 | 4 |
| 616 | 9311619 | 266 | 912 | 13 | 9 | 4 |
| 617 | 9311620 | 229 | 1102 | 28 | 14 | 1 |
| 618 | 9311621 | 197 | 781 | 12 | 3 | 1 |
| 619 | 9311622 | 183 | 835 | 24 | 4 | 1 |
| 620 | 9311623 | 377 | 1562 | 37 | 2 | 4 |
| 621 | 9311624 | 260 | 1003 | 16 | 3 | 2 |
| 622 | 9311625 | 219 | 1071 | 24 | 3 | 3 |
| 623 | 9311626 | 271 | 778 | 27 | 5 | 3 |
| 624 | 9311627 | 173 | 655 | 15 | 4 | 1 |
| 625 | 9311628 | 205 | 673 | 21 | 6 | 4 |
| 626 | 9311629 | 354 | 1389 | 18 | 7 | 3 |
| 627 | 9311630 | 346 | 1434 | 34 | 6 | 2 |
| 628 | 9311631 | 232 | 1310 | 31 | 4 | 2 |
| 629 | 9311632 | 226 | 843 | 18 | 3 | 2 |
| 630 | 9311633 | 207 | 915 | 22 | 0 | 2 |
| 631 | 9311634 | 239 | 1271 | 28 | 1 | 1 |
| 632 | 9311635 | 257 | 1216 | 25 | 1 | 5 |
| 633 | 9311636 | 231 | 812 | 21 | 1 | 5 |
| 634 | 9311637 | 219 | 619 | 21 | 4 | 5 |
| 635 | 9311638 | 194 | 660 | 18 | 3 | 3 |
| 636 | 9311639 | 203 | 805 | 22 | 4 | 2 |
| 637 | 9311640 | 217 | 919 | 24 | 4 | 3 |
| 638 | 9311641 | 253 | 994 | 27 | 4 | 3 |
| 639 | 9311642 | 230 | 755 | 17 | 4 | 2 |
| 640 | 9311643 | 382 | 1867 | 47 | 1 | 1 |
| 641 | 9311644 | 279 | 1084 | 34 | 10 | 4 |
| 642 | 9311645 | 220 | 757 | 18 | 2 | 4 |
| 643 | 9311646 | 249 | 928 | 28 | 11 | 4 |
| 644 | 9311647 | 218 | 959 | 20 | 2 | 3 |
| 645 | 9311648 | 292 | 1368 | 46 | 8 | 3 |
| 646 | 9311649 | 177 | 805 | 15 | 1 | 3 |
| 647 | 9311650 | 182 | 781 | 14 | 1 | 2 |
| 648 | 9311651 | 308 | 1369 | 30 | 2 | 3 |
| 649 | 9311652 | 253 | 769 | 28 | 1 | 3 |
| 650 | 9311653 | 257 | 1088 | 26 | 5 | 4 |
| 651 | 9311654 | 210 | 919 | 25 | 2 | 3 |
| 652 | 9311655 | 249 | 1087 | 34 | 5 | 5 |
| 653 | 9311656 | 364 | 1655 | 30 | 6 | 3 |
| 654 | 9311657 | 311 | 1351 | 38 | 2 | 4 |
| 655 | 9311658 | 256 | 930 | 20 | 5 | 6 |
| 656 | 9311659 | 186 | 758 | 26 | 3 | 3 |
| 657 | 9311660 | 315 | 1365 | 36 | 3 | 4 |
| 658 | 9311661 | 256 | 899 | 24 | 4 | 4 |
| 659 | 9311662 | 257 | 1210 | 34 | 6 | 3 |
| 660 | 9311663 | 230 | 1099 | 25 | 5 | 3 |
| 661 | 9311664 | 186 | 601 | 23 | 0 | 5 |
| 662 | 9311665 | 280 | 1333 | 28 | 4 | 4 |
| 663 | 9311666 | 202 | 979 | 19 | 3 | 3 |
| 664 | 9311667 | 300 | 1039 | 33 | 3 | 4 |
| 665 | 9311668 | 199 | 1007 | 25 | 1 | 4 |
| 666 | 9311669 | 249 | 1197 | 28 | 0 | 3 |
| 667 | 9311670 | 290 | 1361 | 44 | 3 | 5 |
| 668 | 9311671 | 202 | 861 | 23 | 2 | 4 |
| 669 | 9311672 | 252 | 1084 | 29 | 1 | 4 |
| 670 | 9311673 | 184 | 762 | 16 | 5 | 3 |
| 671 | 9311674 | 277 | 1173 | 43 | 1 | 1 |
| 672 | 9311675 | 188 | 765 | 21 | 5 | 3 |
| 673 | 9311676 | 280 | 1390 | 42 | 2 | 4 |
| 674 | 9311677 | 236 | 1116 | 29 | 2 | 1 |
| 675 | 9311678 | 216 | 1169 | 35 | 3 | 4 |
| 676 | 9311679 | 245 | 992 | 25 | 5 | 2 |
| 677 | 9311680 | 233 | 1192 | 27 | 9 | 3 |
| 678 | 9311681 | 231 | 1045 | 27 | 3 | 2 |
| 679 | 9311682 | 302 | 1433 | 49 | 3 | 2 |
| 680 | 9311683 | 169 | 831 | 10 | 4 | 3 |
| 681 | 9311684 | 187 | 814 | 8 | 1 | 2 |
| 682 | 9311685 | 285 | 1350 | 38 | 8 | 5 |
| 683 | 9311686 | 251 | 1109 | 28 | 8 | 3 |
| 684 | 9311687 | 202 | 839 | 14 | 4 | 1 |
| 685 | 9311688 | 234 | 944 | 18 | 0 | 3 |
| 686 | 9311689 | 287 | 1300 | 29 | 1 | 2 |
| 687 | 9311690 | 339 | 1804 | 25 | 3 | 1 |
| 688 | 9311691 | 256 | 1407 | 30 | 3 | 5 |
| 689 | 9311692 | 270 | 1584 | 36 | 5 | 2 |
| 690 | 9311693 | 177 | 548 | 12 | 3 | 2 |
| 691 | 9311694 | 265 | 1484 | 23 | 5 | 3 |
| 692 | 9311695 | 192 | 890 | 20 | 5 | 2 |
| 693 | 9311696 | 258 | 1152 | 22 | 2 | 1 |
| 694 | 9311697 | 241 | 1187 | 26 | 2 | 2 |
| 695 | 9311698 | 246 | 1175 | 16 | 2 | 3 |
| 696 | 9311699 | 226 | 1019 | 13 | 2 | 5 |
| 697 | 9311700 | 239 | 892 | 12 | 4 | 5 |
| 698 | 9311701 | 331 | 1378 | 33 | 3 | 4 |
| 699 | 9311702 | 218 | 972 | 17 | 2 | 5 |
| 700 | 9311703 | 216 | 856 | 30 | 2 | 0 |
| 701 | 9311704 | 308 | 1371 | 32 | 1 | 5 |
| 702 | 9311705 | 247 | 1008 | 24 | 0 | 3 |
| 703 | 9311706 | 253 | 970 | 22 | 2 | 3 |
| 704 | 9311707 | 250 | 950 | 18 | 3 | 3 |
| 705 | 9311708 | 316 | 1261 | 39 | 6 | 4 |
| 706 | 9311709 | 184 | 818 | 23 | 2 | 2 |
| 707 | 9311710 | 250 | 1089 | 23 | 10 | 4 |
| 708 | 9311711 | 264 | 959 | 36 | 3 | 5 |
| 709 | 9311712 | 267 | 1182 | 27 | 4 | 2 |
| 710 | 9311713 | 210 | 812 | 15 | 6 | 2 |
| 711 | 9311714 | 304 | 1373 | 39 | 7 | 5 |
| 712 | 9311715 | 222 | 820 | 23 | 2 | 3 |
| 713 | 9311716 | 307 | 1316 | 31 | 3 | 2 |
| 714 | 9311717 | 218 | 680 | 18 | 1 | 1 |
| 715 | 9311718 | 303 | 1240 | 32 | 3 | 5 |
| 716 | 9311719 | 292 | 1276 | 36 | 2 | 3 |
| 717 | 9311720 | 229 | 804 | 26 | 5 | 4 |
| 718 | 9311721 | 205 | 875 | 21 | 6 | 3 |
| 719 | 9311722 | 240 | 1329 | 32 | 6 | 3 |
| 720 | 9311723 | 243 | 1343 | 32 | 2 | 3 |
| 721 | 9311724 | 229 | 1193 | 17 | 3 | 3 |
| 722 | 9311725 | 225 | 951 | 18 | 1 | 3 |
| 723 | 9311726 | 189 | 867 | 21 | 4 | 3 |
| 724 | 9311727 | 256 | 1183 | 24 | 4 | 3 |
| 725 | 9311728 | 229 | 1057 | 17 | 3 | 3 |
| 726 | 9311729 | 257 | 1282 | 17 | 11 | 3 |
| 727 | 9311730 | 264 | 1181 | 22 | 9 | 3 |
| 728 | 9311731 | 362 | 1480 | 34 | 3 | 4 |
| 729 | 9311732 | 237 | 1049 | 24 | 7 | 2 |
| 730 | 9311733 | 301 | 1240 | 27 | 1 | 5 |
| 731 | 9311734 | 251 | 1096 | 26 | 1 | 5 |
| 732 | 9311735 | 261 | 1314 | 41 | 4 | 3 |
| 733 | 9311736 | 238 | 1006 | 23 | 2 | 4 |
| 734 | 9311737 | 277 | 1121 | 33 | 5 | 4 |
| 735 | 9311738 | 237 | 1102 | 19 | 3 | 1 |
| 736 | 9311739 | 298 | 903 | 19 | 8 | 4 |
| 737 | 9311740 | 186 | 821 | 13 | 2 | 4 |
| 738 | 9311741 | 169 | 658 | 11 | 3 | 3 |
| 739 | 9311742 | 225 | 987 | 19 | 3 | 5 |
| 740 | 9311743 | 247 | 1161 | 38 | 7 | 4 |
| 741 | 9311744 | 217 | 743 | 22 | 0 | 3 |
| 742 | 9311745 | 215 | 1094 | 33 | 1 | 4 |
| 743 | 9311746 | 265 | 882 | 20 | 5 | 3 |
| 744 | 9311747 | 500 | 2174 | 58 | 6 | 5 |
| 745 | 9311748 | 343 | 1642 | 49 | 2 | 6 |
| 746 | 9311749 | 206 | 806 | 23 | 0 | 4 |
| 747 | 9311750 | 300 | 1313 | 37 | 5 | 3 |
| 748 | 9311751 | 227 | 971 | 22 | 2 | 3 |
| 749 | 9311752 | 213 | 1058 | 26 | 1 | 4 |
| 750 | 9311753 | 163 | 754 | 13 | 1 | 2 |
| 751 | 9311754 | 246 | 977 | 33 | 0 | 4 |
| 752 | 9311755 | 252 | 1092 | 24 | 4 | 1 |
| 753 | 9311756 | 256 | 1000 | 24 | 2 | 3 |
| 754 | 9311757 | 284 | 1415 | 42 | 1 | 4 |
| 755 | 9311758 | 328 | 1408 | 36 | 1 | 3 |
| 756 | 9311759 | 232 | 757 | 23 | 3 | 5 |
| 757 | 9311760 | 352 | 1095 | 34 | 1 | 5 |
| 758 | 9311761 | 245 | 1025 | 27 | 1 | 1 |
| 759 | 9311762 | 269 | 1243 | 28 | 0 | 3 |
| 760 | 9311763 | 193 | 753 | 19 | 1 | 2 |
| 761 | 9311764 | 216 | 933 | 22 | 6 | 3 |
| 762 | 9311765 | 276 | 1287 | 31 | 4 | 5 |
| 763 | 9311766 | 226 | 1168 | 37 | 2 | 4 |
| 764 | 9311767 | 211 | 1109 | 26 | 6 | 3 |
| 765 | 9311768 | 234 | 1183 | 35 | 3 | 3 |
| 766 | 9311769 | 188 | 879 | 17 | 3 | 0 |
| 767 | 9311770 | 264 | 1141 | 32 | 6 | 5 |
| 768 | 9311771 | 309 | 1435 | 14 | 8 | 3 |
| 769 | 9311772 | 217 | 831 | 28 | 4 | 2 |
| 770 | 9311773 | 197 | 836 | 29 | 4 | 2 |
| 771 | 9311774 | 225 | 1029 | 25 | 4 | 4 |
| 772 | 9311775 | 229 | 1143 | 27 | 4 | 2 |
| 773 | 9311776 | 237 | 1146 | 18 | 6 | 3 |
| 774 | 9311777 | 225 | 1210 | 18 | 7 | 3 |
| 775 | 9311778 | 190 | 965 | 14 | 2 | 2 |
| 776 | 9311779 | 240 | 1226 | 25 | 2 | 4 |
| 777 | 9311780 | 318 | 1670 | 16 | 4 | 5 |
| 778 | 9311781 | 217 | 1105 | 14 | 0 | 1 |
| 779 | 9311782 | 213 | 950 | 21 | 4 | 3 |
| 780 | 9311783 | 279 | 1138 | 24 | 2 | 3 |
| 781 | 9311784 | 170 | 777 | 19 | 6 | 3 |
| 782 | 9311785 | 207 | 935 | 16 | 5 | 2 |
| 783 | 9311786 | 233 | 1064 | 15 | 2 | 4 |
| 784 | 9311787 | 308 | 1248 | 34 | 1 | 2 |
| 785 | 9311788 | 336 | 1518 | 26 | 1 | 5 |
| 786 | 9311789 | 240 | 868 | 30 | 4 | 4 |
| 787 | 9311790 | 321 | 1677 | 31 | 3 | 5 |
| 788 | 9311791 | 337 | 1560 | 51 | 1 | 5 |
| 789 | 9311792 | 222 | 1034 | 29 | 0 | 2 |
| 790 | 9311793 | 286 | 1150 | 25 | 2 | 5 |
| 791 | 9311794 | 270 | 898 | 19 | 0 | 3 |
| 792 | 9311795 | 227 | 1015 | 19 | 2 | 4 |
| 793 | 9311796 | 192 | 675 | 15 | 3 | 2 |
| 794 | 9311797 | 338 | 1337 | 33 | 3 | 3 |
| 795 | 9311798 | 262 | 900 | 19 | 3 | 3 |
| 796 | 9311799 | 170 | 671 | 12 | 11 | 2 |
| 797 | 9311800 | 193 | 802 | 17 | 3 | 1 |
| 798 | 9311801 | 205 | 765 | 19 | 5 | 2 |
| 799 | 9311802 | 283 | 1378 | 32 | 0 | 3 |
| 800 | 9311803 | 205 | 916 | 8 | 1 | 3 |
| 801 | 9311804 | 269 | 1326 | 29 | 3 | 3 |
| 802 | 9311805 | 241 | 1248 | 26 | 0 | 3 |
| 803 | 9311806 | 178 | 796 | 13 | 1 | 2 |
| 804 | 9311807 | 189 | 895 | 19 | 0 | 2 |
| 805 | 9311808 | 241 | 915 | 24 | 3 | 5 |
| 806 | 9311809 | 433 | 1748 | 62 | 2 | 5 |
| 807 | 9311810 | 299 | 1277 | 38 | 12 | 5 |
| 808 | 9311811 | 279 | 1097 | 36 | 7 | 3 |
| 809 | 9311812 | 242 | 1096 | 16 | 2 | 3 |
| 810 | 9311813 | 278 | 1126 | 21 | 4 | 1 |
| 811 | 9311814 | 198 | 988 | 19 | 1 | 2 |
| 812 | 9311815 | 238 | 1314 | 23 | 5 | 4 |
| 813 | 9311816 | 356 | 1687 | 41 | 9 | 3 |
| 814 | 9311817 | 223 | 1114 | 30 | 1 | 3 |
| 815 | 9311818 | 182 | 628 | 15 | 0 | 3 |
| 816 | 9311819 | 283 | 1037 | 18 | 4 | 4 |
| 817 | 9311820 | 306 | 1319 | 26 | 2 | 3 |
| 818 | 9311821 | 208 | 934 | 21 | 3 | 4 |
| 819 | 9311822 | 216 | 769 | 23 | 1 | 3 |
| 820 | 9311823 | 322 | 1428 | 32 | 4 | 6 |
| 821 | 9311824 | 219 | 784 | 14 | 3 | 2 |
| 822 | 9311825 | 321 | 1303 | 17 | 2 | 6 |
| 823 | 9311826 | 216 | 999 | 24 | 3 | 2 |
| 824 | 9311827 | 200 | 968 | 13 | 3 | 3 |
| 825 | 9311828 | 239 | 1092 | 31 | 0 | 3 |
| 826 | 9311829 | 295 | 1084 | 22 | 2 | 2 |
| 827 | 9311830 | 260 | 1250 | 27 | 3 | 4 |
| 828 | 9311831 | 344 | 1526 | 36 | 4 | 3 |
| 829 | 9311832 | 238 | 1066 | 21 | 4 | 2 |
| 830 | 9311833 | 208 | 939 | 19 | 6 | 1 |
| 831 | 9311834 | 288 | 1385 | 31 | 3 | 5 |
| 832 | 9311835 | 224 | 981 | 25 | 4 | 4 |
| 833 | 9311836 | 204 | 904 | 18 | 0 | 2 |
| 834 | 9311837 | 249 | 1084 | 29 | 4 | 3 |
| 835 | 9311838 | 206 | 809 | 24 | 1 | 2 |
| 836 | 9311839 | 246 | 1080 | 34 | 3 | 3 |
| 837 | 9311840 | 202 | 907 | 22 | 0 | 3 |
| 838 | 9311841 | 287 | 1141 | 33 | 3 | 4 |
| 839 | 9311842 | 312 | 1424 | 37 | 4 | 5 |
| 840 | 9311843 | 176 | 520 | 13 | 3 | 4 |
| 841 | 9311844 | 278 | 928 | 28 | 1 | 2 |
| 842 | 9311845 | 227 | 890 | 25 | 0 | 2 |
| 843 | 9311846 | 257 | 1166 | 27 | 2 | 4 |
| 844 | 9311847 | 176 | 690 | 14 | 0 | 2 |
| 845 | 9311848 | 389 | 1542 | 43 | 9 | 5 |
| 846 | 9311849 | 275 | 914 | 28 | 1 | 4 |
| 847 | 9311850 | 230 | 1175 | 24 | 2 | 3 |
| 848 | 9311851 | 209 | 791 | 21 | 9 | 3 |
| 849 | 9311852 | 316 | 1319 | 37 | 2 | 1 |
| 850 | 9311853 | 288 | 959 | 36 | 0 | 4 |
| 851 | 9311854 | 264 | 1185 | 32 | 2 | 5 |
| 852 | 9311855 | 222 | 960 | 31 | 4 | 2 |
| 853 | 9311856 | 262 | 1299 | 27 | 4 | 2 |
| 854 | 9311857 | 164 | 632 | 13 | 4 | 2 |
| 855 | 9311858 | 370 | 1622 | 47 | 6 | 2 |
| 856 | 9311859 | 169 | 558 | 12 | 4 | 2 |
| 857 | 9311860 | 300 | 1688 | 33 | 4 | 4 |
| 858 | 9311861 | 323 | 1211 | 47 | 5 | 4 |
| 859 | 9311862 | 269 | 1175 | 17 | 5 | 3 |
| 860 | 9311863 | 191 | 795 | 21 | 2 | 3 |
| 861 | 9311864 | 213 | 936 | 20 | 5 | 2 |
| 862 | 9311865 | 223 | 867 | 23 | 2 | 4 |
| 863 | 9311866 | 270 | 1435 | 25 | 2 | 2 |
| 864 | 9311867 | 189 | 1041 | 15 | 4 | 2 |
| 865 | 9311868 | 271 | 1105 | 26 | 4 | 3 |
| 866 | 9311869 | 218 | 800 | 31 | 5 | 5 |
| 867 | 9311870 | 288 | 1133 | 39 | 7 | 2 |
| 868 | 9311871 | 421 | 1875 | 34 | 4 | 4 |
| 869 | 9311872 | 258 | 1289 | 23 | 10 | 3 |
| 870 | 9311873 | 315 | 1333 | 32 | 8 | 5 |
| 871 | 9311874 | 255 | 1259 | 27 | 8 | 3 |
| 872 | 9311875 | 277 | 1107 | 26 | 1 | 5 |
| 873 | 9311876 | 201 | 864 | 23 | 2 | 3 |
| 874 | 9311877 | 200 | 734 | 14 | 1 | 4 |
| 875 | 9311878 | 328 | 1462 | 47 | 8 | 3 |
| 876 | 9311879 | 390 | 1514 | 55 | 3 | 4 |
| 877 | 9311880 | 264 | 1056 | 26 | 6 | 4 |
| 878 | 9311881 | 238 | 890 | 25 | 6 | 4 |
| 879 | 9311882 | 320 | 1314 | 45 | 3 | 4 |
| 880 | 9311883 | 271 | 946 | 27 | 5 | 5 |
| 881 | 9311884 | 305 | 1485 | 37 | 5 | 3 |
| 882 | 9311885 | 244 | 959 | 25 | 8 | 4 |
| 883 | 9311886 | 240 | 659 | 19 | 0 | 2 |
| 884 | 9311887 | 291 | 1193 | 38 | 3 | 3 |
| 885 | 9311888 | 399 | 1754 | 38 | 2 | 4 |
| 886 | 9311889 | 296 | 1180 | 35 | 2 | 5 |
| 887 | 9311890 | 220 | 791 | 8 | 2 | 5 |
| 888 | 9311891 | 361 | 1483 | 37 | 3 | 4 |
| 889 | 9311892 | 208 | 788 | 16 | 4 | 3 |
| 890 | 9311893 | 251 | 1115 | 26 | 4 | 2 |
| 891 | 9311894 | 323 | 1289 | 35 | 1 | 3 |
| 892 | 9311895 | 260 | 1242 | 22 | 3 | 5 |
| 893 | 9311896 | 258 | 1283 | 22 | 2 | 3 |
| 894 | 9311897 | 197 | 552 | 15 | 5 | 3 |
| 895 | 9311898 | 297 | 1451 | 31 | 7 | 4 |
| 896 | 9311899 | 283 | 1312 | 24 | 2 | 3 |
| 897 | 9311900 | 284 | 1512 | 41 | 8 | 4 |
| 898 | 9311901 | 212 | 865 | 14 | 2 | 2 |
| 899 | 9311902 | 303 | 1425 | 31 | 9 | 4 |
| 900 | 9311903 | 210 | 1080 | 21 | 3 | 2 |
| 901 | 9311904 | 382 | 1898 | 39 | 7 | 4 |
| 902 | 9311905 | 312 | 1109 | 25 | 4 | 1 |
| 903 | 9311906 | 169 | 687 | 13 | 6 | 2 |
| 904 | 9311907 | 238 | 648 | 19 | 8 | 3 |
| 905 | 9311908 | 206 | 878 | 18 | 2 | 3 |
| 906 | 9311909 | 313 | 1299 | 23 | 3 | 4 |
| 907 | 9311910 | 247 | 961 | 13 | 0 | 1 |
| 908 | 9311911 | 296 | 1312 | 29 | 1 | 4 |
| 909 | 9311912 | 215 | 1064 | 28 | 0 | 3 |
| 910 | 9311913 | 208 | 716 | 15 | 1 | 2 |
| 911 | 9311914 | 219 | 978 | 21 | 0 | 2 |
| 912 | 9311915 | 405 | 1677 | 38 | 1 | 3 |
| 913 | 9311916 | 254 | 1120 | 20 | 1 | 4 |
| 914 | 9311917 | 240 | 1106 | 20 | 3 | 4 |
| 915 | 9311918 | 208 | 924 | 25 | 2 | 3 |
| 916 | 9311919 | 459 | 1632 | 42 | 4 | 4 |
| 917 | 9311920 | 220 | 971 | 31 | 2 | 4 |
| 918 | 9311921 | 301 | 1773 | 23 | 3 | 4 |
| 919 | 9311922 | 238 | 1331 | 27 | 0 | 3 |
| 920 | 9311923 | 239 | 1242 | 25 | 0 | 3 |
| 921 | 9311924 | 305 | 1359 | 39 | 3 | 4 |
| 922 | 9311925 | 500 | 2387 | 49 | 2 | 3 |
| 923 | 9311926 | 277 | 1253 | 34 | 2 | 2 |
| 924 | 9311927 | 252 | 1091 | 26 | 3 | 4 |
| 925 | 9311928 | 232 | 962 | 21 | 0 | 3 |
| 926 | 9311929 | 245 | 1027 | 24 | 1 | 2 |
| 927 | 9311930 | 287 | 1436 | 39 | 4 | 3 |
| 928 | 9311931 | 204 | 812 | 25 | 1 | 3 |
| 929 | 9311932 | 340 | 1193 | 36 | 3 | 6 |
| 930 | 9311933 | 222 | 995 | 22 | 4 | 3 |
| 931 | 9311934 | 243 | 1038 | 29 | 4 | 3 |
| 932 | 9311935 | 218 | 794 | 21 | 4 | 4 |
| 933 | 9311936 | 231 | 1045 | 29 | 0 | 1 |
| 934 | 9311937 | 246 | 954 | 29 | 4 | 5 |
| 935 | 9311938 | 230 | 1027 | 25 | 9 | 3 |
| 936 | 9311939 | 161 | 550 | 12 | 4 | 3 |
| 937 | 9311940 | 260 | 1281 | 34 | 8 | 2 |
| 938 | 9311941 | 326 | 1563 | 33 | 2 | 4 |
| 939 | 9311942 | 219 | 947 | 25 | 0 | 3 |
| 940 | 9311943 | 233 | 970 | 27 | 6 | 3 |
| 941 | 9311944 | 244 | 995 | 31 | 5 | 3 |
| 942 | 9311945 | 204 | 706 | 19 | 2 | 3 |
| 943 | 9311946 | 265 | 1234 | 26 | 0 | 3 |
| 944 | 9311947 | 283 | 1432 | 25 | 1 | 3 |
| 945 | 9311948 | 226 | 1156 | 19 | 2 | 2 |
| 946 | 9311949 | 231 | 1200 | 24 | 6 | 2 |
| 947 | 9311950 | 213 | 850 | 21 | 10 | 3 |
| 948 | 9311951 | 280 | 1418 | 37 | 2 | 3 |
| 949 | 9311952 | 258 | 1197 | 25 | 4 | 2 |
| 950 | 9311953 | 180 | 828 | 9 | 9 | 2 |
| 951 | 9311954 | 276 | 1466 | 30 | 3 | 4 |
| 952 | 9311955 | 305 | 1169 | 32 | 3 | 4 |
| 953 | 9311956 | 173 | 713 | 22 | 2 | 4 |
| 954 | 9311957 | 411 | 2425 | 34 | 4 | 1 |
| 955 | 9311958 | 215 | 997 | 29 | 1 | 2 |
| 956 | 9311959 | 251 | 1250 | 26 | 2 | 4 |
| 957 | 9311960 | 283 | 1455 | 36 | 4 | 4 |
| 958 | 9311961 | 321 | 1494 | 31 | 7 | 3 |
| 959 | 9311962 | 283 | 1468 | 32 | 5 | 4 |
| 960 | 9311963 | 299 | 1034 | 34 | 6 | 2 |
| 961 | 9311964 | 235 | 837 | 18 | 1 | 4 |
| 962 | 9311965 | 306 | 1426 | 33 | 3 | 5 |
| 963 | 9311966 | 400 | 1573 | 34 | 2 | 6 |
| 964 | 9311967 | 247 | 1185 | 23 | 6 | 1 |
| 965 | 9311968 | 291 | 1183 | 34 | 2 | 5 |
| 966 | 9311969 | 310 | 1132 | 28 | 0 | 4 |
| 967 | 9311970 | 208 | 1007 | 17 | 1 | 2 |
| 968 | 9311971 | 238 | 768 | 31 | 4 | 4 |
| 969 | 9311972 | 235 | 1167 | 19 | 9 | 3 |
| 970 | 9311973 | 231 | 1153 | 23 | 0 | 2 |
| 971 | 9311974 | 182 | 831 | 15 | 1 | 3 |
| 972 | 9311975 | 214 | 844 | 14 | 7 | 3 |
| 973 | 9311976 | 296 | 1243 | 38 | 4 | 2 |
| 974 | 9311977 | 219 | 771 | 18 | 9 | 4 |
| 975 | 9311978 | 300 | 1488 | 39 | 1 | 4 |
| 976 | 9311979 | 234 | 940 | 13 | 4 | 4 |
| 977 | 9311980 | 207 | 729 | 11 | 6 | 2 |
| 978 | 9311981 | 270 | 932 | 36 | 4 | 5 |
| 979 | 9311982 | 202 | 779 | 21 | 5 | 2 |
| 980 | 9311983 | 206 | 617 | 14 | 0 | 5 |
| 981 | 9311984 | 245 | 1099 | 18 | 6 | 3 |
| 982 | 9311985 | 255 | 994 | 27 | 1 | 5 |
| 983 | 9311986 | 278 | 878 | 29 | 5 | 4 |
| 984 | 9311987 | 215 | 867 | 23 | 9 | 3 |
| 985 | 9311988 | 221 | 739 | 26 | 4 | 5 |
| 986 | 9311989 | 294 | 1377 | 27 | 1 | 3 |
| 987 | 9311990 | 231 | 1024 | 21 | 2 | 3 |
| 988 | 9311991 | 344 | 1616 | 37 | 5 | 2 |
| 989 | 9311992 | 258 | 1096 | 23 | 4 | 2 |
| 990 | 9311993 | 206 | 1005 | 23 | 0 | 4 |
| 991 | 9311994 | 364 | 1576 | 32 | 5 | 3 |
| 992 | 9311995 | 234 | 1164 | 31 | 3 | 4 |
| 993 | 9311996 | 219 | 981 | 16 | 1 | 5 |
| 994 | 9311997 | 293 | 1383 | 23 | 5 | 4 |
| 995 | 9311998 | 230 | 804 | 25 | 0 | 4 |
| 996 | 9311999 | 240 | 1179 | 20 | 5 | 4 |
| 997 | 9312000 | 242 | 962 | 23 | 6 | 4 |
| 998 | 9312001 | 225 | 1019 | 29 | 4 | 3 |
| 999 | 9312002 | 227 | 844 | 20 | 1 | 4 |
| 1000 | 9312003 | 310 | 1076 | 33 | 3 | 6 |
| 1001 | 9312004 | 233 | 1046 | 12 | 3 | 4 |
| 1002 | 9312005 | 245 | 896 | 17 | 1 | 3 |
| 1003 | 9312006 | 272 | 1186 | 30 | 4 | 5 |
| 1004 | 9312007 | 352 | 1382 | 48 | 3 | 5 |
| 1005 | 9312008 | 245 | 1167 | 28 | 3 | 4 |
| 1006 | 9312009 | 317 | 1067 | 23 | 2 | 5 |
| 1007 | 9312010 | 208 | 987 | 20 | 1 | 2 |
| 1008 | 9312011 | 500 | 1770 | 54 | 1 | 6 |
| 1009 | 9312012 | 231 | 1015 | 30 | 2 | 1 |
| 1010 | 9312013 | 374 | 1389 | 49 | 3 | 5 |
| 1011 | 9312014 | 228 | 1006 | 30 | 1 | 4 |
| 1012 | 9312015 | 193 | 963 | 24 | 6 | 3 |
| 1013 | 9312016 | 201 | 762 | 18 | 0 | 2 |
| 1014 | 9312017 | 326 | 1339 | 31 | 1 | 5 |
| 1015 | 9312018 | 239 | 1087 | 35 | 5 | 4 |
| 1016 | 9312019 | 302 | 1234 | 35 | 1 | 4 |
| 1017 | 9312020 | 189 | 831 | 14 | 1 | 2 |
| 1018 | 9312021 | 188 | 718 | 20 | 0 | 3 |
| 1019 | 9312022 | 244 | 900 | 26 | 4 | 5 |
| 1020 | 9312023 | 168 | 695 | 19 | 2 | 3 |
| 1021 | 9312024 | 312 | 1464 | 51 | 8 | 4 |
| 1022 | 9312025 | 234 | 1261 | 34 | 2 | 5 |
| 1023 | 9312026 | 186 | 805 | 17 | 2 | 3 |
| 1024 | 9312027 | 218 | 1208 | 34 | 3 | 2 |
| 1025 | 9312028 | 191 | 751 | 20 | 2 | 2 |
| 1026 | 9312029 | 216 | 1105 | 22 | 9 | 3 |
| 1027 | 9312030 | 187 | 805 | 18 | 0 | 0 |
| 1028 | 9312031 | 300 | 1480 | 53 | 3 | 4 |
| 1029 | 9312032 | 340 | 1858 | 58 | 2 | 2 |
| 1030 | 9312033 | 225 | 798 | 20 | 4 | 3 |
| 1031 | 9312034 | 228 | 1033 | 36 | 2 | 4 |
| 1032 | 9312035 | 214 | 1129 | 26 | 1 | 2 |
| 1033 | 9312036 | 246 | 1239 | 24 | 4 | 1 |
| 1034 | 9312037 | 298 | 1369 | 37 | 0 | 2 |
| 1035 | 9312038 | 228 | 1017 | 17 | 6 | 2 |
| 1036 | 9312039 | 209 | 883 | 27 | 7 | 3 |
| 1037 | 9312040 | 259 | 1048 | 18 | 5 | 5 |
| 1038 | 9312041 | 224 | 1033 | 18 | 2 | 3 |
| 1039 | 9312042 | 289 | 1631 | 30 | 3 | 3 |
| 1040 | 9312043 | 175 | 562 | 18 | 5 | 2 |
| 1041 | 9312044 | 276 | 1513 | 33 | 3 | 3 |
| 1042 | 9312045 | 213 | 810 | 17 | 3 | 3 |
| 1043 | 9312046 | 191 | 1057 | 13 | 7 | 1 |
| 1044 | 9312047 | 269 | 1063 | 35 | 5 | 4 |
| 1045 | 9312048 | 287 | 1532 | 41 | 6 | 4 |
| 1046 | 9312049 | 226 | 910 | 26 | 4 | 5 |
| 1047 | 9312050 | 185 | 633 | 14 | 4 | 4 |
| 1048 | 9312051 | 275 | 952 | 20 | 1 | 3 |
| 1049 | 9312052 | 203 | 740 | 13 | 2 | 6 |
| 1050 | 9312053 | 215 | 881 | 14 | 2 | 3 |
| 1051 | 9312054 | 323 | 1124 | 22 | 3 | 3 |
| 1052 | 9312055 | 255 | 1011 | 12 | 1 | 4 |
| 1053 | 9312056 | 242 | 962 | 23 | 2 | 4 |
| 1054 | 9312057 | 359 | 1349 | 30 | 4 | 4 |
| 1055 | 9312058 | 289 | 1188 | 40 | 5 | 5 |
| 1056 | 9312059 | 210 | 859 | 23 | 6 | 3 |
| 1057 | 9312060 | 364 | 1453 | 44 | 1 | 5 |
| 1058 | 9312061 | 245 | 977 | 20 | 2 | 4 |
| 1059 | 9312062 | 276 | 1178 | 30 | 7 | 1 |
| 1060 | 9312063 | 267 | 1088 | 23 | 4 | 3 |
| 1061 | 9312064 | 225 | 799 | 17 | 2 | 3 |
| 1062 | 9312065 | 205 | 873 | 16 | 6 | 3 |
| 1063 | 9312066 | 279 | 1258 | 27 | 1 | 3 |
| 1064 | 9312067 | 255 | 1071 | 25 | 0 | 4 |
| 1065 | 9312068 | 272 | 1443 | 32 | 4 | 1 |
| 1066 | 9312069 | 228 | 969 | 18 | 5 | 4 |
| 1067 | 9312070 | 271 | 1214 | 25 | 2 | 6 |
| 1068 | 9312071 | 270 | 1003 | 26 | 1 | 2 |
| 1069 | 9312072 | 295 | 1170 | 45 | 2 | 4 |
| 1070 | 9312073 | 208 | 872 | 16 | 3 | 2 |
| 1071 | 9312074 | 246 | 951 | 27 | 1 | 4 |
| 1072 | 9312075 | 186 | 971 | 17 | 2 | 2 |
| 1073 | 9312076 | 216 | 866 | 25 | 3 | 4 |
| 1074 | 9312077 | 213 | 973 | 18 | 3 | 1 |
| 1075 | 9312078 | 299 | 1397 | 30 | 3 | 6 |
| 1076 | 9312079 | 264 | 1027 | 38 | 1 | 3 |
| 1077 | 9312080 | 246 | 964 | 16 | 5 | 3 |
| 1078 | 9312081 | 242 | 1092 | 11 | 2 | 3 |
| 1079 | 9312082 | 252 | 1081 | 24 | 2 | 3 |
| 1080 | 9312083 | 192 | 1045 | 19 | 2 | 1 |
| 1081 | 9312084 | 198 | 730 | 20 | 6 | 1 |
| 1082 | 9312085 | 361 | 1515 | 25 | 0 | 3 |
| 1083 | 9312086 | 206 | 899 | 18 | 5 | 3 |
| 1084 | 9312087 | 257 | 1161 | 35 | 9 | 3 |
| 1085 | 9312088 | 284 | 1019 | 31 | 2 | 5 |
| 1086 | 9312089 | 244 | 1107 | 17 | 2 | 4 |
| 1087 | 9312090 | 234 | 887 | 15 | 2 | 4 |
| 1088 | 9312091 | 166 | 562 | 14 | 6 | 4 |
| 1089 | 9312092 | 216 | 1068 | 17 | 4 | 2 |
| 1090 | 9312093 | 220 | 999 | 25 | 1 | 3 |
| 1091 | 9312094 | 244 | 1158 | 21 | 4 | 3 |
| 1092 | 9312095 | 237 | 1065 | 21 | 4 | 4 |
| 1093 | 9312096 | 256 | 1288 | 19 | 4 | 5 |
| 1094 | 9312097 | 209 | 867 | 20 | 3 | 1 |
| 1095 | 9312098 | 230 | 949 | 27 | 3 | 4 |
| 1096 | 9312099 | 355 | 2026 | 49 | 4 | 3 |
| 1097 | 9312100 | 240 | 1056 | 26 | 0 | 4 |
| 1098 | 9312101 | 284 | 1009 | 25 | 1 | 3 |
| 1099 | 9312102 | 252 | 976 | 22 | 1 | 5 |
| 1100 | 9312103 | 182 | 800 | 20 | 2 | 2 |
| 1101 | 9312104 | 285 | 1171 | 26 | 5 | 3 |
| 1102 | 9312105 | 261 | 1213 | 34 | 2 | 4 |
| 1103 | 9312106 | 204 | 1103 | 12 | 0 | 1 |
| 1104 | 9312107 | 196 | 642 | 14 | 3 | 3 |
| 1105 | 9312108 | 207 | 912 | 15 | 3 | 1 |
| 1106 | 9312109 | 250 | 1092 | 20 | 3 | 2 |
| 1107 | 9312110 | 316 | 1125 | 33 | 1 | 5 |
| 1108 | 9312111 | 164 | 682 | 18 | 1 | 4 |
| 1109 | 9312112 | 160 | 612 | 13 | 3 | 1 |
| 1110 | 9312113 | 203 | 1041 | 19 | 4 | 4 |
| 1111 | 9312114 | 220 | 830 | 14 | 1 | 2 |
| 1112 | 9312115 | 264 | 1170 | 31 | 3 | 4 |
| 1113 | 9312116 | 194 | 802 | 19 | 1 | 2 |
| 1114 | 9312117 | 217 | 904 | 22 | 1 | 2 |
| 1115 | 9312118 | 197 | 713 | 21 | 9 | 1 |
| 1116 | 9312119 | 209 | 1022 | 22 | 3 | 2 |
| 1117 | 9312120 | 242 | 1014 | 21 | 8 | 4 |
| 1118 | 9312121 | 310 | 1433 | 24 | 8 | 2 |
| 1119 | 9312122 | 235 | 1202 | 22 | 5 | 4 |
| 1120 | 9312123 | 310 | 1580 | 26 | 7 | 4 |
| 1121 | 9312124 | 277 | 1388 | 21 | 4 | 5 |
| 1122 | 9312125 | 194 | 732 | 16 | 11 | 3 |
| 1123 | 9312126 | 214 | 926 | 21 | 0 | 2 |
| 1124 | 9312127 | 239 | 1181 | 22 | 4 | 2 |
| 1125 | 9312128 | 282 | 1503 | 31 | 3 | 2 |
| 1126 | 9312129 | 209 | 999 | 27 | 7 | 4 |
| 1127 | 9312130 | 256 | 1324 | 37 | 4 | 2 |
| 1128 | 9312131 | 308 | 1412 | 36 | 6 | 5 |
| 1129 | 9312132 | 273 | 1161 | 34 | 7 | 4 |
| 1130 | 9312133 | 263 | 1189 | 31 | 5 | 2 |
| 1131 | 9312134 | 259 | 1278 | 19 | 6 | 3 |
| 1132 | 9312135 | 237 | 1395 | 17 | 4 | 4 |
| 1133 | 9312136 | 170 | 741 | 19 | 3 | 4 |
| 1134 | 9312137 | 251 | 1295 | 15 | 2 | 2 |
| 1135 | 9312138 | 243 | 1201 | 26 | 4 | 2 |
| 1136 | 9312139 | 303 | 1119 | 29 | 6 | 4 |
| 1137 | 9312140 | 277 | 1173 | 28 | 1 | 3 |
| 1138 | 9312141 | 246 | 986 | 28 | 2 | 3 |
| 1139 | 9312142 | 219 | 1006 | 22 | 1 | 4 |
| 1140 | 9312143 | 305 | 1239 | 18 | 2 | 3 |
| 1141 | 9312144 | 197 | 848 | 18 | 1 | 3 |
| 1142 | 9312145 | 343 | 1609 | 39 | 3 | 3 |
| 1143 | 9312146 | 267 | 1192 | 24 | 2 | 3 |
| 1144 | 9312147 | 227 | 951 | 26 | 2 | 2 |
| 1145 | 9312148 | 184 | 704 | 13 | 1 | 6 |
| 1146 | 9312149 | 260 | 1062 | 7 | 3 | 5 |
| 1147 | 9312150 | 315 | 1667 | 40 | 5 | 3 |
| 1148 | 9312151 | 292 | 1307 | 17 | 3 | 4 |
| 1149 | 9312152 | 210 | 818 | 20 | 0 | 3 |
| 1150 | 9312153 | 262 | 1104 | 34 | 5 | 3 |
| 1151 | 9312154 | 268 | 1000 | 18 | 2 | 2 |
| 1152 | 9312155 | 282 | 1061 | 34 | 3 | 4 |
| 1153 | 9312156 | 269 | 1131 | 31 | 3 | 4 |
| 1154 | 9312157 | 242 | 1068 | 17 | 14 | 4 |
| 1155 | 9312158 | 164 | 588 | 10 | 3 | 0 |
| 1156 | 9312159 | 236 | 1236 | 14 | 1 | 4 |
| 1157 | 9312160 | 234 | 1011 | 31 | 0 | 3 |
| 1158 | 9312161 | 390 | 1280 | 41 | 3 | 5 |
| 1159 | 9312162 | 248 | 1176 | 29 | 3 | 2 |
| 1160 | 9312163 | 250 | 1100 | 24 | 3 | 2 |
| 1161 | 9312164 | 292 | 1414 | 38 | 12 | 2 |
| 1162 | 9312165 | 245 | 1221 | 39 | 3 | 3 |
| 1163 | 9312166 | 240 | 1072 | 30 | 5 | 4 |
| 1164 | 9312167 | 187 | 898 | 16 | 4 | 3 |
| 1165 | 9312168 | 245 | 818 | 16 | 4 | 2 |
| 1166 | 9312169 | 172 | 607 | 14 | 5 | 0 |
| 1167 | 9312170 | 173 | 748 | 12 | 5 | 4 |
| 1168 | 9312171 | 285 | 1230 | 32 | 4 | 5 |
| 1169 | 9312172 | 220 | 1018 | 25 | 1 | 3 |
| 1170 | 9312173 | 219 | 951 | 14 | 0 | 3 |
| 1171 | 9312174 | 165 | 803 | 27 | 2 | 3 |
| 1172 | 9312175 | 312 | 1301 | 20 | 2 | 5 |
| 1173 | 9312176 | 264 | 1413 | 33 | 4 | 2 |
| 1174 | 9312177 | 209 | 789 | 18 | 2 | 3 |
| 1175 | 9312178 | 191 | 788 | 19 | 3 | 4 |
| 1176 | 9312179 | 216 | 1021 | 20 | 3 | 3 |
| 1177 | 9312180 | 266 | 1056 | 14 | 4 | 5 |
| 1178 | 9312181 | 458 | 1577 | 44 | 2 | 5 |
| 1179 | 9312182 | 220 | 1023 | 25 | 1 | 5 |
| 1180 | 9312183 | 299 | 1253 | 19 | 1 | 4 |
| 1181 | 9312184 | 274 | 1363 | 21 | 2 | 1 |
| 1182 | 9312185 | 268 | 1393 | 36 | 3 | 5 |
| 1183 | 9312186 | 253 | 844 | 10 | 0 | 4 |
| 1184 | 9312187 | 275 | 1132 | 27 | 1 | 5 |
| 1185 | 9312188 | 328 | 1282 | 43 | 1 | 6 |
| 1186 | 9312189 | 208 | 1148 | 20 | 4 | 1 |
| 1187 | 9312190 | 206 | 992 | 28 | 7 | 3 |
| 1188 | 9312191 | 290 | 1564 | 34 | 4 | 4 |
| 1189 | 9312192 | 305 | 1440 | 36 | 2 | 3 |
| 1190 | 9312193 | 278 | 988 | 24 | 1 | 5 |
| 1191 | 9312194 | 299 | 1515 | 30 | 6 | 3 |
| 1192 | 9312195 | 295 | 1288 | 37 | 3 | 6 |
| 1193 | 9312196 | 244 | 880 | 33 | 2 | 5 |
| 1194 | 9312197 | 337 | 1152 | 39 | 5 | 5 |
| 1195 | 9312198 | 215 | 957 | 25 | 6 | 3 |
| 1196 | 9312199 | 276 | 930 | 25 | 4 | 4 |
| 1197 | 9312200 | 278 | 1107 | 32 | 0 | 3 |
| 1198 | 9312201 | 213 | 1071 | 35 | 2 | 2 |
| 1199 | 9312202 | 201 | 788 | 31 | 0 | 3 |
| 1200 | 9312203 | 272 | 1381 | 29 | 4 | 2 |
| 1201 | 9312204 | 239 | 950 | 34 | 5 | 3 |
| 1202 | 9312205 | 234 | 1114 | 28 | 4 | 3 |
| 1203 | 9312206 | 230 | 1130 | 25 | 1 | 2 |
| 1204 | 9312207 | 216 | 1126 | 26 | 2 | 1 |
| 1205 | 9312208 | 324 | 1474 | 32 | 3 | 3 |
| 1206 | 9312209 | 184 | 817 | 23 | 4 | 2 |
| 1207 | 9312210 | 229 | 902 | 31 | 6 | 3 |
| 1208 | 9312211 | 304 | 1365 | 34 | 5 | 5 |
| 1209 | 9312212 | 301 | 1581 | 40 | 7 | 4 |
| 1210 | 9312213 | 294 | 1501 | 34 | 6 | 1 |
| 1211 | 9312214 | 224 | 998 | 16 | 5 | 3 |
| 1212 | 9312215 | 379 | 2073 | 50 | 2 | 3 |
| 1213 | 9312216 | 290 | 1352 | 39 | 6 | 4 |
| 1214 | 9312217 | 216 | 1208 | 20 | 4 | 3 |
| 1215 | 9312218 | 223 | 901 | 26 | 2 | 4 |
| 1216 | 9312219 | 271 | 1249 | 32 | 4 | 4 |
| 1217 | 9312220 | 231 | 1125 | 24 | 3 | 1 |
| 1218 | 9312221 | 221 | 903 | 23 | 0 | 3 |
| 1219 | 9312222 | 228 | 977 | 18 | 2 | 5 |
| 1220 | 9312223 | 249 | 1294 | 34 | 4 | 2 |
| 1221 | 9312224 | 270 | 1401 | 23 | 2 | 2 |
| 1222 | 9312225 | 237 | 888 | 23 | 3 | 4 |
| 1223 | 9312226 | 377 | 1685 | 38 | 6 | 4 |
| 1224 | 9312227 | 240 | 1156 | 27 | 7 | 1 |
| 1225 | 9312228 | 290 | 1451 | 19 | 1 | 4 |
| 1226 | 9312229 | 178 | 540 | 12 | 0 | 1 |
| 1227 | 9312230 | 262 | 1038 | 22 | 3 | 5 |
| 1228 | 9312231 | 213 | 904 | 21 | 5 | 2 |
| 1229 | 9312232 | 500 | 1971 | 31 | 3 | 4 |
| 1230 | 9312233 | 253 | 1073 | 23 | 2 | 3 |
| 1231 | 9312234 | 254 | 1048 | 23 | 0 | 5 |
| 1232 | 9312235 | 244 | 1202 | 22 | 6 | 1 |
| 1233 | 9312236 | 249 | 1096 | 19 | 1 | 2 |
| 1234 | 9312237 | 254 | 1047 | 15 | 7 | 3 |
| 1235 | 9312238 | 206 | 631 | 15 | 1 | 2 |
| 1236 | 9312239 | 261 | 973 | 13 | 7 | 2 |
| 1237 | 9312240 | 266 | 1160 | 24 | 0 | 3 |
| 1238 | 9312241 | 230 | 792 | 15 | 2 | 4 |
| 1239 | 9312242 | 290 | 1434 | 35 | 1 | 5 |
| 1240 | 9312243 | 246 | 1196 | 26 | 3 | 4 |
| 1241 | 9312244 | 175 | 614 | 15 | 1 | 3 |
| 1242 | 9312245 | 299 | 1155 | 26 | 4 | 3 |
| 1243 | 9312246 | 174 | 598 | 16 | 3 | 2 |
| 1244 | 9312247 | 276 | 1337 | 29 | 0 | 4 |
| 1245 | 9312248 | 288 | 1291 | 26 | 1 | 2 |
| 1246 | 9312249 | 226 | 964 | 22 | 5 | 2 |
| 1247 | 9312250 | 401 | 1586 | 53 | 1 | 5 |
| 1248 | 9312251 | 241 | 985 | 30 | 2 | 2 |
| 1249 | 9312252 | 222 | 1026 | 11 | 4 | 2 |
| 1250 | 9312253 | 278 | 1206 | 41 | 4 | 6 |
| 1251 | 9312254 | 274 | 1173 | 25 | 3 | 3 |
| 1252 | 9312255 | 226 | 1056 | 16 | 8 | 3 |
| 1253 | 9312256 | 261 | 1189 | 19 | 6 | 3 |
| 1254 | 9312257 | 381 | 1979 | 37 | 9 | 3 |
| 1255 | 9312258 | 196 | 897 | 18 | 3 | 1 |
| 1256 | 9312259 | 259 | 1070 | 27 | 2 | 5 |
| 1257 | 9312260 | 217 | 725 | 21 | 5 | 4 |
| 1258 | 9312261 | 264 | 922 | 38 | 2 | 5 |
| 1259 | 9312262 | 251 | 846 | 29 | 0 | 5 |
| 1260 | 9312263 | 250 | 1114 | 34 | 6 | 4 |
| 1261 | 9312264 | 314 | 1504 | 35 | 0 | 5 |
| 1262 | 9312265 | 265 | 1083 | 29 | 1 | 3 |
| 1263 | 9312266 | 276 | 1032 | 26 | 0 | 6 |
| 1264 | 9312267 | 196 | 876 | 18 | 3 | 1 |
| 1265 | 9312268 | 316 | 1595 | 33 | 0 | 3 |
| 1266 | 9312269 | 236 | 803 | 25 | 1 | 4 |
| 1267 | 9312270 | 213 | 859 | 20 | 6 | 2 |
| 1268 | 9312271 | 328 | 1407 | 32 | 0 | 3 |
| 1269 | 9312272 | 241 | 1123 | 21 | 2 | 3 |
| 1270 | 9312273 | 247 | 1036 | 26 | 1 | 3 |
| 1271 | 9312274 | 360 | 1449 | 35 | 2 | 3 |
| 1272 | 9312275 | 241 | 1138 | 37 | 2 | 2 |
| 1273 | 9312276 | 257 | 800 | 26 | 5 | 4 |
| 1274 | 9312277 | 257 | 979 | 29 | 0 | 6 |
| 1275 | 9312278 | 192 | 1038 | 22 | 5 | 2 |
| 1276 | 9312279 | 188 | 667 | 16 | 1 | 1 |
| 1277 | 9312280 | 227 | 1149 | 21 | 3 | 3 |
| 1278 | 9312281 | 372 | 1363 | 40 | 4 | 4 |
| 1279 | 9312282 | 257 | 1216 | 18 | 1 | 2 |
| 1280 | 9312283 | 226 | 936 | 21 | 0 | 3 |
| 1281 | 9312284 | 258 | 1008 | 26 | 2 | 2 |
| 1282 | 9312285 | 302 | 1295 | 33 | 2 | 4 |
| 1283 | 9312286 | 222 | 1005 | 32 | 5 | 3 |
| 1284 | 9312287 | 310 | 1327 | 24 | 0 | 3 |
| 1285 | 9312288 | 267 | 1257 | 21 | 1 | 2 |
| 1286 | 9312289 | 284 | 1080 | 31 | 1 | 4 |
| 1287 | 9312290 | 238 | 995 | 30 | 1 | 3 |
| 1288 | 9312291 | 242 | 884 | 26 | 5 | 2 |
| 1289 | 9312292 | 230 | 1072 | 28 | 6 | 3 |
| 1290 | 9312293 | 211 | 664 | 14 | 5 | 3 |
| 1291 | 9312294 | 199 | 979 | 13 | 5 | 2 |
| 1292 | 9312295 | 195 | 663 | 31 | 3 | 3 |
| 1293 | 9312296 | 185 | 743 | 13 | 3 | 1 |
| 1294 | 9312297 | 257 | 1334 | 23 | 6 | 3 |
| 1295 | 9312298 | 170 | 879 | 15 | 3 | 1 |
| 1296 | 9312299 | 205 | 822 | 24 | 1 | 2 |
| 1297 | 9312300 | 238 | 1037 | 35 | 1 | 3 |
| 1298 | 9312301 | 373 | 1413 | 46 | 6 | 2 |
| 1299 | 9312302 | 281 | 1381 | 26 | 0 | 2 |
| 1300 | 9312303 | 253 | 1233 | 41 | 12 | 3 |
| 1301 | 9312304 | 248 | 1033 | 31 | 8 | 5 |
| 1302 | 9312305 | 209 | 891 | 27 | 2 | 0 |
| 1303 | 9312306 | 235 | 899 | 13 | 3 | 5 |
| 1304 | 9312307 | 313 | 1473 | 39 | 2 | 5 |
| 1305 | 9312308 | 296 | 1340 | 35 | 5 | 4 |
| 1306 | 9312309 | 220 | 835 | 20 | 1 | 4 |
| 1307 | 9312310 | 227 | 1051 | 23 | 2 | 2 |
| 1308 | 9312311 | 238 | 1033 | 17 | 1 | 7 |
| 1309 | 9312312 | 261 | 816 | 28 | 2 | 4 |
| 1310 | 9312313 | 215 | 908 | 20 | 2 | 2 |
| 1311 | 9312314 | 347 | 1556 | 39 | 11 | 4 |
| 1312 | 9312315 | 325 | 1235 | 40 | 5 | 5 |
| 1313 | 9312316 | 309 | 1218 | 33 | 3 | 5 |
| 1314 | 9312317 | 234 | 976 | 33 | 1 | 3 |
| 1315 | 9312318 | 190 | 594 | 16 | 1 | 4 |
| 1316 | 9312319 | 243 | 856 | 22 | 0 | 3 |
| 1317 | 9312320 | 345 | 1662 | 31 | 6 | 4 |
| 1318 | 9312321 | 238 | 943 | 30 | 1 | 4 |
| 1319 | 9312322 | 256 | 1118 | 21 | 6 | 3 |
| 1320 | 9312323 | 230 | 1009 | 22 | 0 | 3 |
| 1321 | 9312324 | 258 | 1098 | 33 | 4 | 5 |
| 1322 | 9312325 | 231 | 1007 | 18 | 8 | 2 |
| 1323 | 9312326 | 196 | 760 | 19 | 3 | 1 |
| 1324 | 9312327 | 302 | 1297 | 25 | 1 | 3 |
| 1325 | 9312328 | 211 | 700 | 28 | 4 | 4 |
| 1326 | 9312329 | 308 | 1187 | 17 | 8 | 6 |
| 1327 | 9312330 | 253 | 1130 | 24 | 7 | 3 |
| 1328 | 9312331 | 279 | 1209 | 33 | 1 | 2 |
| 1329 | 9312332 | 231 | 959 | 16 | 4 | 5 |
| 1330 | 9312333 | 222 | 938 | 35 | 8 | 4 |
| 1331 | 9312334 | 225 | 982 | 20 | 1 | 2 |
| 1332 | 9312335 | 308 | 1375 | 31 | 3 | 2 |
| 1333 | 9312336 | 266 | 1264 | 32 | 1 | 3 |
| 1334 | 9312337 | 243 | 1033 | 22 | 1 | 3 |
| 1335 | 9312338 | 327 | 1614 | 49 | 5 | 3 |
| 1336 | 9312339 | 197 | 794 | 9 | 4 | 4 |
| 1337 | 9312340 | 204 | 1165 | 35 | 0 | 1 |
| 1338 | 9312341 | 197 | 1120 | 29 | 8 | 3 |
| 1339 | 9312342 | 256 | 1047 | 30 | 3 | 5 |
| 1340 | 9312343 | 235 | 761 | 18 | 3 | 5 |
| 1341 | 9312344 | 285 | 1145 | 37 | 5 | 6 |
| 1342 | 9312345 | 206 | 883 | 20 | 3 | 3 |
| 1343 | 9312346 | 247 | 1105 | 21 | 5 | 2 |
| 1344 | 9312347 | 207 | 712 | 9 | 2 | 5 |
| 1345 | 9312348 | 270 | 1215 | 22 | 0 | 3 |
| 1346 | 9312349 | 253 | 1253 | 36 | 2 | 4 |
| 1347 | 9312350 | 216 | 1039 | 27 | 2 | 4 |
| 1348 | 9312351 | 217 | 870 | 21 | 6 | 3 |
| 1349 | 9312352 | 226 | 1002 | 25 | 4 | 3 |
| 1350 | 9312353 | 277 | 944 | 22 | 1 | 4 |
| 1351 | 9312354 | 418 | 1945 | 44 | 6 | 6 |
| 1352 | 9312355 | 286 | 1359 | 40 | 0 | 5 |
| 1353 | 9312356 | 270 | 818 | 21 | 3 | 2 |
| 1354 | 9312357 | 186 | 758 | 15 | 1 | 3 |
| 1355 | 9312358 | 251 | 1318 | 33 | 0 | 4 |
| 1356 | 9312359 | 331 | 1379 | 37 | 7 | 4 |
| 1357 | 9312360 | 236 | 965 | 24 | 4 | 3 |
| 1358 | 9312361 | 181 | 628 | 16 | 0 | 3 |
| 1359 | 9312362 | 247 | 1023 | 21 | 3 | 4 |
| 1360 | 9312363 | 232 | 819 | 13 | 0 | 3 |
| 1361 | 9312364 | 200 | 985 | 20 | 6 | 3 |
| 1362 | 9312365 | 231 | 1048 | 22 | 3 | 5 |
| 1363 | 9312366 | 324 | 1713 | 40 | 5 | 3 |
| 1364 | 9312367 | 500 | 1849 | 53 | 4 | 5 |
| 1365 | 9312368 | 281 | 1338 | 35 | 2 | 4 |
| 1366 | 9312369 | 344 | 1468 | 42 | 1 | 3 |
| 1367 | 9312370 | 254 | 874 | 18 | 2 | 2 |
| 1368 | 9312371 | 259 | 1007 | 30 | 1 | 3 |
| 1369 | 9312372 | 175 | 690 | 12 | 1 | 1 |
| 1370 | 9312373 | 231 | 763 | 17 | 1 | 2 |
| 1371 | 9312374 | 394 | 1861 | 39 | 6 | 4 |
| 1372 | 9312375 | 254 | 781 | 25 | 1 | 3 |
| 1373 | 9312376 | 201 | 1049 | 21 | 1 | 1 |
| 1374 | 9312377 | 241 | 1030 | 34 | 2 | 2 |
| 1375 | 9312378 | 219 | 1037 | 29 | 3 | 2 |
| 1376 | 9312379 | 256 | 1106 | 26 | 3 | 6 |
| 1377 | 9312380 | 208 | 1097 | 26 | 3 | 2 |
| 1378 | 9312381 | 216 | 1110 | 21 | 1 | 3 |
| 1379 | 9312382 | 245 | 972 | 18 | 1 | 4 |
| 1380 | 9312383 | 251 | 1301 | 39 | 1 | 3 |
| 1381 | 9312384 | 391 | 1371 | 39 | 2 | 5 |
| 1382 | 9312385 | 253 | 1150 | 40 | 3 | 4 |
| 1383 | 9312386 | 257 | 1128 | 28 | 3 | 4 |
| 1384 | 9312387 | 185 | 752 | 7 | 3 | 1 |
| 1385 | 9312388 | 366 | 1780 | 43 | 3 | 6 |
| 1386 | 9312389 | 208 | 843 | 19 | 2 | 2 |
| 1387 | 9312390 | 231 | 1222 | 25 | 2 | 3 |
| 1388 | 9312391 | 241 | 1258 | 28 | 4 | 3 |
| 1389 | 9312392 | 155 | 692 | 12 | 4 | 1 |
| 1390 | 9312393 | 273 | 1192 | 24 | 3 | 3 |
| 1391 | 9312394 | 304 | 1514 | 25 | 0 | 2 |
| 1392 | 9312395 | 238 | 1192 | 26 | 3 | 3 |
| 1393 | 9312396 | 400 | 1873 | 37 | 2 | 3 |
| 1394 | 9312397 | 351 | 1697 | 47 | 1 | 4 |
| 1395 | 9312398 | 416 | 1774 | 50 | 6 | 6 |
| 1396 | 9312399 | 216 | 921 | 22 | 10 | 4 |
| 1397 | 9312400 | 267 | 1036 | 29 | 5 | 3 |
| 1398 | 9312401 | 197 | 692 | 19 | 2 | 2 |
| 1399 | 9312402 | 278 | 1240 | 33 | 10 | 2 |
| 1400 | 9312403 | 200 | 691 | 15 | 2 | 4 |
| 1401 | 9312404 | 293 | 915 | 24 | 3 | 3 |
| 1402 | 9312405 | 206 | 720 | 22 | 1 | 4 |
| 1403 | 9312406 | 205 | 828 | 17 | 5 | 4 |
| 1404 | 9312407 | 199 | 788 | 15 | 2 | 4 |
| 1405 | 9312408 | 257 | 1011 | 21 | 3 | 3 |
| 1406 | 9312409 | 257 | 1037 | 26 | 3 | 2 |
| 1407 | 9312410 | 277 | 1205 | 32 | 5 | 4 |
| 1408 | 9312411 | 276 | 978 | 27 | 4 | 4 |
| 1409 | 9312412 | 267 | 1042 | 31 | 1 | 3 |
| 1410 | 9312413 | 247 | 873 | 15 | 6 | 2 |
| 1411 | 9312414 | 229 | 940 | 20 | 4 | 3 |
| 1412 | 9312415 | 272 | 1170 | 34 | 2 | 6 |
| 1413 | 9312416 | 225 | 1049 | 29 | 4 | 3 |
| 1414 | 9312417 | 216 | 706 | 17 | 2 | 2 |
| 1415 | 9312418 | 316 | 1252 | 29 | 1 | 3 |
| 1416 | 9312419 | 231 | 937 | 22 | 6 | 5 |
| 1417 | 9312420 | 278 | 1063 | 26 | 3 | 3 |
| 1418 | 9312421 | 292 | 1507 | 28 | 7 | 1 |
| 1419 | 9312422 | 329 | 1342 | 35 | 4 | 4 |
| 1420 | 9312423 | 275 | 1352 | 35 | 4 | 2 |
| 1421 | 9312424 | 192 | 733 | 16 | 0 | 2 |
| 1422 | 9312425 | 186 | 840 | 26 | 2 | 4 |
| 1423 | 9312426 | 217 | 1033 | 32 | 2 | 2 |
| 1424 | 9312427 | 200 | 795 | 21 | 3 | 4 |
| 1425 | 9312428 | 264 | 1274 | 33 | 6 | 1 |
| 1426 | 9312429 | 255 | 906 | 20 | 4 | 2 |
| 1427 | 9312430 | 301 | 1255 | 32 | 3 | 4 |
| 1428 | 9312431 | 235 | 1063 | 18 | 3 | 3 |
| 1429 | 9312432 | 276 | 695 | 19 | 5 | 2 |
| 1430 | 9312433 | 211 | 804 | 21 | 5 | 5 |
| 1431 | 9312434 | 274 | 941 | 13 | 8 | 3 |
| 1432 | 9312435 | 206 | 792 | 23 | 4 | 4 |
| 1433 | 9312436 | 286 | 964 | 28 | 8 | 4 |
| 1434 | 9312437 | 185 | 848 | 19 | 2 | 3 |
| 1435 | 9312438 | 293 | 1323 | 19 | 2 | 3 |
| 1436 | 9312439 | 221 | 798 | 27 | 0 | 4 |
| 1437 | 9312440 | 185 | 1098 | 19 | 1 | 2 |
| 1438 | 9312441 | 228 | 1230 | 21 | 4 | 1 |
| 1439 | 9312442 | 258 | 1018 | 31 | 3 | 3 |
| 1440 | 9312443 | 232 | 1103 | 19 | 3 | 4 |
| 1441 | 9312444 | 325 | 1145 | 34 | 1 | 5 |
| 1442 | 9312445 | 320 | 1562 | 32 | 3 | 3 |
| 1443 | 9312446 | 228 | 1072 | 25 | 2 | 5 |
| 1444 | 9312447 | 227 | 895 | 32 | 1 | 6 |
| 1445 | 9312448 | 205 | 889 | 21 | 1 | 5 |
| 1446 | 9312449 | 261 | 1244 | 25 | 2 | 1 |
| 1447 | 9312450 | 215 | 980 | 15 | 4 | 3 |
| 1448 | 9312451 | 290 | 1174 | 41 | 2 | 4 |
| 1449 | 9312452 | 255 | 1103 | 29 | 4 | 4 |
| 1450 | 9312453 | 312 | 1563 | 37 | 4 | 3 |
| 1451 | 9312454 | 255 | 1430 | 25 | 2 | 4 |
| 1452 | 9312455 | 277 | 1238 | 32 | 3 | 4 |
| 1453 | 9312456 | 231 | 1047 | 26 | 3 | 4 |
| 1454 | 9312457 | 251 | 1117 | 17 | 2 | 3 |
| 1455 | 9312458 | 246 | 965 | 28 | 3 | 4 |
| 1456 | 9312459 | 258 | 1286 | 34 | 1 | 4 |
| 1457 | 9312460 | 297 | 1179 | 28 | 1 | 5 |
| 1458 | 9312461 | 186 | 804 | 15 | 3 | 2 |
| 1459 | 9312462 | 207 | 864 | 23 | 4 | 3 |
| 1460 | 9312463 | 273 | 1317 | 31 | 3 | 5 |
| 1461 | 9312464 | 200 | 891 | 20 | 3 | 3 |
| 1462 | 9312465 | 237 | 989 | 20 | 6 | 4 |
| 1463 | 9312466 | 316 | 1344 | 38 | 2 | 5 |
| 1464 | 9312467 | 423 | 2043 | 57 | 5 | 5 |
| 1465 | 9312468 | 277 | 1186 | 20 | 9 | 3 |
| 1466 | 9312469 | 271 | 1530 | 47 | 6 | 2 |
| 1467 | 9312470 | 181 | 660 | 19 | 4 | 3 |
| 1468 | 9312471 | 349 | 1539 | 39 | 7 | 2 |
| 1469 | 9312472 | 164 | 831 | 13 | 6 | 4 |
| 1470 | 9312473 | 237 | 1456 | 19 | 3 | 3 |
| 1471 | 9312474 | 210 | 820 | 24 | 2 | 2 |
| 1472 | 9312475 | 358 | 1802 | 26 | 10 | 6 |
| 1473 | 9312476 | 284 | 1413 | 28 | 9 | 3 |
| 1474 | 9312477 | 213 | 715 | 29 | 4 | 3 |
| 1475 | 9312478 | 164 | 522 | 16 | 7 | 1 |
| 1476 | 9312479 | 192 | 955 | 12 | 4 | 3 |
| 1477 | 9312480 | 285 | 1358 | 26 | 3 | 2 |
| 1478 | 9312481 | 208 | 1062 | 11 | 3 | 3 |
| 1479 | 9312482 | 239 | 1007 | 21 | 1 | 3 |
| 1480 | 9312483 | 243 | 1010 | 35 | 1 | 4 |
| 1481 | 9312484 | 166 | 751 | 12 | 2 | 1 |
| 1482 | 9312485 | 216 | 1018 | 11 | 3 | 3 |
| 1483 | 9312486 | 290 | 1461 | 18 | 8 | 1 |
| 1484 | 9312487 | 265 | 1263 | 19 | 3 | 3 |
| 1485 | 9312488 | 247 | 1245 | 42 | 4 | 3 |
| 1486 | 9312489 | 204 | 814 | 21 | 3 | 4 |
| 1487 | 9312490 | 284 | 1541 | 28 | 1 | 4 |
| 1488 | 9312491 | 196 | 672 | 12 | 2 | 4 |
| 1489 | 9312492 | 217 | 885 | 18 | 8 | 1 |
| 1490 | 9312493 | 233 | 832 | 11 | 1 | 4 |
| 1491 | 9312494 | 255 | 1019 | 27 | 2 | 4 |
| 1492 | 9312495 | 200 | 837 | 9 | 1 | 3 |
| 1493 | 9312496 | 243 | 1266 | 14 | 9 | 3 |
| 1494 | 9312497 | 275 | 1060 | 31 | 2 | 5 |
| 1495 | 9312498 | 233 | 862 | 23 | 2 | 3 |
| 1496 | 9312499 | 387 | 1452 | 31 | 2 | 3 |
| 1497 | 9312500 | 219 | 694 | 22 | 5 | 3 |
| 1498 | 9312501 | 288 | 1221 | 26 | 2 | 4 |
| 1499 | 9312502 | 246 | 890 | 23 | 2 | 3 |
| 1500 | 9312503 | 214 | 1086 | 25 | 4 | 3 |
| 1501 | 9312504 | 196 | 634 | 15 | 3 | 3 |
| 1502 | 9312505 | 277 | 1261 | 40 | 2 | 5 |
| 1503 | 9312506 | 243 | 1097 | 28 | 5 | 2 |
| 1504 | 9312507 | 290 | 1233 | 14 | 4 | 5 |
| 1505 | 9312508 | 282 | 1275 | 23 | 2 | 4 |
| 1506 | 9312509 | 275 | 944 | 26 | 3 | 4 |
| 1507 | 9312510 | 253 | 1199 | 24 | 3 | 3 |
| 1508 | 9312511 | 299 | 1482 | 28 | 9 | 3 |
| 1509 | 9312512 | 243 | 1018 | 13 | 1 | 2 |
| 1510 | 9312513 | 258 | 1102 | 38 | 4 | 2 |
| 1511 | 9312514 | 433 | 1969 | 48 | 3 | 5 |
| 1512 | 9312515 | 193 | 918 | 25 | 5 | 1 |
| 1513 | 9312516 | 289 | 1182 | 43 | 1 | 3 |
| 1514 | 9312517 | 250 | 1139 | 26 | 0 | 2 |
| 1515 | 9312518 | 230 | 799 | 31 | 2 | 4 |
| 1516 | 9312519 | 214 | 1122 | 31 | 2 | 4 |
| 1517 | 9312520 | 246 | 918 | 30 | 8 | 4 |
| 1518 | 9312521 | 236 | 858 | 34 | 5 | 4 |
| 1519 | 9312522 | 252 | 987 | 25 | 2 | 4 |
| 1520 | 9312523 | 236 | 1006 | 23 | 1 | 4 |
| 1521 | 9312524 | 202 | 750 | 17 | 1 | 3 |
| 1522 | 9312525 | 283 | 1055 | 20 | 8 | 3 |
| 1523 | 9312526 | 293 | 1358 | 23 | 4 | 4 |
| 1524 | 9312527 | 306 | 1193 | 36 | 4 | 4 |
| 1525 | 9312528 | 211 | 1000 | 20 | 3 | 5 |
| 1526 | 9312529 | 270 | 1224 | 15 | 2 | 5 |
| 1527 | 9312530 | 238 | 999 | 23 | 4 | 3 |
| 1528 | 9312531 | 153 | 449 | 15 | 3 | 3 |
| 1529 | 9312532 | 296 | 1309 | 32 | 3 | 5 |
| 1530 | 9312533 | 162 | 508 | 11 | 3 | 0 |
| 1531 | 9312534 | 208 | 753 | 18 | 1 | 4 |
| 1532 | 9312535 | 159 | 637 | 24 | 2 | 5 |
| 1533 | 9312536 | 286 | 1065 | 42 | 3 | 4 |
| 1534 | 9312537 | 172 | 782 | 6 | 2 | 3 |
| 1535 | 9312538 | 317 | 1311 | 39 | 5 | 5 |
| 1536 | 9312539 | 268 | 1056 | 33 | 3 | 3 |
| 1537 | 9312540 | 197 | 951 | 29 | 1 | 4 |
| 1538 | 9312541 | 257 | 995 | 20 | 5 | 3 |
| 1539 | 9312542 | 239 | 810 | 28 | 4 | 5 |
| 1540 | 9312543 | 300 | 1381 | 36 | 0 | 4 |
| 1541 | 9312544 | 390 | 1490 | 51 | 1 | 5 |
| 1542 | 9312545 | 209 | 686 | 12 | 1 | 2 |
| 1543 | 9312546 | 500 | 1797 | 59 | 1 | 4 |
| 1544 | 9312547 | 472 | 1743 | 39 | 4 | 4 |
| 1545 | 9312548 | 296 | 1547 | 36 | 3 | 3 |
| 1546 | 9312549 | 249 | 1155 | 27 | 1 | 4 |
| 1547 | 9312550 | 192 | 635 | 20 | 1 | 4 |
| 1548 | 9312551 | 250 | 1033 | 29 | 5 | 4 |
| 1549 | 9312552 | 191 | 802 | 14 | 4 | 3 |
| 1550 | 9312553 | 206 | 802 | 20 | 2 | 3 |
| 1551 | 9312554 | 215 | 891 | 28 | 2 | 2 |
| 1552 | 9312555 | 227 | 1020 | 29 | 4 | 1 |
| 1553 | 9312556 | 183 | 690 | 11 | 4 | 3 |
| 1554 | 9312557 | 247 | 1311 | 28 | 4 | 0 |
| 1555 | 9312558 | 426 | 1944 | 56 | 2 | 5 |
| 1556 | 9312559 | 278 | 1140 | 39 | 1 | 5 |
| 1557 | 9312560 | 211 | 882 | 23 | 5 | 3 |
| 1558 | 9312561 | 194 | 710 | 27 | 8 | 3 |
| 1559 | 9312562 | 216 | 780 | 26 | 3 | 3 |
| 1560 | 9312563 | 261 | 1396 | 26 | 7 | 2 |
| 1561 | 9312564 | 225 | 927 | 30 | 8 | 4 |
| 1562 | 9312565 | 252 | 1412 | 25 | 3 | 2 |
| 1563 | 9312566 | 279 | 1477 | 27 | 10 | 2 |
| 1564 | 9312567 | 281 | 1153 | 41 | 1 | 4 |
| 1565 | 9312568 | 263 | 1455 | 42 | 3 | 4 |
| 1566 | 9312569 | 224 | 795 | 12 | 4 | 2 |
| 1567 | 9312570 | 213 | 902 | 28 | 0 | 4 |
| 1568 | 9312571 | 217 | 1019 | 9 | 2 | 2 |
| 1569 | 9312572 | 215 | 990 | 22 | 2 | 2 |
| 1570 | 9312573 | 325 | 1786 | 32 | 5 | 3 |
| 1571 | 9312574 | 278 | 1715 | 27 | 6 | 2 |
| 1572 | 9312575 | 232 | 1095 | 24 | 8 | 4 |
| 1573 | 9312576 | 229 | 864 | 16 | 5 | 3 |
| 1574 | 9312577 | 232 | 1075 | 29 | 7 | 3 |
| 1575 | 9312578 | 198 | 733 | 15 | 0 | 2 |
| 1576 | 9312579 | 480 | 1697 | 42 | 3 | 2 |
| 1577 | 9312580 | 306 | 1370 | 28 | 9 | 6 |
| 1578 | 9312581 | 193 | 798 | 24 | 3 | 4 |
| 1579 | 9312582 | 250 | 796 | 26 | 7 | 6 |
| 1580 | 9312583 | 263 | 1271 | 28 | 2 | 5 |
| 1581 | 9312584 | 254 | 1144 | 27 | 1 | 6 |
| 1582 | 9312585 | 205 | 830 | 21 | 2 | 3 |
| 1583 | 9312586 | 287 | 1281 | 22 | 3 | 3 |
| 1584 | 9312587 | 188 | 644 | 9 | 2 | 3 |
| 1585 | 9312588 | 230 | 781 | 27 | 4 | 4 |
| 1586 | 9312589 | 310 | 1324 | 31 | 7 | 3 |
| 1587 | 9312590 | 324 | 1131 | 39 | 4 | 4 |
| 1588 | 9312591 | 261 | 1288 | 28 | 3 | 2 |
| 1589 | 9312592 | 232 | 1007 | 23 | 1 | 4 |
| 1590 | 9312593 | 196 | 714 | 17 | 1 | 5 |
| 1591 | 9312594 | 273 | 1122 | 34 | 3 | 4 |
| 1592 | 9312595 | 244 | 999 | 24 | 3 | 2 |
| 1593 | 9312596 | 201 | 1023 | 11 | 3 | 3 |
| 1594 | 9312597 | 179 | 804 | 14 | 2 | 3 |
| 1595 | 9312598 | 359 | 1513 | 52 | 3 | 6 |
| 1596 | 9312599 | 318 | 1209 | 31 | 5 | 4 |
| 1597 | 9312600 | 204 | 966 | 24 | 10 | 2 |
| 1598 | 9312601 | 202 | 816 | 26 | 6 | 1 |
| 1599 | 9312602 | 174 | 565 | 15 | 4 | 2 |
| 1600 | 9312603 | 249 | 1109 | 22 | 5 | 5 |
| 1601 | 9312604 | 268 | 1163 | 31 | 3 | 3 |
| 1602 | 9312605 | 323 | 1485 | 33 | 3 | 4 |
| 1603 | 9312606 | 260 | 1248 | 26 | 8 | 4 |
| 1604 | 9312607 | 281 | 689 | 19 | 3 | 3 |
| 1605 | 9312608 | 298 | 1519 | 21 | 4 | 5 |
| 1606 | 9312609 | 271 | 1020 | 35 | 2 | 4 |
| 1607 | 9312610 | 169 | 663 | 12 | 5 | 1 |
| 1608 | 9312611 | 213 | 866 | 27 | 1 | 4 |
| 1609 | 9312612 | 223 | 952 | 18 | 0 | 1 |
| 1610 | 9312613 | 270 | 851 | 37 | 4 | 3 |
| 1611 | 9312614 | 293 | 1197 | 30 | 4 | 5 |
| 1612 | 9312615 | 261 | 1013 | 27 | 1 | 3 |
| 1613 | 9312616 | 222 | 820 | 32 | 7 | 6 |
| 1614 | 9312617 | 267 | 1127 | 23 | 5 | 3 |
| 1615 | 9312618 | 335 | 1334 | 34 | 3 | 2 |
| 1616 | 9312619 | 181 | 765 | 15 | 3 | 3 |
| 1617 | 9312620 | 206 | 888 | 22 | 1 | 2 |
| 1618 | 9312621 | 204 | 846 | 11 | 0 | 1 |
| 1619 | 9312622 | 341 | 1261 | 34 | 4 | 3 |
| 1620 | 9312623 | 220 | 1000 | 21 | 3 | 3 |
| 1621 | 9312624 | 313 | 1536 | 30 | 4 | 3 |
| 1622 | 9312625 | 215 | 854 | 12 | 3 | 5 |
| 1623 | 9312626 | 247 | 1207 | 24 | 0 | 4 |
| 1624 | 9312627 | 231 | 973 | 16 | 1 | 2 |
| 1625 | 9312628 | 229 | 657 | 25 | 4 | 4 |
| 1626 | 9312629 | 280 | 1701 | 32 | 1 | 2 |
| 1627 | 9312630 | 320 | 1227 | 19 | 1 | 2 |
| 1628 | 9312631 | 214 | 984 | 19 | 5 | 3 |
| 1629 | 9312632 | 289 | 1082 | 35 | 4 | 6 |
| 1630 | 9312633 | 275 | 1148 | 26 | 3 | 4 |
| 1631 | 9312634 | 260 | 1077 | 32 | 2 | 5 |
| 1632 | 9312635 | 280 | 1375 | 45 | 7 | 5 |
| 1633 | 9312636 | 170 | 616 | 10 | 1 | 2 |
| 1634 | 9312637 | 207 | 763 | 18 | 2 | 4 |
| 1635 | 9312638 | 207 | 1005 | 24 | 4 | 2 |
| 1636 | 9312639 | 227 | 1242 | 29 | 5 | 4 |
| 1637 | 9312640 | 207 | 683 | 22 | 1 | 5 |
| 1638 | 9312641 | 259 | 885 | 23 | 3 | 5 |
| 1639 | 9312642 | 205 | 780 | 19 | 2 | 3 |
| 1640 | 9312643 | 243 | 944 | 22 | 6 | 3 |
| 1641 | 9312644 | 265 | 1028 | 29 | 5 | 2 |
| 1642 | 9312645 | 148 | 615 | 13 | 3 | 2 |
| 1643 | 9312646 | 442 | 1778 | 50 | 0 | 4 |
| 1644 | 9312647 | 254 | 1202 | 31 | 2 | 4 |
| 1645 | 9312648 | 216 | 975 | 31 | 4 | 2 |
| 1646 | 9312649 | 267 | 1219 | 36 | 2 | 1 |
| 1647 | 9312650 | 210 | 1014 | 18 | 5 | 1 |
| 1648 | 9312651 | 500 | 2238 | 60 | 6 | 4 |
| 1649 | 9312652 | 444 | 1824 | 64 | 6 | 3 |
| 1650 | 9312653 | 232 | 1413 | 25 | 3 | 2 |
| 1651 | 9312654 | 258 | 1142 | 31 | 7 | 5 |
| 1652 | 9312655 | 201 | 897 | 23 | 1 | 0 |
| 1653 | 9312656 | 263 | 1345 | 28 | 1 | 3 |
| 1654 | 9312657 | 291 | 1445 | 35 | 4 | 3 |
| 1655 | 9312658 | 220 | 1112 | 23 | 6 | 2 |
| 1656 | 9312659 | 326 | 1592 | 45 | 1 | 6 |
| 1657 | 9312660 | 203 | 1011 | 10 | 4 | 3 |
| 1658 | 9312661 | 310 | 1609 | 34 | 8 | 5 |
| 1659 | 9312662 | 305 | 1038 | 34 | 4 | 3 |
| 1660 | 9312663 | 250 | 771 | 19 | 4 | 5 |
| 1661 | 9312664 | 211 | 1181 | 22 | 2 | 3 |
| 1662 | 9312665 | 429 | 2069 | 61 | 4 | 3 |
| 1663 | 9312666 | 230 | 1125 | 27 | 9 | 3 |
| 1664 | 9312667 | 193 | 720 | 10 | 1 | 4 |
| 1665 | 9312668 | 243 | 1043 | 22 | 2 | 2 |
| 1666 | 9312669 | 269 | 817 | 16 | 3 | 6 |
| 1667 | 9312670 | 206 | 976 | 20 | 3 | 4 |
| 1668 | 9312671 | 331 | 1237 | 24 | 8 | 5 |
| 1669 | 9312672 | 238 | 1237 | 23 | 4 | 3 |
| 1670 | 9312673 | 232 | 1014 | 25 | 2 | 5 |
| 1671 | 9312674 | 285 | 1306 | 17 | 5 | 4 |
| 1672 | 9312675 | 270 | 1093 | 28 | 7 | 5 |
| 1673 | 9312676 | 228 | 954 | 23 | 2 | 4 |
| 1674 | 9312677 | 226 | 691 | 23 | 1 | 6 |
| 1675 | 9312678 | 264 | 1324 | 25 | 4 | 3 |
| 1676 | 9312679 | 239 | 876 | 18 | 2 | 3 |
| 1677 | 9312680 | 174 | 674 | 14 | 4 | 2 |
| 1678 | 9312681 | 260 | 1146 | 32 | 5 | 4 |
| 1679 | 9312682 | 185 | 844 | 20 | 4 | 2 |
| 1680 | 9312683 | 226 | 1051 | 24 | 5 | 2 |
| 1681 | 9312684 | 241 | 787 | 21 | 1 | 3 |
| 1682 | 9312685 | 246 | 1199 | 17 | 8 | 4 |
| 1683 | 9312686 | 388 | 1876 | 46 | 9 | 4 |
| 1684 | 9312687 | 280 | 1077 | 25 | 3 | 6 |
| 1685 | 9312688 | 267 | 1052 | 35 | 3 | 4 |
| 1686 | 9312689 | 230 | 983 | 29 | 2 | 4 |
| 1687 | 9312690 | 339 | 1225 | 27 | 4 | 4 |
| 1688 | 9312691 | 313 | 1320 | 25 | 4 | 5 |
| 1689 | 9312692 | 241 | 1207 | 23 | 4 | 3 |
| 1690 | 9312693 | 235 | 1124 | 16 | 9 | 4 |
| 1691 | 9312694 | 244 | 1188 | 21 | 3 | 2 |
| 1692 | 9312695 | 243 | 1093 | 15 | 4 | 2 |
| 1693 | 9312696 | 323 | 1389 | 35 | 5 | 3 |
| 1694 | 9312697 | 249 | 847 | 23 | 11 | 4 |
| 1695 | 9312698 | 214 | 828 | 34 | 4 | 3 |
| 1696 | 9312699 | 243 | 982 | 31 | 0 | 3 |
| 1697 | 9312700 | 204 | 673 | 16 | 0 | 3 |
| 1698 | 9312701 | 369 | 1789 | 32 | 4 | 5 |
| 1699 | 9312702 | 221 | 896 | 27 | 2 | 3 |
| 1700 | 9312703 | 226 | 1041 | 24 | 3 | 3 |
| 1701 | 9312704 | 264 | 1307 | 21 | 10 | 3 |
| 1702 | 9312705 | 218 | 1037 | 18 | 0 | 3 |
| 1703 | 9312706 | 203 | 942 | 29 | 2 | 1 |
| 1704 | 9312707 | 263 | 1188 | 29 | 1 | 3 |
| 1705 | 9312708 | 360 | 1754 | 43 | 2 | 3 |
| 1706 | 9312709 | 172 | 601 | 17 | 1 | 3 |
| 1707 | 9312710 | 343 | 1738 | 48 | 4 | 6 |
| 1708 | 9312711 | 229 | 773 | 25 | 3 | 5 |
| 1709 | 9312712 | 462 | 2648 | 40 | 2 | 5 |
| 1710 | 9312713 | 232 | 836 | 27 | 1 | 3 |
| 1711 | 9312714 | 290 | 1116 | 25 | 6 | 5 |
| 1712 | 9312715 | 203 | 886 | 23 | 1 | 3 |
| 1713 | 9312716 | 299 | 1500 | 41 | 4 | 2 |
| 1714 | 9312717 | 261 | 1173 | 36 | 2 | 6 |
| 1715 | 9312718 | 189 | 695 | 15 | 1 | 3 |
| 1716 | 9312719 | 304 | 1239 | 40 | 3 | 4 |
| 1717 | 9312720 | 175 | 710 | 13 | 3 | 3 |
| 1718 | 9312721 | 264 | 999 | 28 | 2 | 4 |
| 1719 | 9312722 | 233 | 1078 | 30 | 4 | 3 |
| 1720 | 9312723 | 500 | 1800 | 41 | 9 | 5 |
| 1721 | 9312724 | 240 | 1082 | 25 | 2 | 5 |
| 1722 | 9312725 | 160 | 436 | 13 | 1 | 4 |
| 1723 | 9312726 | 270 | 1237 | 38 | 0 | 5 |
| 1724 | 9312727 | 328 | 1460 | 30 | 3 | 3 |
| 1725 | 9312728 | 404 | 2173 | 47 | 3 | 5 |
| 1726 | 9312729 | 256 | 1161 | 32 | 0 | 3 |
| 1727 | 9312730 | 263 | 1267 | 29 | 7 | 4 |
| 1728 | 9312731 | 235 | 914 | 33 | 4 | 3 |
| 1729 | 9312732 | 220 | 1154 | 29 | 1 | 2 |
| 1730 | 9312733 | 201 | 895 | 20 | 3 | 2 |
| 1731 | 9312734 | 201 | 999 | 25 | 3 | 2 |
| 1732 | 9312735 | 191 | 677 | 22 | 2 | 2 |
| 1733 | 9312736 | 247 | 1070 | 31 | 0 | 4 |
| 1734 | 9312737 | 242 | 1086 | 23 | 1 | 4 |
| 1735 | 9312738 | 338 | 1823 | 45 | 1 | 3 |
| 1736 | 9312739 | 262 | 1276 | 23 | 3 | 3 |
| 1737 | 9312740 | 246 | 913 | 11 | 2 | 5 |
| 1738 | 9312741 | 209 | 1093 | 23 | 3 | 2 |
| 1739 | 9312742 | 214 | 1043 | 24 | 2 | 2 |
| 1740 | 9312743 | 206 | 1087 | 12 | 4 | 1 |
| 1741 | 9312744 | 211 | 1069 | 21 | 1 | 1 |
| 1742 | 9312745 | 194 | 986 | 34 | 3 | 4 |
| 1743 | 9312746 | 219 | 951 | 19 | 6 | 2 |
| 1744 | 9312747 | 233 | 954 | 20 | 14 | 1 |
| 1745 | 9312748 | 286 | 1046 | 11 | 8 | 5 |
| 1746 | 9312749 | 255 | 1106 | 30 | 4 | 3 |
| 1747 | 9312750 | 211 | 979 | 17 | 4 | 3 |
| 1748 | 9312751 | 282 | 1542 | 19 | 4 | 3 |
| 1749 | 9312752 | 180 | 580 | 14 | 2 | 4 |
| 1750 | 9312753 | 200 | 713 | 28 | 4 | 2 |
| 1751 | 9312754 | 287 | 1287 | 31 | 14 | 1 |
| 1752 | 9312755 | 311 | 1196 | 31 | 2 | 5 |
| 1753 | 9312756 | 370 | 1486 | 47 | 1 | 5 |
| 1754 | 9312757 | 252 | 941 | 28 | 3 | 4 |
| 1755 | 9312758 | 257 | 819 | 34 | 2 | 5 |
| 1756 | 9312759 | 333 | 1131 | 23 | 3 | 3 |
| 1757 | 9312760 | 270 | 1067 | 23 | 6 | 4 |
| 1758 | 9312761 | 247 | 767 | 27 | 2 | 4 |
| 1759 | 9312762 | 190 | 973 | 16 | 2 | 3 |
| 1760 | 9312763 | 246 | 817 | 20 | 3 | 2 |
| 1761 | 9312764 | 199 | 896 | 17 | 7 | 3 |
| 1762 | 9312765 | 233 | 797 | 16 | 4 | 4 |
| 1763 | 9312766 | 274 | 1158 | 25 | 3 | 0 |
| 1764 | 9312767 | 172 | 638 | 16 | 1 | 2 |
| 1765 | 9312768 | 198 | 742 | 17 | 3 | 2 |
| 1766 | 9312769 | 220 | 854 | 20 | 1 | 4 |
| 1767 | 9312770 | 218 | 989 | 22 | 4 | 2 |
| 1768 | 9312771 | 241 | 1138 | 28 | 6 | 1 |
| 1769 | 9312772 | 253 | 1287 | 38 | 3 | 2 |
| 1770 | 9312773 | 275 | 1087 | 35 | 0 | 4 |
| 1771 | 9312774 | 227 | 972 | 28 | 6 | 4 |
| 1772 | 9312775 | 227 | 1013 | 10 | 3 | 2 |
| 1773 | 9312776 | 246 | 1029 | 22 | 3 | 3 |
| 1774 | 9312777 | 193 | 660 | 10 | 1 | 2 |
| 1775 | 9312778 | 230 | 1016 | 25 | 6 | 1 |
| 1776 | 9312779 | 208 | 903 | 25 | 4 | 3 |
| 1777 | 9312780 | 294 | 1241 | 25 | 3 | 4 |
| 1778 | 9312781 | 205 | 943 | 25 | 5 | 1 |
| 1779 | 9312782 | 337 | 1585 | 30 | 10 | 3 |
| 1780 | 9312783 | 270 | 1320 | 32 | 5 | 4 |
| 1781 | 9312784 | 203 | 710 | 18 | 3 | 1 |
| 1782 | 9312785 | 227 | 1043 | 27 | 3 | 3 |
| 1783 | 9312786 | 304 | 1536 | 41 | 0 | 2 |
| 1784 | 9312787 | 230 | 1155 | 22 | 1 | 3 |
| 1785 | 9312788 | 201 | 659 | 22 | 2 | 4 |
| 1786 | 9312789 | 183 | 566 | 12 | 2 | 2 |
| 1787 | 9312790 | 213 | 835 | 22 | 3 | 3 |
| 1788 | 9312791 | 328 | 1347 | 37 | 5 | 5 |
| 1789 | 9312792 | 214 | 1066 | 29 | 2 | 3 |
| 1790 | 9312793 | 239 | 846 | 22 | 2 | 5 |
| 1791 | 9312794 | 223 | 950 | 13 | 0 | 4 |
| 1792 | 9312795 | 219 | 1070 | 26 | 0 | 4 |
| 1793 | 9312796 | 206 | 850 | 18 | 2 | 3 |
| 1794 | 9312797 | 279 | 1147 | 37 | 2 | 3 |
| 1795 | 9312798 | 199 | 771 | 17 | 1 | 4 |
| 1796 | 9312799 | 194 | 702 | 13 | 0 | 2 |
| 1797 | 9312800 | 311 | 1129 | 27 | 6 | 3 |
| 1798 | 9312801 | 255 | 1391 | 36 | 5 | 5 |
| 1799 | 9312802 | 347 | 1289 | 30 | 4 | 5 |
| 1800 | 9312803 | 206 | 619 | 23 | 3 | 3 |
| 1801 | 9312804 | 285 | 1155 | 22 | 3 | 1 |
| 1802 | 9312805 | 379 | 1699 | 42 | 1 | 3 |
| 1803 | 9312806 | 283 | 1053 | 26 | 2 | 4 |
| 1804 | 9312807 | 253 | 1311 | 25 | 4 | 3 |
| 1805 | 9312808 | 237 | 937 | 30 | 3 | 4 |
| 1806 | 9312809 | 264 | 1163 | 37 | 5 | 4 |
| 1807 | 9312810 | 290 | 936 | 27 | 6 | 4 |
| 1808 | 9312811 | 293 | 1028 | 39 | 1 | 6 |
| 1809 | 9312812 | 264 | 1035 | 26 | 7 | 5 |
| 1810 | 9312813 | 285 | 1257 | 29 | 3 | 3 |
| 1811 | 9312814 | 247 | 1106 | 33 | 2 | 5 |
| 1812 | 9312815 | 284 | 1011 | 29 | 4 | 3 |
| 1813 | 9312816 | 193 | 916 | 21 | 4 | 4 |
| 1814 | 9312817 | 171 | 780 | 27 | 3 | 3 |
| 1815 | 9312818 | 201 | 795 | 13 | 3 | 2 |
| 1816 | 9312819 | 256 | 1120 | 26 | 4 | 4 |
| 1817 | 9312820 | 251 | 1207 | 30 | 4 | 2 |
| 1818 | 9312821 | 222 | 1151 | 19 | 6 | 1 |
| 1819 | 9312822 | 186 | 750 | 21 | 5 | 5 |
| 1820 | 9312823 | 249 | 1019 | 33 | 0 | 2 |
| 1821 | 9312824 | 261 | 1428 | 37 | 6 | 4 |
| 1822 | 9312825 | 305 | 1273 | 44 | 6 | 3 |
| 1823 | 9312826 | 245 | 807 | 22 | 4 | 3 |
| 1824 | 9312827 | 219 | 1053 | 31 | 4 | 2 |
| 1825 | 9312828 | 174 | 862 | 12 | 1 | 2 |
| 1826 | 9312829 | 226 | 1032 | 19 | 2 | 2 |
| 1827 | 9312830 | 251 | 1137 | 25 | 7 | 3 |
| 1828 | 9312831 | 236 | 1163 | 20 | 1 | 3 |
| 1829 | 9312832 | 274 | 1125 | 19 | 14 | 5 |
| 1830 | 9312833 | 199 | 901 | 17 | 3 | 1 |
| 1831 | 9312834 | 243 | 1236 | 41 | 5 | 4 |
| 1832 | 9312835 | 389 | 1727 | 44 | 10 | 4 |
| 1833 | 9312836 | 218 | 921 | 14 | 2 | 3 |
| 1834 | 9312837 | 220 | 909 | 24 | 3 | 3 |
| 1835 | 9312838 | 237 | 882 | 25 | 3 | 4 |
| 1836 | 9312839 | 234 | 1036 | 27 | 5 | 2 |
| 1837 | 9312840 | 224 | 1004 | 19 | 3 | 3 |
| 1838 | 9312841 | 251 | 1173 | 18 | 5 | 5 |
| 1839 | 9312842 | 215 | 962 | 30 | 4 | 0 |
| 1840 | 9312843 | 331 | 1397 | 34 | 3 | 3 |
| 1841 | 9312844 | 242 | 1141 | 20 | 0 | 1 |
| 1842 | 9312845 | 421 | 1662 | 48 | 8 | 4 |
| 1843 | 9312846 | 225 | 835 | 19 | 1 | 5 |
| 1844 | 9312847 | 289 | 1130 | 30 | 2 | 5 |
| 1845 | 9312848 | 197 | 733 | 20 | 5 | 3 |
| 1846 | 9312849 | 282 | 1195 | 16 | 1 | 5 |
| 1847 | 9312850 | 213 | 620 | 13 | 1 | 1 |
| 1848 | 9312851 | 253 | 1267 | 25 | 3 | 3 |
| 1849 | 9312852 | 212 | 904 | 17 | 3 | 2 |
| 1850 | 9312853 | 253 | 873 | 18 | 7 | 3 |
| 1851 | 9312854 | 322 | 1227 | 36 | 6 | 4 |
| 1852 | 9312855 | 270 | 1233 | 33 | 3 | 3 |
| 1853 | 9312856 | 273 | 1199 | 14 | 5 | 4 |
| 1854 | 9312857 | 223 | 855 | 18 | 3 | 1 |
| 1855 | 9312858 | 199 | 699 | 13 | 5 | 3 |
| 1856 | 9312859 | 226 | 976 | 30 | 7 | 3 |
| 1857 | 9312860 | 223 | 893 | 18 | 7 | 4 |
| 1858 | 9312861 | 209 | 959 | 20 | 9 | 3 |
| 1859 | 9312862 | 250 | 1061 | 35 | 1 | 3 |
| 1860 | 9312863 | 247 | 840 | 32 | 2 | 4 |
| 1861 | 9312864 | 185 | 689 | 14 | 4 | 1 |
| 1862 | 9312865 | 238 | 967 | 13 | 2 | 1 |
| 1863 | 9312866 | 246 | 899 | 26 | 1 | 4 |
| 1864 | 9312867 | 273 | 1190 | 25 | 0 | 4 |
| 1865 | 9312868 | 249 | 1020 | 25 | 9 | 2 |
| 1866 | 9312869 | 275 | 1171 | 33 | 4 | 2 |
| 1867 | 9312870 | 248 | 995 | 32 | 6 | 3 |
| 1868 | 9312871 | 222 | 1009 | 19 | 4 | 5 |
| 1869 | 9312872 | 219 | 1045 | 31 | 0 | 4 |
| 1870 | 9312873 | 236 | 1014 | 29 | 4 | 3 |
| 1871 | 9312874 | 200 | 794 | 22 | 4 | 3 |
| 1872 | 9312875 | 227 | 1161 | 22 | 2 | 3 |
| 1873 | 9312876 | 254 | 1136 | 34 | 1 | 2 |
| 1874 | 9312877 | 241 | 1055 | 31 | 6 | 3 |
| 1875 | 9312878 | 188 | 973 | 21 | 0 | 2 |
| 1876 | 9312879 | 210 | 829 | 21 | 3 | 5 |
| 1877 | 9312880 | 255 | 1080 | 32 | 7 | 3 |
| 1878 | 9312881 | 187 | 903 | 24 | 1 | 3 |
| 1879 | 9312882 | 242 | 991 | 21 | 3 | 3 |
| 1880 | 9312883 | 255 | 1080 | 33 | 2 | 3 |
| 1881 | 9312884 | 289 | 1231 | 23 | 2 | 4 |
| 1882 | 9312885 | 269 | 1435 | 20 | 4 | 5 |
| 1883 | 9312886 | 275 | 881 | 20 | 7 | 4 |
| 1884 | 9312887 | 254 | 1336 | 22 | 7 | 6 |
| 1885 | 9312888 | 184 | 693 | 13 | 2 | 2 |
| 1886 | 9312889 | 395 | 1296 | 54 | 1 | 5 |
| 1887 | 9312890 | 237 | 1007 | 30 | 5 | 2 |
| 1888 | 9312891 | 243 | 851 | 26 | 0 | 4 |
| 1889 | 9312892 | 263 | 1085 | 30 | 5 | 3 |
| 1890 | 9312893 | 216 | 870 | 25 | 1 | 3 |
| 1891 | 9312894 | 282 | 1190 | 30 | 1 | 4 |
| 1892 | 9312895 | 239 | 819 | 22 | 2 | 2 |
| 1893 | 9312896 | 216 | 904 | 24 | 1 | 4 |
| 1894 | 9312897 | 234 | 957 | 25 | 3 | 2 |
| 1895 | 9312898 | 262 | 1134 | 28 | 0 | 3 |
| 1896 | 9312899 | 228 | 914 | 25 | 3 | 4 |
| 1897 | 9312900 | 204 | 880 | 21 | 1 | 2 |
| 1898 | 9312901 | 201 | 948 | 24 | 3 | 1 |
| 1899 | 9312902 | 233 | 915 | 27 | 3 | 3 |
| 1900 | 9312903 | 267 | 1185 | 21 | 3 | 2 |
| 1901 | 9312904 | 193 | 801 | 17 | 2 | 1 |
| 1902 | 9312905 | 220 | 1052 | 24 | 1 | 3 |
| 1903 | 9312906 | 207 | 798 | 13 | 3 | 2 |
| 1904 | 9312907 | 189 | 743 | 18 | 3 | 4 |
| 1905 | 9312908 | 266 | 1265 | 35 | 6 | 4 |
| 1906 | 9312909 | 287 | 1403 | 33 | 1 | 2 |
| 1907 | 9312910 | 239 | 1104 | 28 | 4 | 4 |
| 1908 | 9312911 | 202 | 868 | 38 | 3 | 3 |
| 1909 | 9312912 | 273 | 1338 | 35 | 3 | 2 |
| 1910 | 9312913 | 165 | 627 | 16 | 3 | 3 |
| 1911 | 9312914 | 284 | 1374 | 33 | 5 | 3 |
| 1912 | 9312915 | 203 | 838 | 16 | 2 | 3 |
| 1913 | 9312916 | 182 | 965 | 15 | 4 | 1 |
| 1914 | 9312917 | 257 | 971 | 25 | 1 | 2 |
| 1915 | 9312918 | 251 | 1158 | 29 | 4 | 3 |
| 1916 | 9312919 | 202 | 887 | 21 | 2 | 3 |
| 1917 | 9312920 | 221 | 1064 | 27 | 3 | 4 |
| 1918 | 9312921 | 228 | 1326 | 18 | 5 | 3 |
| 1919 | 9312922 | 253 | 1318 | 26 | 2 | 2 |
| 1920 | 9312923 | 295 | 1173 | 30 | 3 | 3 |
| 1921 | 9312924 | 185 | 843 | 13 | 4 | 4 |
| 1922 | 9312925 | 234 | 921 | 14 | 7 | 2 |
| 1923 | 9312926 | 227 | 1176 | 21 | 2 | 3 |
| 1924 | 9312927 | 261 | 974 | 36 | 8 | 3 |
| 1925 | 9312928 | 201 | 803 | 18 | 1 | 2 |
| 1926 | 9312929 | 262 | 1297 | 34 | 7 | 4 |
| 1927 | 9312930 | 238 | 1288 | 23 | 6 | 3 |
| 1928 | 9312931 | 271 | 1116 | 16 | 1 | 2 |
| 1929 | 9312932 | 209 | 816 | 23 | 4 | 4 |
| 1930 | 9312933 | 254 | 1223 | 26 | 2 | 3 |
| 1931 | 9312934 | 266 | 1165 | 17 | 6 | 5 |
| 1932 | 9312935 | 266 | 1058 | 10 | 4 | 5 |
| 1933 | 9312936 | 355 | 1741 | 53 | 2 | 4 |
| 1934 | 9312937 | 276 | 1241 | 25 | 3 | 3 |
| 1935 | 9312938 | 218 | 993 | 27 | 2 | 3 |
| 1936 | 9312939 | 319 | 1133 | 38 | 2 | 2 |
| 1937 | 9312940 | 206 | 849 | 15 | 7 | 3 |
| 1938 | 9312941 | 209 | 816 | 22 | 3 | 1 |
| 1939 | 9312942 | 233 | 999 | 33 | 3 | 5 |
| 1940 | 9312943 | 244 | 1012 | 17 | 8 | 3 |
| 1941 | 9312944 | 258 | 1079 | 23 | 17 | 3 |
| 1942 | 9312945 | 247 | 1084 | 26 | 4 | 4 |
| 1943 | 9312946 | 284 | 1077 | 18 | 7 | 7 |
| 1944 | 9312947 | 174 | 687 | 9 | 5 | 2 |
| 1945 | 9312948 | 216 | 704 | 24 | 4 | 4 |
| 1946 | 9312949 | 199 | 874 | 16 | 0 | 2 |
| 1947 | 9312950 | 208 | 956 | 19 | 4 | 5 |
| 1948 | 9312951 | 181 | 774 | 19 | 3 | 2 |
| 1949 | 9312952 | 171 | 517 | 9 | 2 | 1 |
| 1950 | 9312953 | 329 | 1439 | 46 | 7 | 5 |
| 1951 | 9312954 | 225 | 946 | 25 | 5 | 2 |
| 1952 | 9312955 | 248 | 974 | 27 | 5 | 3 |
| 1953 | 9312956 | 259 | 1259 | 23 | 4 | 3 |
| 1954 | 9312957 | 245 | 798 | 24 | 4 | 3 |
| 1955 | 9312958 | 174 | 642 | 12 | 0 | 1 |
| 1956 | 9312959 | 272 | 1202 | 31 | 4 | 4 |
| 1957 | 9312960 | 209 | 794 | 25 | 4 | 3 |
| 1958 | 9312961 | 307 | 1198 | 32 | 1 | 3 |
| 1959 | 9312962 | 291 | 1536 | 29 | 2 | 2 |
| 1960 | 9312963 | 271 | 842 | 35 | 2 | 5 |
| 1961 | 9312964 | 230 | 1161 | 40 | 1 | 3 |
| 1962 | 9312965 | 207 | 864 | 17 | 5 | 2 |
| 1963 | 9312966 | 246 | 759 | 24 | 3 | 4 |
| 1964 | 9312967 | 253 | 1028 | 21 | 3 | 5 |
| 1965 | 9312968 | 316 | 1402 | 31 | 3 | 5 |
| 1966 | 9312969 | 237 | 945 | 30 | 2 | 5 |
| 1967 | 9312970 | 261 | 1197 | 35 | 4 | 5 |
| 1968 | 9312971 | 199 | 783 | 10 | 2 | 4 |
| 1969 | 9312972 | 256 | 1322 | 24 | 4 | 3 |
| 1970 | 9312973 | 191 | 929 | 15 | 3 | 2 |
| 1971 | 9312974 | 287 | 1324 | 31 | 0 | 4 |
| 1972 | 9312975 | 231 | 1049 | 30 | 1 | 4 |
| 1973 | 9312976 | 297 | 1552 | 28 | 2 | 3 |
| 1974 | 9312977 | 236 | 1078 | 16 | 4 | 5 |
| 1975 | 9312978 | 205 | 681 | 20 | 1 | 4 |
| 1976 | 9312979 | 247 | 1133 | 26 | 3 | 3 |
| 1977 | 9312980 | 296 | 1106 | 30 | 0 | 5 |
| 1978 | 9312981 | 268 | 1108 | 20 | 2 | 2 |
| 1979 | 9312982 | 307 | 1282 | 38 | 5 | 4 |
| 1980 | 9312983 | 263 | 1246 | 34 | 2 | 3 |
| 1981 | 9312984 | 182 | 787 | 16 | 2 | 5 |
| 1982 | 9312985 | 175 | 692 | 17 | 2 | 3 |
| 1983 | 9312986 | 250 | 1018 | 23 | 5 | 3 |
| 1984 | 9312987 | 223 | 715 | 18 | 5 | 3 |
| 1985 | 9312988 | 191 | 847 | 25 | 2 | 4 |
| 1986 | 9312989 | 260 | 839 | 21 | 0 | 3 |
| 1987 | 9312990 | 283 | 1305 | 27 | 0 | 4 |
| 1988 | 9312991 | 226 | 810 | 22 | 2 | 4 |
| 1989 | 9312992 | 177 | 595 | 20 | 2 | 2 |
| 1990 | 9312993 | 246 | 959 | 23 | 4 | 4 |
| 1991 | 9312994 | 296 | 1145 | 30 | 0 | 2 |
| 1992 | 9312995 | 269 | 1309 | 32 | 5 | 3 |
| 1993 | 9312996 | 191 | 772 | 22 | 5 | 4 |
| 1994 | 9312997 | 200 | 847 | 23 | 0 | 3 |
| 1995 | 9312998 | 228 | 1000 | 26 | 7 | 3 |
| 1996 | 9312999 | 267 | 1024 | 30 | 13 | 3 |
| 1997 | 9313000 | 231 | 947 | 27 | 5 | 3 |
| 1998 | 9313001 | 281 | 1363 | 30 | 0 | 3 |
| 1999 | 9313002 | 233 | 1333 | 21 | 5 | 3 |
| 2000 | 9313003 | 204 | 1010 | 22 | 4 | 4 |
| 2001 | 9313004 | 312 | 1133 | 37 | 9 | 5 |
| 2002 | 9313005 | 209 | 987 | 18 | 5 | 4 |
| 2003 | 9313006 | 283 | 1257 | 26 | 1 | 6 |
| 2004 | 9313007 | 174 | 669 | 18 | 4 | 1 |
| 2005 | 9313008 | 235 | 1052 | 26 | 0 | 3 |
| 2006 | 9313009 | 255 | 1053 | 23 | 8 | 3 |
| 2007 | 9313010 | 305 | 1593 | 26 | 6 | 1 |
| 2008 | 9313011 | 257 | 1338 | 25 | 6 | 2 |
| 2009 | 9313012 | 184 | 863 | 24 | 8 | 2 |
| 2010 | 9313013 | 210 | 914 | 20 | 5 | 1 |
| 2011 | 9313014 | 214 | 1138 | 21 | 1 | 3 |
| 2012 | 9313015 | 247 | 1160 | 46 | 2 | 2 |
| 2013 | 9313016 | 252 | 1245 | 26 | 3 | 4 |
| 2014 | 9313017 | 305 | 1522 | 35 | 2 | 4 |
| 2015 | 9313018 | 280 | 1206 | 30 | 5 | 4 |
| 2016 | 9313019 | 296 | 1195 | 24 | 6 | 6 |
| 2017 | 9313020 | 335 | 1170 | 29 | 2 | 5 |
| 2018 | 9313021 | 327 | 1210 | 38 | 0 | 6 |
| 2019 | 9313022 | 269 | 1186 | 31 | 2 | 4 |
| 2020 | 9313023 | 283 | 985 | 30 | 1 | 5 |
| 2021 | 9313024 | 216 | 945 | 6 | 5 | 2 |
| 2022 | 9313025 | 217 | 973 | 21 | 4 | 2 |
| 2023 | 9313026 | 283 | 1459 | 44 | 5 | 4 |
| 2024 | 9313027 | 257 | 1138 | 32 | 3 | 4 |
| 2025 | 9313028 | 218 | 1012 | 22 | 3 | 2 |
| 2026 | 9313029 | 240 | 1071 | 24 | 1 | 4 |
| 2027 | 9313030 | 273 | 1007 | 19 | 4 | 2 |
| 2028 | 9313031 | 240 | 1097 | 31 | 7 | 3 |
| 2029 | 9313032 | 210 | 799 | 21 | 0 | 4 |
| 2030 | 9313033 | 241 | 950 | 15 | 2 | 3 |
| 2031 | 9313034 | 315 | 1325 | 18 | 2 | 6 |
| 2032 | 9313035 | 265 | 1134 | 45 | 2 | 2 |
| 2033 | 9313036 | 269 | 1211 | 33 | 3 | 3 |
| 2034 | 9313037 | 348 | 1697 | 40 | 4 | 3 |
| 2035 | 9313038 | 218 | 847 | 22 | 5 | 1 |
| 2036 | 9313039 | 237 | 1032 | 23 | 4 | 4 |
| 2037 | 9313040 | 219 | 1024 | 22 | 3 | 3 |
| 2038 | 9313041 | 290 | 1468 | 29 | 5 | 5 |
| 2039 | 9313042 | 308 | 1328 | 35 | 1 | 3 |
| 2040 | 9313043 | 252 | 946 | 33 | 2 | 3 |
| 2041 | 9313044 | 179 | 783 | 25 | 2 | 4 |
| 2042 | 9313045 | 227 | 933 | 24 | 2 | 3 |
| 2043 | 9313046 | 233 | 1109 | 27 | 3 | 4 |
| 2044 | 9313047 | 175 | 876 | 20 | 2 | 2 |
| 2045 | 9313048 | 198 | 859 | 16 | 6 | 3 |
| 2046 | 9313049 | 281 | 941 | 21 | 7 | 6 |
| 2047 | 9313050 | 252 | 1000 | 27 | 3 | 3 |
| 2048 | 9313051 | 239 | 927 | 16 | 7 | 4 |
| 2049 | 9313052 | 271 | 1153 | 18 | 0 | 7 |
| 2050 | 9313053 | 287 | 1314 | 16 | 5 | 4 |
| 2051 | 9313054 | 241 | 1171 | 25 | 1 | 4 |
| 2052 | 9313055 | 252 | 1118 | 20 | 2 | 3 |
| 2053 | 9313056 | 331 | 1261 | 34 | 3 | 2 |
| 2054 | 9313057 | 183 | 848 | 21 | 0 | 3 |
| 2055 | 9313058 | 322 | 1541 | 39 | 2 | 5 |
| 2056 | 9313059 | 262 | 1300 | 33 | 3 | 5 |
| 2057 | 9313060 | 201 | 745 | 14 | 1 | 4 |
| 2058 | 9313061 | 250 | 1096 | 21 | 3 | 1 |
| 2059 | 9313062 | 262 | 892 | 31 | 5 | 6 |
| 2060 | 9313063 | 238 | 1219 | 27 | 6 | 3 |
| 2061 | 9313064 | 214 | 1146 | 26 | 1 | 2 |
| 2062 | 9313065 | 206 | 733 | 15 | 3 | 6 |
| 2063 | 9313066 | 326 | 1245 | 39 | 4 | 6 |
| 2064 | 9313067 | 258 | 1022 | 26 | 5 | 4 |
| 2065 | 9313068 | 209 | 841 | 19 | 1 | 4 |
| 2066 | 9313069 | 192 | 816 | 20 | 2 | 5 |
| 2067 | 9313070 | 263 | 949 | 27 | 1 | 4 |
| 2068 | 9313071 | 217 | 1076 | 29 | 0 | 5 |
| 2069 | 9313072 | 172 | 687 | 13 | 2 | 3 |
| 2070 | 9313073 | 219 | 1170 | 29 | 3 | 3 |
| 2071 | 9313074 | 227 | 1073 | 21 | 3 | 2 |
| 2072 | 9313075 | 303 | 1338 | 39 | 2 | 4 |
| 2073 | 9313076 | 198 | 797 | 21 | 1 | 2 |
| 2074 | 9313077 | 258 | 1266 | 29 | 3 | 2 |
| 2075 | 9313078 | 224 | 1032 | 22 | 6 | 3 |
| 2076 | 9313079 | 233 | 876 | 26 | 3 | 4 |
| 2077 | 9313080 | 236 | 793 | 24 | 2 | 4 |
| 2078 | 9313081 | 243 | 1250 | 29 | 3 | 3 |
| 2079 | 9313082 | 370 | 2097 | 48 | 2 | 4 |
| 2080 | 9313083 | 237 | 1231 | 22 | 3 | 2 |
| 2081 | 9313084 | 246 | 1183 | 33 | 3 | 3 |
| 2082 | 9313085 | 153 | 520 | 10 | 6 | 1 |
| 2083 | 9313086 | 196 | 908 | 16 | 4 | 3 |
| 2084 | 9313087 | 195 | 684 | 29 | 5 | 4 |
| 2085 | 9313088 | 208 | 1015 | 22 | 3 | 2 |
| 2086 | 9313089 | 230 | 826 | 31 | 6 | 4 |
| 2087 | 9313090 | 206 | 904 | 25 | 4 | 1 |
| 2088 | 9313091 | 199 | 955 | 21 | 7 | 4 |
| 2089 | 9313092 | 243 | 1237 | 29 | 2 | 3 |
| 2090 | 9313093 | 247 | 1087 | 20 | 6 | 5 |
| 2091 | 9313094 | 211 | 971 | 26 | 4 | 0 |
| 2092 | 9313095 | 374 | 2098 | 49 | 3 | 3 |
| 2093 | 9313096 | 239 | 1332 | 18 | 11 | 2 |
| 2094 | 9313097 | 266 | 1197 | 29 | 3 | 5 |
| 2095 | 9313098 | 328 | 1463 | 43 | 6 | 4 |
| 2096 | 9313099 | 218 | 1117 | 28 | 1 | 2 |
| 2097 | 9313100 | 279 | 955 | 17 | 2 | 2 |
| 2098 | 9313101 | 185 | 849 | 18 | 5 | 2 |
| 2099 | 9313102 | 230 | 1005 | 31 | 3 | 3 |
| 2100 | 9313103 | 268 | 1309 | 30 | 5 | 2 |
| 2101 | 9313104 | 207 | 995 | 23 | 8 | 2 |
| 2102 | 9313105 | 261 | 1030 | 36 | 3 | 4 |
| 2103 | 9313106 | 243 | 1046 | 26 | 0 | 3 |
| 2104 | 9313107 | 215 | 772 | 23 | 2 | 4 |
| 2105 | 9313108 | 284 | 1347 | 39 | 0 | 4 |
| 2106 | 9313109 | 232 | 959 | 16 | 2 | 2 |
| 2107 | 9313110 | 225 | 974 | 23 | 7 | 3 |
| 2108 | 9313111 | 207 | 654 | 19 | 2 | 3 |
| 2109 | 9313112 | 196 | 766 | 13 | 4 | 4 |
| 2110 | 9313113 | 267 | 1075 | 29 | 10 | 4 |
| 2111 | 9313114 | 209 | 636 | 10 | 0 | 2 |

## Throughput

- Turns simulated: 531382 (first play of each game)
- Aggregate: 288.4 turns/s over 1842.3s wall
- Per game thread: 36.2 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
