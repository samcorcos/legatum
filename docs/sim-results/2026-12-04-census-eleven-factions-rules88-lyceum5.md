# Simulation: census-eleven-factions-rules88-lyceum5 (2026-12-04)

2112 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 6 threads, started 2026-12-04T01:18:23Z. Wall time 1166.4s.

Source checkout at run start: `b2d2adcea7021d19d2aa47a1d5974f2fdfef6332`; dirty: yes. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["./target/release/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9311003","--threads","6","--label","census-eleven-factions-rules88-lyceum5"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 207.1 / 204 / 120-362 |
| Win reason mix | VP hold 99.8%, Capitals 0.2%, Draw 0.0% |
| Median end turn | 204 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 0.2% / 99.8% / 0.0% / 0.0% |
| Games reaching the World War era (any empire) | 2005 of 2112 (94.9%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 3228 / 676 / 2148 / 404 |
| Hold break rate | 20.9% of started; 23.9% of resolved (broken / (broken + completed)) |
| Hold wins | 2107 |
| First reach to win, turns (mean / median / min-max) | 10.6 / 9 / 9-78 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 240 |
| Wins by a team another team beat to its target | 215 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 2107 | 207.1 / 204 / 120-362 |
| Capitals | 4 | 250.2 / 259 / 214-281 |
| Draw | 1 | 214.0 / 214 / 214-214 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 146 | 6.9% |
| India | 176 | 8.3% |
| Byzantium | 239 | 11.3% |
| Germany | 182 | 8.6% |
| Celts | 377 | 17.9% |
| Mongols | 143 | 6.8% |
| Sparta | 94 | 4.5% |
| Athens | 318 | 15.1% |
| Aztecs | 232 | 11.0% |
| Egypt | 122 | 5.8% |
| Rome | 82 | 3.9% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 2107 | 99.8% |
| Conquest | 0 | 0.0% |
| Capitals | 4 | 0.2% |
| Turn limit | 0 | 0.0% |
| Draw | 1 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 146 | 9.5% |
| India | 1536 | 176 | 11.5% |
| Byzantium | 1536 | 239 | 15.6% |
| Germany | 1536 | 182 | 11.8% |
| Celts | 1536 | 377 | 24.5% |
| Mongols | 1536 | 143 | 9.3% |
| Sparta | 1536 | 94 | 6.1% |
| Athens | 1536 | 318 | 20.7% |
| Aztecs | 1536 | 232 | 15.1% |
| Egypt | 1536 | 122 | 7.9% |
| Rome | 1536 | 82 | 5.3% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2111 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 146 | 9.5% |
| India | Hard | 1536 | 176 | 11.5% |
| Byzantium | Hard | 1536 | 239 | 15.6% |
| Germany | Hard | 1536 | 182 | 11.8% |
| Celts | Hard | 1536 | 377 | 24.5% |
| Mongols | Hard | 1536 | 143 | 9.3% |
| Sparta | Hard | 1536 | 94 | 6.1% |
| Athens | Hard | 1536 | 318 | 20.7% |
| Aztecs | Hard | 1536 | 232 | 15.1% |
| Egypt | Hard | 1536 | 122 | 7.9% |
| Rome | Hard | 1536 | 82 | 5.3% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 50 | 3.3% | 107 | 154 | 188 | 222 | 265 |
| India | 1536 | 508 | 33.1% | 68 | 90 | 128 | 190 | 301 |
| Byzantium | 1536 | 1213 | 79.0% | 71 | 82 | 98 | 135 | 234 |
| Germany | 1536 | 107 | 7.0% | 101 | 133 | 176 | 218 | 247 |
| Celts | 1536 | 872 | 56.8% | 26 | 162 | 194 | 210 | 211 |
| Mongols | 1536 | 107 | 7.0% | 116 | 159 | 196 | 227 | 286 |
| Sparta | 1536 | 41 | 2.7% | 140 | 165 | 207 | 251 | 278 |
| Athens | 1536 | 434 | 28.3% | 111 | 158 | 184 | 253 | 255 |
| Aztecs | 1536 | 381 | 24.8% | 114 | 174 | 207 | 229 | 263 |
| Egypt | 1536 | 318 | 20.7% | 124 | 194 | 201 | 231 | 281 |
| Rome | 1536 | 18 | 1.2% | 104 | 131 | 189 | 234 | 251 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 300 | 202 | 300 | 223 | 62 | 74 | 0 | - | - | 645 | 187 | 10.2 | 0.5 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 1 | 67 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 120 | 178 | 204 | 243 | 362 |
| Winning team VP | 8 | 10 | 11 | 12 | 19 |
| First Soldier completed (turn, per empire) | 6 | 8 | 12 | 53 | 233 |
| First Settler completed (turn, per empire) | 2 | 12 | 16 | 29 | 203 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 6 | 17 | 23 | 52 | 222 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16069 | 827 |
| First Settler completed | 14671 | 2225 |
| First city founded | 16896 | 0 |
| Second city founded | 15720 | 1176 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 3024 |
| 1 | 1833 |
| 2 | 1805 |
| 3 | 1573 |
| 4 | 1529 |
| 5 | 1344 |
| 6 | 1132 |
| 7 | 888 |
| 8 | 706 |
| 9 | 510 |
| 10 | 1191 |
| 11 | 805 |
| 12 | 334 |
| 13 | 151 |
| 14 | 48 |
| 15 | 16 |
| 16 | 5 |
| 17 | 1 |
| 19 | 1 |

## End state

- Average game length: 207.1 turns
- Average cities per empire: 4.30
- Average techs per empire: 25.69
- Average eliminations per game: 2.14

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2111 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4995** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 8363 | 518 | 6.2% | 49.5% | 24.5% |
| Wide | 4487 | 1388 | 30.9% | 26.6% | 65.8% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 38 | 2 | 5.3% | 0.2% | 0.1% |
| Economic | 1091 | 170 | 15.6% | 6.5% | 8.1% |
| Generalist | 2917 | 33 | 1.1% | 17.3% | 1.6% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 16.9% / 3.3% (1983) | n/a / n/a (0) | 26.5% / 6.5% (38) | 23.2% / 6.2% (866) | 84.5% / 2.4% (1788) |
| Wide | 79.8% / 3.3% (1983) | — | n/a / n/a (0) | 70.2% / 9.3% (33) | 60.7% / 6.0% (799) | 95.8% / 0.7% (1680) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 67.0% / 6.5% (38) | 20.5% / 9.3% (33) | n/a / n/a (0) | — | 39.3% / 17.9% (14) | 94.4% / 4.8% (33) |
| Economic | 70.6% / 6.2% (866) | 33.2% / 6.0% (799) | n/a / n/a (0) | 42.9% / 17.9% (14) | — | 92.4% / 2.3% (691) |
| Generalist | 13.0% / 2.4% (1788) | 3.5% / 0.7% (1680) | n/a / n/a (0) | 0.8% / 4.8% (33) | 5.3% / 2.3% (691) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 18 / 482 | 109 / 545 | 0 / 0 | 1 / 2 | 18 / 211 | 0 / 296 |
| India | 74 / 862 | 100 / 320 | 0 / 0 | 0 / 0 | 1 / 11 | 1 / 343 |
| Byzantium | 23 / 350 | 176 / 608 | 0 / 0 | 0 / 1 | 32 / 190 | 8 / 387 |
| Germany | 34 / 623 | 133 / 525 | 0 / 0 | 0 / 1 | 14 / 79 | 1 / 308 |
| Celts | 56 / 472 | 307 / 677 | 0 / 0 | 0 / 2 | 14 / 119 | 0 / 266 |
| Mongols | 103 / 1212 | 37 / 73 | 0 / 0 | 0 / 0 | 3 / 13 | 0 / 238 |
| Sparta | 43 / 1227 | 21 / 124 | 0 / 0 | 1 / 28 | 19 / 65 | 10 / 92 |
| Athens | 43 / 440 | 236 / 560 | 0 / 0 | 0 / 0 | 29 / 133 | 10 / 403 |
| Aztecs | 51 / 574 | 158 / 484 | 0 / 0 | 0 / 2 | 21 / 121 | 2 / 355 |
| Egypt | 20 / 759 | 91 / 516 | 0 / 0 | 0 / 2 | 11 / 114 | 0 / 145 |
| Rome | 53 / 1362 | 20 / 55 | 0 / 0 | 0 / 0 | 8 / 35 | 1 / 84 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 6.

- insufficient evidence: 6 under-sampled matchups; 2111 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 29944/2112 | 14.178 | 2112/2112 (100.0%) |
| Peace offers | 135048/2112 | 63.943 | 2112/2112 (100.0%) |
| Peace agreements | 23121/2112 | 10.947 | 2111/2112 (100.0%) |
| Battles | 2053453/2112 | 972.279 | 2112/2112 (100.0%) |
| City captures | 39852/2112 | 18.869 | 2112/2112 (100.0%) |
| Settler captures | 6526/2112 | 3.090 | 1924/2112 (91.1%) |
| Eliminations | 4520/2112 | 2.140 | 2019/2112 (95.6%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 14814/16896 | 14814/16896 | 6042/2111 |
| Faction goals | 7030/16896 | 7030/16896 | 2822/2111 |
| Era objectives | 47843/16896 | 47843/16896 | 11961/2111 |
| Capitals taken | 4321/16896 | 4321/16896 | 2299/2111 |
| Total VP | 74008/16896 | 74008/16896 | 23124/2111 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 100/1276 (7.8%) | 0 |
| Tied leaders (winner in set) | 548/836 (65.6%) | 1 |
| Any leader set | 648/2112 (30.7%) | 1 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 14942/16896 | 7 | 38 | 46 | 52 | 166 | -1.4 (2111) |
| Medieval | 14672/16896 | 38 | 67 | 74 | 96 | 189 | -5.0 (2111) |
| Renaissance | 14180/16896 | 89 | 107 | 118 | 137 | 221 | -7.2 (2111) |
| Industrial | 12448/16896 | 95 | 135 | 154 | 177 | 283 | -13.9 (2104) |
| Machine Age | 8067/16896 | 136 | 168 | 186 | 209 | 312 | -6.9 (1946) |
| World War | 7544/16896 | 146 | 172 | 188 | 209 | 312 | -6.6 (1942) |
| Modern | 1420/16896 | 176 | 203 | 225 | 255 | 306 | -3.3 (504) |
| Future | 153/16896 | 203 | 223 | 256 | 289 | 351 | -0.9 (61) |

Research idle turns (techs left, no research set): 4363, of which stalled (two or more in a row): 1.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16806/16896 | 8 | 3276 BC | 6000 BC |
| Ancient | Bronze Working | 14931/16896 | 16 | 2449 BC | 3300 BC |
| Ancient | Masonry | 16886/16896 | 14 | 2656 BC | 3000 BC |
| Ancient | Currency | 15019/16896 | 46 | 201 BC | 600 BC |
| Ancient | Writing | 15551/16896 | 34 | 801 BC | 3200 BC |
| Classical | Mathematics | 15091/16896 | 41 | 451 BC | 300 BC |
| Classical | Engineering | 14862/16896 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15714/16896 | 29 | 1104 BC | 1200 BC |
| Classical | Code of Laws | 14759/16896 | 71 | 830 AD | 1754 BC |
| Classical | Philosophy | 14678/16896 | 71 | 830 AD | 500 BC |
| Medieval | Feudalism | 14724/16896 | 81 | 1130 AD | n/a |
| Medieval | Machinery | 14782/16896 | 64 | 620 AD | n/a |
| Medieval | Chivalry | 13349/16896 | 90 | 1400 AD | n/a |
| Medieval | Education | 14274/16896 | 113 | 1630 AD | 1088 AD |
| Medieval | Crop Rotation | 14219/16896 | 117 | 1670 AD | n/a |
| Renaissance | Gunpowder | 14606/16896 | 88 | 1340 AD | n/a |
| Renaissance | Metallurgy | 14432/16896 | 106 | 1560 AD | n/a |
| Renaissance | Military Engineering | 14480/16896 | 102 | 1520 AD | n/a |
| Renaissance | Banking | 13307/16896 | 143 | 1816 AD | 1397 AD |
| Renaissance | Printing Press | 12536/16896 | 153 | 1854 AD | 1440 AD |
| Industrial | Rifling | 13598/16896 | 138 | 1798 AD | n/a |
| Industrial | Military Science | 13780/16896 | 128 | 1761 AD | n/a |
| Industrial | Ballistics | 13097/16896 | 146 | 1828 AD | n/a |
| Industrial | Industrialization | 12734/16896 | 150 | 1842 AD | 1769 AD |
| Industrial | Railways | 8087/16896 | 186 | 1909 AD | 1825 AD |
| Machine Age | Replaceable Parts | 11630/16896 | 163 | 1883 AD | 1800 AD |
| Machine Age | Combustion | 10122/16896 | 174 | 1895 AD | 1876 AD |
| Machine Age | Steel | 10946/16896 | 168 | 1889 AD | 1856 AD |
| Machine Age | Flight | 9054/16896 | 179 | 1901 AD | 1903 AD |
| Machine Age | Electricity | 8534/16896 | 184 | 1907 AD | 1879 AD |
| World War | Mass Mobilisation | 3481/16896 | 208 | 1939 AD | n/a |
| World War | Rocketry | 2826/16896 | 212 | 1945 AD | 1926 AD |
| World War | Armoured Warfare | 2313/16896 | 216 | 1952 AD | 1916 AD |
| World War | Air Power | 1883/16896 | 220 | 1962 AD | n/a |
| World War | Electronics | 6056/16896 | 195 | 1921 AD | n/a |
| Modern | Mechanised Warfare | 538/16896 | 235 | 1998 AD | n/a |
| Modern | Composite Armour | 477/16896 | 237 | 2002 AD | n/a |
| Modern | Guided Missiles | 719/16896 | 234 | 1995 AD | n/a |
| Modern | Jet Engines | 471/16896 | 241 | 2011 AD | 1939 AD |
| Modern | Green Revolution | 4339/16896 | 203 | 1932 AD | n/a |
| Future | Autonomous Systems | 75/16896 | 258 | 2034 AD | n/a |
| Future | Robotics | 258/16896 | 255 | 2031 AD | n/a |
| Future | Fusion Power | 700/16896 | 235 | 1998 AD | n/a |
| Future | Stealth Technology | 146/16896 | 257 | 2033 AD | n/a |
| Future | Recursive AI | 93/16896 | 259 | 2035 AD | n/a |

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
| 0 | 0.00 | 56.77 |
| 1 | 60.20 | 11.95 |
| 2 | 15.61 | 2.82 |
| 3 | 3.20 | 0.63 |
| 4 | 0.52 | 0.10 |
| 5 | 0.06 | 0.02 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 9311003 | 247 | 1416 | 28 | 5 | 2 |
| 1 | 9311004 | 178 | 733 | 9 | 4 | 0 |
| 2 | 9311005 | 225 | 1055 | 21 | 3 | 2 |
| 3 | 9311006 | 229 | 1191 | 11 | 1 | 2 |
| 4 | 9311007 | 179 | 585 | 10 | 2 | 2 |
| 5 | 9311008 | 228 | 1288 | 21 | 5 | 2 |
| 6 | 9311009 | 199 | 970 | 14 | 6 | 1 |
| 7 | 9311010 | 189 | 717 | 19 | 9 | 2 |
| 8 | 9311011 | 169 | 667 | 17 | 11 | 3 |
| 9 | 9311012 | 184 | 726 | 16 | 0 | 2 |
| 10 | 9311013 | 242 | 1273 | 16 | 5 | 2 |
| 11 | 9311014 | 220 | 662 | 16 | 4 | 3 |
| 12 | 9311015 | 186 | 774 | 16 | 5 | 2 |
| 13 | 9311016 | 233 | 1215 | 14 | 0 | 1 |
| 14 | 9311017 | 179 | 755 | 14 | 6 | 1 |
| 15 | 9311018 | 180 | 956 | 17 | 4 | 1 |
| 16 | 9311019 | 193 | 795 | 9 | 2 | 3 |
| 17 | 9311020 | 221 | 1185 | 20 | 7 | 1 |
| 18 | 9311021 | 193 | 842 | 16 | 6 | 2 |
| 19 | 9311022 | 177 | 764 | 17 | 4 | 1 |
| 20 | 9311023 | 219 | 897 | 14 | 3 | 3 |
| 21 | 9311024 | 219 | 967 | 21 | 4 | 3 |
| 22 | 9311025 | 193 | 647 | 10 | 1 | 2 |
| 23 | 9311026 | 204 | 963 | 17 | 1 | 1 |
| 24 | 9311027 | 182 | 676 | 11 | 2 | 2 |
| 25 | 9311028 | 239 | 1181 | 22 | 3 | 3 |
| 26 | 9311029 | 223 | 1017 | 18 | 2 | 2 |
| 27 | 9311030 | 202 | 695 | 14 | 3 | 2 |
| 28 | 9311031 | 204 | 899 | 25 | 8 | 2 |
| 29 | 9311032 | 225 | 1041 | 28 | 5 | 0 |
| 30 | 9311033 | 275 | 729 | 15 | 1 | 4 |
| 31 | 9311034 | 197 | 885 | 18 | 3 | 3 |
| 32 | 9311035 | 259 | 1516 | 36 | 8 | 3 |
| 33 | 9311036 | 188 | 806 | 15 | 2 | 1 |
| 34 | 9311037 | 189 | 847 | 11 | 4 | 2 |
| 35 | 9311038 | 242 | 729 | 14 | 1 | 5 |
| 36 | 9311039 | 211 | 936 | 22 | 1 | 3 |
| 37 | 9311040 | 204 | 846 | 15 | 2 | 2 |
| 38 | 9311041 | 226 | 1037 | 18 | 9 | 3 |
| 39 | 9311042 | 206 | 930 | 17 | 4 | 3 |
| 40 | 9311043 | 214 | 933 | 22 | 3 | 1 |
| 41 | 9311044 | 216 | 960 | 18 | 2 | 2 |
| 42 | 9311045 | 205 | 983 | 19 | 6 | 2 |
| 43 | 9311046 | 190 | 1066 | 20 | 3 | 2 |
| 44 | 9311047 | 184 | 836 | 17 | 3 | 2 |
| 45 | 9311048 | 191 | 771 | 24 | 2 | 1 |
| 46 | 9311049 | 171 | 617 | 19 | 5 | 3 |
| 47 | 9311050 | 213 | 972 | 17 | 3 | 3 |
| 48 | 9311051 | 219 | 1131 | 24 | 3 | 3 |
| 49 | 9311052 | 215 | 818 | 26 | 0 | 3 |
| 50 | 9311053 | 223 | 918 | 14 | 3 | 3 |
| 51 | 9311054 | 192 | 713 | 18 | 1 | 2 |
| 52 | 9311055 | 189 | 892 | 11 | 2 | 0 |
| 53 | 9311056 | 192 | 777 | 28 | 3 | 4 |
| 54 | 9311057 | 171 | 681 | 17 | 2 | 2 |
| 55 | 9311058 | 189 | 860 | 8 | 4 | 1 |
| 56 | 9311059 | 189 | 911 | 19 | 0 | 2 |
| 57 | 9311060 | 190 | 917 | 16 | 5 | 1 |
| 58 | 9311061 | 195 | 783 | 15 | 3 | 0 |
| 59 | 9311062 | 147 | 687 | 13 | 3 | 0 |
| 60 | 9311063 | 231 | 1039 | 28 | 7 | 4 |
| 61 | 9311064 | 250 | 1473 | 24 | 2 | 2 |
| 62 | 9311065 | 185 | 940 | 16 | 9 | 3 |
| 63 | 9311066 | 218 | 1232 | 28 | 5 | 1 |
| 64 | 9311067 | 184 | 839 | 8 | 3 | 1 |
| 65 | 9311068 | 184 | 840 | 14 | 3 | 1 |
| 66 | 9311069 | 150 | 510 | 14 | 2 | 2 |
| 67 | 9311070 | 196 | 1173 | 22 | 5 | 0 |
| 68 | 9311071 | 215 | 967 | 19 | 3 | 2 |
| 69 | 9311072 | 237 | 1170 | 29 | 2 | 1 |
| 70 | 9311073 | 203 | 1037 | 16 | 5 | 1 |
| 71 | 9311074 | 209 | 1120 | 32 | 1 | 1 |
| 72 | 9311075 | 188 | 1041 | 17 | 3 | 2 |
| 73 | 9311076 | 217 | 1028 | 21 | 4 | 3 |
| 74 | 9311077 | 184 | 1027 | 12 | 4 | 1 |
| 75 | 9311078 | 200 | 986 | 15 | 6 | 3 |
| 76 | 9311079 | 310 | 1496 | 23 | 3 | 1 |
| 77 | 9311080 | 204 | 1129 | 27 | 3 | 4 |
| 78 | 9311081 | 226 | 1088 | 27 | 2 | 3 |
| 79 | 9311082 | 216 | 1191 | 11 | 6 | 0 |
| 80 | 9311083 | 188 | 842 | 14 | 1 | 2 |
| 81 | 9311084 | 207 | 1079 | 10 | 2 | 1 |
| 82 | 9311085 | 183 | 712 | 16 | 0 | 3 |
| 83 | 9311086 | 201 | 1017 | 23 | 4 | 2 |
| 84 | 9311087 | 183 | 855 | 19 | 2 | 2 |
| 85 | 9311088 | 205 | 871 | 16 | 2 | 3 |
| 86 | 9311089 | 224 | 1043 | 26 | 5 | 2 |
| 87 | 9311090 | 218 | 1008 | 17 | 2 | 0 |
| 88 | 9311091 | 207 | 922 | 17 | 5 | 3 |
| 89 | 9311092 | 171 | 530 | 16 | 2 | 4 |
| 90 | 9311093 | 196 | 874 | 14 | 3 | 0 |
| 91 | 9311094 | 169 | 417 | 11 | 1 | 2 |
| 92 | 9311095 | 213 | 829 | 19 | 3 | 2 |
| 93 | 9311096 | 175 | 828 | 13 | 3 | 2 |
| 94 | 9311097 | 238 | 1063 | 16 | 6 | 3 |
| 95 | 9311098 | 220 | 1029 | 21 | 0 | 3 |
| 96 | 9311099 | 214 | 810 | 21 | 4 | 3 |
| 97 | 9311100 | 237 | 1071 | 24 | 7 | 3 |
| 98 | 9311101 | 167 | 709 | 11 | 0 | 3 |
| 99 | 9311102 | 214 | 1088 | 26 | 4 | 2 |
| 100 | 9311103 | 195 | 870 | 11 | 3 | 3 |
| 101 | 9311104 | 197 | 895 | 16 | 2 | 1 |
| 102 | 9311105 | 187 | 909 | 19 | 3 | 1 |
| 103 | 9311106 | 190 | 829 | 12 | 0 | 3 |
| 104 | 9311107 | 215 | 777 | 18 | 1 | 1 |
| 105 | 9311108 | 162 | 674 | 9 | 2 | 1 |
| 106 | 9311109 | 276 | 1529 | 24 | 3 | 2 |
| 107 | 9311110 | 236 | 1024 | 24 | 8 | 2 |
| 108 | 9311111 | 179 | 672 | 21 | 5 | 2 |
| 109 | 9311112 | 209 | 955 | 15 | 6 | 2 |
| 110 | 9311113 | 213 | 1014 | 12 | 6 | 2 |
| 111 | 9311114 | 229 | 847 | 30 | 4 | 3 |
| 112 | 9311115 | 214 | 986 | 20 | 6 | 3 |
| 113 | 9311116 | 189 | 783 | 13 | 4 | 3 |
| 114 | 9311117 | 228 | 1025 | 20 | 3 | 4 |
| 115 | 9311118 | 219 | 821 | 15 | 5 | 4 |
| 116 | 9311119 | 198 | 804 | 19 | 5 | 4 |
| 117 | 9311120 | 199 | 1064 | 17 | 3 | 1 |
| 118 | 9311121 | 251 | 1167 | 17 | 3 | 4 |
| 119 | 9311122 | 224 | 914 | 18 | 2 | 5 |
| 120 | 9311123 | 198 | 823 | 10 | 4 | 3 |
| 121 | 9311124 | 210 | 981 | 10 | 1 | 2 |
| 122 | 9311125 | 195 | 613 | 9 | 1 | 4 |
| 123 | 9311126 | 196 | 802 | 18 | 2 | 3 |
| 124 | 9311127 | 214 | 1102 | 10 | 2 | 3 |
| 125 | 9311128 | 206 | 1026 | 12 | 5 | 4 |
| 126 | 9311129 | 196 | 1022 | 16 | 5 | 2 |
| 127 | 9311130 | 181 | 787 | 10 | 3 | 2 |
| 128 | 9311131 | 195 | 1079 | 20 | 7 | 1 |
| 129 | 9311132 | 193 | 576 | 11 | 4 | 2 |
| 130 | 9311133 | 178 | 731 | 13 | 1 | 1 |
| 131 | 9311134 | 176 | 726 | 19 | 3 | 3 |
| 132 | 9311135 | 197 | 924 | 27 | 2 | 3 |
| 133 | 9311136 | 243 | 1073 | 26 | 2 | 4 |
| 134 | 9311137 | 212 | 1060 | 21 | 2 | 2 |
| 135 | 9311138 | 215 | 1079 | 36 | 2 | 3 |
| 136 | 9311139 | 195 | 858 | 7 | 0 | 1 |
| 137 | 9311140 | 198 | 828 | 14 | 0 | 2 |
| 138 | 9311141 | 203 | 975 | 22 | 2 | 2 |
| 139 | 9311142 | 240 | 1360 | 29 | 0 | 1 |
| 140 | 9311143 | 180 | 694 | 10 | 2 | 2 |
| 141 | 9311144 | 197 | 1094 | 18 | 2 | 1 |
| 142 | 9311145 | 276 | 1686 | 41 | 4 | 3 |
| 143 | 9311146 | 227 | 1026 | 20 | 3 | 2 |
| 144 | 9311147 | 212 | 1149 | 23 | 2 | 2 |
| 145 | 9311148 | 185 | 920 | 16 | 5 | 0 |
| 146 | 9311149 | 186 | 850 | 15 | 2 | 3 |
| 147 | 9311150 | 201 | 1229 | 22 | 2 | 0 |
| 148 | 9311151 | 194 | 840 | 14 | 5 | 2 |
| 149 | 9311152 | 207 | 1234 | 15 | 4 | 1 |
| 150 | 9311153 | 183 | 1024 | 12 | 3 | 1 |
| 151 | 9311154 | 273 | 1700 | 33 | 2 | 3 |
| 152 | 9311155 | 213 | 1203 | 17 | 2 | 2 |
| 153 | 9311156 | 205 | 826 | 22 | 3 | 3 |
| 154 | 9311157 | 204 | 1062 | 17 | 3 | 1 |
| 155 | 9311158 | 184 | 932 | 12 | 2 | 1 |
| 156 | 9311159 | 161 | 682 | 14 | 1 | 0 |
| 157 | 9311160 | 191 | 1083 | 9 | 2 | 3 |
| 158 | 9311161 | 175 | 980 | 18 | 4 | 1 |
| 159 | 9311162 | 200 | 871 | 15 | 4 | 1 |
| 160 | 9311163 | 258 | 1273 | 21 | 4 | 1 |
| 161 | 9311164 | 213 | 1307 | 25 | 4 | 2 |
| 162 | 9311165 | 314 | 2090 | 31 | 7 | 3 |
| 163 | 9311166 | 242 | 1451 | 25 | 6 | 2 |
| 164 | 9311167 | 196 | 995 | 18 | 5 | 1 |
| 165 | 9311168 | 205 | 1056 | 19 | 7 | 0 |
| 166 | 9311169 | 205 | 1161 | 21 | 4 | 1 |
| 167 | 9311170 | 201 | 886 | 19 | 2 | 2 |
| 168 | 9311171 | 245 | 1202 | 25 | 4 | 2 |
| 169 | 9311172 | 224 | 1307 | 14 | 6 | 1 |
| 170 | 9311173 | 211 | 901 | 28 | 2 | 2 |
| 171 | 9311174 | 249 | 1187 | 39 | 0 | 3 |
| 172 | 9311175 | 179 | 776 | 21 | 6 | 4 |
| 173 | 9311176 | 216 | 894 | 12 | 0 | 1 |
| 174 | 9311177 | 215 | 1160 | 11 | 1 | 1 |
| 175 | 9311178 | 225 | 1201 | 29 | 3 | 1 |
| 176 | 9311179 | 247 | 1011 | 14 | 6 | 3 |
| 177 | 9311180 | 217 | 923 | 24 | 4 | 4 |
| 178 | 9311181 | 198 | 1005 | 13 | 1 | 2 |
| 179 | 9311182 | 230 | 1200 | 20 | 5 | 2 |
| 180 | 9311183 | 210 | 1104 | 18 | 6 | 2 |
| 181 | 9311184 | 183 | 745 | 13 | 5 | 1 |
| 182 | 9311185 | 237 | 1030 | 12 | 4 | 2 |
| 183 | 9311186 | 173 | 514 | 6 | 5 | 1 |
| 184 | 9311187 | 218 | 986 | 20 | 2 | 2 |
| 185 | 9311188 | 243 | 1078 | 28 | 3 | 2 |
| 186 | 9311189 | 174 | 640 | 11 | 2 | 3 |
| 187 | 9311190 | 218 | 1194 | 26 | 4 | 3 |
| 188 | 9311191 | 182 | 963 | 15 | 3 | 1 |
| 189 | 9311192 | 183 | 711 | 11 | 7 | 1 |
| 190 | 9311193 | 170 | 571 | 18 | 3 | 3 |
| 191 | 9311194 | 193 | 682 | 13 | 0 | 2 |
| 192 | 9311195 | 247 | 1124 | 27 | 7 | 2 |
| 193 | 9311196 | 206 | 1022 | 18 | 4 | 2 |
| 194 | 9311197 | 188 | 916 | 9 | 5 | 3 |
| 195 | 9311198 | 221 | 1349 | 24 | 5 | 4 |
| 196 | 9311199 | 183 | 879 | 20 | 5 | 2 |
| 197 | 9311200 | 265 | 1264 | 20 | 8 | 4 |
| 198 | 9311201 | 362 | 1864 | 38 | 6 | 3 |
| 199 | 9311202 | 200 | 934 | 19 | 3 | 2 |
| 200 | 9311203 | 213 | 1084 | 21 | 3 | 1 |
| 201 | 9311204 | 202 | 1108 | 11 | 3 | 2 |
| 202 | 9311205 | 202 | 937 | 25 | 2 | 2 |
| 203 | 9311206 | 226 | 1143 | 23 | 2 | 4 |
| 204 | 9311207 | 174 | 861 | 12 | 3 | 1 |
| 205 | 9311208 | 212 | 1055 | 24 | 2 | 2 |
| 206 | 9311209 | 194 | 727 | 17 | 3 | 4 |
| 207 | 9311210 | 197 | 656 | 12 | 5 | 3 |
| 208 | 9311211 | 174 | 837 | 17 | 4 | 2 |
| 209 | 9311212 | 183 | 775 | 17 | 4 | 3 |
| 210 | 9311213 | 191 | 866 | 13 | 5 | 2 |
| 211 | 9311214 | 234 | 1019 | 18 | 5 | 4 |
| 212 | 9311215 | 181 | 823 | 12 | 2 | 3 |
| 213 | 9311216 | 265 | 1203 | 29 | 2 | 3 |
| 214 | 9311217 | 267 | 1412 | 17 | 1 | 2 |
| 215 | 9311218 | 218 | 928 | 12 | 5 | 0 |
| 216 | 9311219 | 253 | 1398 | 26 | 3 | 2 |
| 217 | 9311220 | 205 | 1029 | 19 | 2 | 3 |
| 218 | 9311221 | 207 | 884 | 23 | 4 | 3 |
| 219 | 9311222 | 242 | 1437 | 35 | 2 | 1 |
| 220 | 9311223 | 193 | 894 | 24 | 3 | 1 |
| 221 | 9311224 | 209 | 1274 | 21 | 4 | 2 |
| 222 | 9311225 | 180 | 780 | 19 | 2 | 2 |
| 223 | 9311226 | 247 | 1114 | 31 | 1 | 2 |
| 224 | 9311227 | 214 | 863 | 19 | 3 | 3 |
| 225 | 9311228 | 244 | 957 | 19 | 1 | 3 |
| 226 | 9311229 | 192 | 927 | 19 | 5 | 2 |
| 227 | 9311230 | 203 | 754 | 15 | 2 | 2 |
| 228 | 9311231 | 198 | 988 | 17 | 2 | 1 |
| 229 | 9311232 | 198 | 883 | 15 | 0 | 3 |
| 230 | 9311233 | 192 | 918 | 9 | 3 | 2 |
| 231 | 9311234 | 209 | 1125 | 21 | 1 | 3 |
| 232 | 9311235 | 184 | 1150 | 13 | 2 | 1 |
| 233 | 9311236 | 220 | 1330 | 26 | 1 | 1 |
| 234 | 9311237 | 205 | 1235 | 20 | 4 | 0 |
| 235 | 9311238 | 241 | 1171 | 23 | 2 | 2 |
| 236 | 9311239 | 185 | 763 | 15 | 3 | 1 |
| 237 | 9311240 | 178 | 762 | 22 | 6 | 2 |
| 238 | 9311241 | 212 | 1131 | 31 | 1 | 3 |
| 239 | 9311242 | 168 | 712 | 6 | 2 | 1 |
| 240 | 9311243 | 190 | 936 | 11 | 2 | 1 |
| 241 | 9311244 | 206 | 987 | 13 | 3 | 2 |
| 242 | 9311245 | 202 | 1133 | 21 | 6 | 3 |
| 243 | 9311246 | 234 | 1222 | 25 | 0 | 2 |
| 244 | 9311247 | 235 | 1254 | 17 | 6 | 2 |
| 245 | 9311248 | 178 | 700 | 5 | 5 | 1 |
| 246 | 9311249 | 183 | 751 | 8 | 3 | 1 |
| 247 | 9311250 | 210 | 1251 | 21 | 4 | 2 |
| 248 | 9311251 | 189 | 921 | 19 | 1 | 2 |
| 249 | 9311252 | 200 | 924 | 17 | 2 | 2 |
| 250 | 9311253 | 266 | 1488 | 17 | 3 | 4 |
| 251 | 9311254 | 254 | 1575 | 28 | 3 | 2 |
| 252 | 9311255 | 194 | 895 | 20 | 4 | 1 |
| 253 | 9311256 | 270 | 1477 | 13 | 7 | 2 |
| 254 | 9311257 | 198 | 1056 | 14 | 8 | 1 |
| 255 | 9311258 | 247 | 1327 | 27 | 3 | 3 |
| 256 | 9311259 | 260 | 1234 | 29 | 3 | 1 |
| 257 | 9311260 | 181 | 674 | 16 | 2 | 2 |
| 258 | 9311261 | 181 | 729 | 15 | 1 | 1 |
| 259 | 9311262 | 204 | 875 | 15 | 4 | 3 |
| 260 | 9311263 | 186 | 801 | 12 | 2 | 5 |
| 261 | 9311264 | 201 | 656 | 13 | 4 | 3 |
| 262 | 9311265 | 194 | 868 | 15 | 2 | 3 |
| 263 | 9311266 | 225 | 912 | 15 | 1 | 3 |
| 264 | 9311267 | 218 | 1078 | 20 | 2 | 2 |
| 265 | 9311268 | 201 | 1066 | 11 | 3 | 0 |
| 266 | 9311269 | 191 | 1016 | 16 | 6 | 3 |
| 267 | 9311270 | 181 | 805 | 12 | 5 | 1 |
| 268 | 9311271 | 238 | 1076 | 16 | 10 | 1 |
| 269 | 9311272 | 190 | 810 | 9 | 0 | 3 |
| 270 | 9311273 | 182 | 779 | 17 | 2 | 1 |
| 271 | 9311274 | 254 | 1267 | 33 | 2 | 2 |
| 272 | 9311275 | 199 | 849 | 18 | 1 | 0 |
| 273 | 9311276 | 176 | 656 | 14 | 0 | 1 |
| 274 | 9311277 | 223 | 1257 | 32 | 2 | 4 |
| 275 | 9311278 | 216 | 1217 | 27 | 6 | 2 |
| 276 | 9311279 | 188 | 793 | 19 | 2 | 1 |
| 277 | 9311280 | 196 | 885 | 15 | 2 | 1 |
| 278 | 9311281 | 181 | 708 | 12 | 2 | 2 |
| 279 | 9311282 | 147 | 580 | 8 | 0 | 1 |
| 280 | 9311283 | 201 | 934 | 24 | 4 | 1 |
| 281 | 9311284 | 197 | 801 | 11 | 4 | 2 |
| 282 | 9311285 | 231 | 1014 | 22 | 0 | 4 |
| 283 | 9311286 | 214 | 996 | 15 | 3 | 2 |
| 284 | 9311287 | 262 | 1435 | 24 | 3 | 2 |
| 285 | 9311288 | 165 | 790 | 14 | 6 | 1 |
| 286 | 9311289 | 234 | 1302 | 10 | 5 | 2 |
| 287 | 9311290 | 191 | 1053 | 18 | 3 | 2 |
| 288 | 9311291 | 179 | 692 | 17 | 4 | 4 |
| 289 | 9311292 | 276 | 1554 | 37 | 1 | 1 |
| 290 | 9311293 | 226 | 1136 | 36 | 7 | 2 |
| 291 | 9311294 | 212 | 1060 | 13 | 2 | 2 |
| 292 | 9311295 | 186 | 539 | 8 | 4 | 4 |
| 293 | 9311296 | 213 | 917 | 22 | 1 | 3 |
| 294 | 9311297 | 200 | 1007 | 24 | 3 | 2 |
| 295 | 9311298 | 266 | 987 | 29 | 2 | 4 |
| 296 | 9311299 | 226 | 1109 | 32 | 2 | 3 |
| 297 | 9311300 | 173 | 593 | 10 | 2 | 3 |
| 298 | 9311301 | 170 | 725 | 11 | 1 | 2 |
| 299 | 9311302 | 185 | 577 | 15 | 3 | 4 |
| 300 | 9311303 | 205 | 853 | 18 | 2 | 2 |
| 301 | 9311304 | 166 | 522 | 12 | 3 | 3 |
| 302 | 9311305 | 186 | 711 | 18 | 4 | 3 |
| 303 | 9311306 | 190 | 1092 | 12 | 4 | 2 |
| 304 | 9311307 | 221 | 873 | 19 | 5 | 2 |
| 305 | 9311308 | 257 | 1193 | 26 | 5 | 4 |
| 306 | 9311309 | 189 | 726 | 16 | 1 | 3 |
| 307 | 9311310 | 230 | 905 | 32 | 4 | 4 |
| 308 | 9311311 | 201 | 751 | 14 | 8 | 1 |
| 309 | 9311312 | 200 | 830 | 18 | 1 | 2 |
| 310 | 9311313 | 206 | 883 | 18 | 3 | 3 |
| 311 | 9311314 | 210 | 1068 | 21 | 4 | 1 |
| 312 | 9311315 | 198 | 978 | 20 | 2 | 3 |
| 313 | 9311316 | 207 | 1064 | 15 | 3 | 2 |
| 314 | 9311317 | 192 | 787 | 16 | 0 | 2 |
| 315 | 9311318 | 161 | 604 | 7 | 0 | 1 |
| 316 | 9311319 | 188 | 815 | 24 | 7 | 2 |
| 317 | 9311320 | 182 | 757 | 16 | 0 | 2 |
| 318 | 9311321 | 164 | 721 | 15 | 3 | 2 |
| 319 | 9311322 | 198 | 869 | 12 | 1 | 1 |
| 320 | 9311323 | 173 | 751 | 16 | 1 | 1 |
| 321 | 9311324 | 200 | 1022 | 18 | 3 | 1 |
| 322 | 9311325 | 170 | 843 | 17 | 5 | 2 |
| 323 | 9311326 | 242 | 1144 | 25 | 6 | 1 |
| 324 | 9311327 | 235 | 1223 | 21 | 3 | 2 |
| 325 | 9311328 | 197 | 914 | 16 | 4 | 3 |
| 326 | 9311329 | 176 | 874 | 19 | 1 | 2 |
| 327 | 9311330 | 206 | 962 | 19 | 1 | 2 |
| 328 | 9311331 | 185 | 740 | 13 | 3 | 1 |
| 329 | 9311332 | 190 | 1036 | 23 | 6 | 2 |
| 330 | 9311333 | 180 | 772 | 14 | 1 | 1 |
| 331 | 9311334 | 194 | 966 | 25 | 4 | 3 |
| 332 | 9311335 | 236 | 1424 | 23 | 5 | 2 |
| 333 | 9311336 | 189 | 1117 | 9 | 4 | 3 |
| 334 | 9311337 | 187 | 782 | 13 | 10 | 0 |
| 335 | 9311338 | 205 | 874 | 23 | 0 | 3 |
| 336 | 9311339 | 260 | 1543 | 33 | 9 | 2 |
| 337 | 9311340 | 171 | 758 | 13 | 1 | 1 |
| 338 | 9311341 | 189 | 856 | 9 | 4 | 1 |
| 339 | 9311342 | 261 | 1306 | 32 | 12 | 5 |
| 340 | 9311343 | 229 | 961 | 21 | 2 | 1 |
| 341 | 9311344 | 180 | 780 | 22 | 3 | 4 |
| 342 | 9311345 | 211 | 1024 | 21 | 5 | 3 |
| 343 | 9311346 | 265 | 1532 | 29 | 1 | 2 |
| 344 | 9311347 | 232 | 1232 | 29 | 3 | 2 |
| 345 | 9311348 | 169 | 746 | 10 | 1 | 3 |
| 346 | 9311349 | 224 | 1047 | 16 | 3 | 4 |
| 347 | 9311350 | 195 | 927 | 16 | 6 | 2 |
| 348 | 9311351 | 220 | 1063 | 21 | 0 | 3 |
| 349 | 9311352 | 172 | 585 | 14 | 2 | 3 |
| 350 | 9311353 | 202 | 732 | 14 | 1 | 3 |
| 351 | 9311354 | 268 | 1337 | 38 | 1 | 4 |
| 352 | 9311355 | 217 | 916 | 19 | 1 | 3 |
| 353 | 9311356 | 182 | 764 | 11 | 4 | 2 |
| 354 | 9311357 | 184 | 760 | 15 | 4 | 1 |
| 355 | 9311358 | 215 | 1070 | 21 | 4 | 4 |
| 356 | 9311359 | 207 | 943 | 15 | 3 | 1 |
| 357 | 9311360 | 195 | 954 | 19 | 7 | 3 |
| 358 | 9311361 | 182 | 813 | 10 | 2 | 1 |
| 359 | 9311362 | 194 | 1037 | 16 | 3 | 2 |
| 360 | 9311363 | 188 | 839 | 10 | 3 | 2 |
| 361 | 9311364 | 198 | 942 | 11 | 3 | 2 |
| 362 | 9311365 | 191 | 1072 | 14 | 1 | 1 |
| 363 | 9311366 | 184 | 792 | 11 | 1 | 1 |
| 364 | 9311367 | 199 | 870 | 15 | 2 | 3 |
| 365 | 9311368 | 187 | 980 | 21 | 1 | 1 |
| 366 | 9311369 | 178 | 784 | 11 | 5 | 1 |
| 367 | 9311370 | 205 | 824 | 12 | 4 | 2 |
| 368 | 9311371 | 217 | 895 | 12 | 2 | 1 |
| 369 | 9311372 | 171 | 638 | 13 | 5 | 3 |
| 370 | 9311373 | 174 | 800 | 15 | 0 | 1 |
| 371 | 9311374 | 209 | 889 | 17 | 1 | 2 |
| 372 | 9311375 | 210 | 1016 | 16 | 5 | 0 |
| 373 | 9311376 | 186 | 763 | 14 | 3 | 1 |
| 374 | 9311377 | 227 | 1246 | 24 | 3 | 2 |
| 375 | 9311378 | 186 | 790 | 18 | 3 | 3 |
| 376 | 9311379 | 183 | 696 | 10 | 3 | 1 |
| 377 | 9311380 | 244 | 976 | 22 | 1 | 2 |
| 378 | 9311381 | 153 | 492 | 11 | 6 | 1 |
| 379 | 9311382 | 201 | 896 | 17 | 2 | 2 |
| 380 | 9311383 | 219 | 889 | 24 | 3 | 5 |
| 381 | 9311384 | 177 | 860 | 11 | 2 | 2 |
| 382 | 9311385 | 194 | 599 | 5 | 1 | 3 |
| 383 | 9311386 | 211 | 856 | 15 | 4 | 3 |
| 384 | 9311387 | 257 | 1335 | 38 | 3 | 4 |
| 385 | 9311388 | 265 | 1235 | 19 | 2 | 2 |
| 386 | 9311389 | 222 | 1224 | 21 | 1 | 2 |
| 387 | 9311390 | 228 | 1086 | 18 | 2 | 2 |
| 388 | 9311391 | 207 | 1005 | 26 | 2 | 4 |
| 389 | 9311392 | 217 | 840 | 17 | 2 | 1 |
| 390 | 9311393 | 177 | 732 | 10 | 3 | 2 |
| 391 | 9311394 | 230 | 1020 | 13 | 2 | 0 |
| 392 | 9311395 | 208 | 1084 | 24 | 1 | 2 |
| 393 | 9311396 | 261 | 1497 | 30 | 1 | 1 |
| 394 | 9311397 | 231 | 1375 | 38 | 2 | 3 |
| 395 | 9311398 | 248 | 1474 | 31 | 7 | 3 |
| 396 | 9311399 | 198 | 1017 | 19 | 2 | 2 |
| 397 | 9311400 | 227 | 851 | 18 | 3 | 2 |
| 398 | 9311401 | 248 | 1040 | 18 | 1 | 3 |
| 399 | 9311402 | 238 | 1232 | 30 | 4 | 3 |
| 400 | 9311403 | 203 | 862 | 19 | 2 | 2 |
| 401 | 9311404 | 189 | 715 | 15 | 1 | 2 |
| 402 | 9311405 | 188 | 708 | 16 | 2 | 3 |
| 403 | 9311406 | 184 | 804 | 17 | 1 | 2 |
| 404 | 9311407 | 254 | 881 | 23 | 4 | 1 |
| 405 | 9311408 | 238 | 1044 | 30 | 4 | 2 |
| 406 | 9311409 | 229 | 1203 | 25 | 2 | 3 |
| 407 | 9311410 | 266 | 1342 | 22 | 1 | 2 |
| 408 | 9311411 | 186 | 912 | 20 | 3 | 2 |
| 409 | 9311412 | 214 | 1093 | 26 | 2 | 2 |
| 410 | 9311413 | 181 | 664 | 12 | 5 | 1 |
| 411 | 9311414 | 191 | 1031 | 27 | 2 | 2 |
| 412 | 9311415 | 230 | 1111 | 30 | 2 | 3 |
| 413 | 9311416 | 217 | 1044 | 31 | 3 | 1 |
| 414 | 9311417 | 207 | 992 | 26 | 3 | 1 |
| 415 | 9311418 | 183 | 810 | 24 | 3 | 2 |
| 416 | 9311419 | 220 | 1035 | 22 | 1 | 2 |
| 417 | 9311420 | 188 | 753 | 21 | 4 | 1 |
| 418 | 9311421 | 276 | 1724 | 33 | 9 | 2 |
| 419 | 9311422 | 228 | 1247 | 26 | 2 | 1 |
| 420 | 9311423 | 200 | 852 | 13 | 0 | 1 |
| 421 | 9311424 | 191 | 1078 | 17 | 4 | 1 |
| 422 | 9311425 | 170 | 833 | 14 | 3 | 3 |
| 423 | 9311426 | 214 | 760 | 17 | 3 | 4 |
| 424 | 9311427 | 195 | 1029 | 22 | 3 | 1 |
| 425 | 9311428 | 187 | 844 | 11 | 4 | 1 |
| 426 | 9311429 | 206 | 826 | 17 | 4 | 4 |
| 427 | 9311430 | 239 | 1230 | 28 | 4 | 1 |
| 428 | 9311431 | 218 | 995 | 20 | 7 | 4 |
| 429 | 9311432 | 189 | 1076 | 10 | 3 | 0 |
| 430 | 9311433 | 231 | 1337 | 25 | 2 | 2 |
| 431 | 9311434 | 201 | 876 | 15 | 7 | 2 |
| 432 | 9311435 | 204 | 897 | 26 | 2 | 3 |
| 433 | 9311436 | 192 | 815 | 17 | 1 | 3 |
| 434 | 9311437 | 210 | 953 | 24 | 1 | 2 |
| 435 | 9311438 | 231 | 923 | 23 | 6 | 4 |
| 436 | 9311439 | 245 | 1556 | 21 | 2 | 2 |
| 437 | 9311440 | 177 | 723 | 14 | 3 | 3 |
| 438 | 9311441 | 176 | 676 | 15 | 0 | 3 |
| 439 | 9311442 | 193 | 1039 | 19 | 0 | 0 |
| 440 | 9311443 | 176 | 730 | 15 | 6 | 1 |
| 441 | 9311444 | 185 | 812 | 18 | 1 | 3 |
| 442 | 9311445 | 212 | 1024 | 17 | 6 | 2 |
| 443 | 9311446 | 233 | 1006 | 22 | 4 | 3 |
| 444 | 9311447 | 169 | 749 | 10 | 2 | 2 |
| 445 | 9311448 | 192 | 657 | 12 | 0 | 2 |
| 446 | 9311449 | 195 | 1073 | 17 | 3 | 1 |
| 447 | 9311450 | 214 | 834 | 16 | 0 | 2 |
| 448 | 9311451 | 166 | 778 | 17 | 4 | 1 |
| 449 | 9311452 | 188 | 893 | 12 | 5 | 1 |
| 450 | 9311453 | 198 | 983 | 14 | 4 | 2 |
| 451 | 9311454 | 186 | 881 | 16 | 5 | 1 |
| 452 | 9311455 | 197 | 920 | 26 | 1 | 4 |
| 453 | 9311456 | 175 | 881 | 21 | 0 | 3 |
| 454 | 9311457 | 198 | 1017 | 23 | 3 | 2 |
| 455 | 9311458 | 177 | 738 | 12 | 4 | 1 |
| 456 | 9311459 | 172 | 600 | 17 | 1 | 1 |
| 457 | 9311460 | 241 | 1304 | 27 | 3 | 2 |
| 458 | 9311461 | 232 | 1040 | 21 | 2 | 2 |
| 459 | 9311462 | 198 | 879 | 16 | 2 | 4 |
| 460 | 9311463 | 204 | 884 | 22 | 2 | 1 |
| 461 | 9311464 | 221 | 1227 | 24 | 3 | 3 |
| 462 | 9311465 | 221 | 931 | 21 | 5 | 4 |
| 463 | 9311466 | 191 | 863 | 13 | 5 | 3 |
| 464 | 9311467 | 238 | 1271 | 25 | 3 | 2 |
| 465 | 9311468 | 211 | 767 | 15 | 3 | 2 |
| 466 | 9311469 | 268 | 1300 | 22 | 0 | 3 |
| 467 | 9311470 | 237 | 1338 | 19 | 5 | 3 |
| 468 | 9311471 | 176 | 849 | 8 | 1 | 1 |
| 469 | 9311472 | 192 | 844 | 12 | 1 | 3 |
| 470 | 9311473 | 192 | 939 | 16 | 2 | 3 |
| 471 | 9311474 | 201 | 831 | 7 | 3 | 2 |
| 472 | 9311475 | 200 | 812 | 12 | 2 | 2 |
| 473 | 9311476 | 184 | 712 | 8 | 5 | 2 |
| 474 | 9311477 | 156 | 538 | 13 | 5 | 3 |
| 475 | 9311478 | 200 | 691 | 19 | 4 | 1 |
| 476 | 9311479 | 256 | 1294 | 33 | 2 | 3 |
| 477 | 9311480 | 188 | 815 | 20 | 2 | 2 |
| 478 | 9311481 | 209 | 994 | 21 | 3 | 4 |
| 479 | 9311482 | 203 | 837 | 14 | 3 | 2 |
| 480 | 9311483 | 162 | 618 | 12 | 2 | 3 |
| 481 | 9311484 | 172 | 755 | 14 | 3 | 2 |
| 482 | 9311485 | 231 | 1085 | 29 | 3 | 3 |
| 483 | 9311486 | 180 | 920 | 15 | 2 | 2 |
| 484 | 9311487 | 185 | 747 | 12 | 2 | 2 |
| 485 | 9311488 | 205 | 989 | 17 | 1 | 3 |
| 486 | 9311489 | 231 | 1561 | 31 | 2 | 2 |
| 487 | 9311490 | 262 | 1283 | 30 | 4 | 2 |
| 488 | 9311491 | 196 | 813 | 12 | 1 | 2 |
| 489 | 9311492 | 189 | 888 | 17 | 0 | 2 |
| 490 | 9311493 | 208 | 706 | 11 | 1 | 3 |
| 491 | 9311494 | 242 | 1089 | 11 | 8 | 2 |
| 492 | 9311495 | 195 | 902 | 19 | 1 | 1 |
| 493 | 9311496 | 180 | 737 | 12 | 0 | 2 |
| 494 | 9311497 | 219 | 1174 | 22 | 2 | 2 |
| 495 | 9311498 | 174 | 857 | 17 | 0 | 1 |
| 496 | 9311499 | 204 | 892 | 28 | 3 | 5 |
| 497 | 9311500 | 160 | 523 | 8 | 3 | 2 |
| 498 | 9311501 | 269 | 1155 | 20 | 2 | 1 |
| 499 | 9311502 | 206 | 971 | 14 | 3 | 3 |
| 500 | 9311503 | 194 | 856 | 15 | 2 | 3 |
| 501 | 9311504 | 231 | 1116 | 24 | 1 | 3 |
| 502 | 9311505 | 182 | 923 | 27 | 3 | 1 |
| 503 | 9311506 | 219 | 918 | 17 | 6 | 1 |
| 504 | 9311507 | 160 | 675 | 8 | 2 | 2 |
| 505 | 9311508 | 214 | 1078 | 15 | 8 | 3 |
| 506 | 9311509 | 198 | 965 | 18 | 1 | 1 |
| 507 | 9311510 | 192 | 961 | 19 | 4 | 1 |
| 508 | 9311511 | 190 | 652 | 10 | 2 | 3 |
| 509 | 9311512 | 224 | 1006 | 33 | 0 | 3 |
| 510 | 9311513 | 188 | 796 | 8 | 0 | 2 |
| 511 | 9311514 | 181 | 691 | 11 | 1 | 1 |
| 512 | 9311515 | 179 | 866 | 10 | 3 | 2 |
| 513 | 9311516 | 233 | 1327 | 19 | 2 | 1 |
| 514 | 9311517 | 252 | 1456 | 19 | 7 | 3 |
| 515 | 9311518 | 200 | 877 | 15 | 6 | 1 |
| 516 | 9311519 | 283 | 1630 | 24 | 7 | 3 |
| 517 | 9311520 | 182 | 885 | 16 | 3 | 2 |
| 518 | 9311521 | 223 | 1244 | 14 | 1 | 1 |
| 519 | 9311522 | 171 | 723 | 8 | 5 | 2 |
| 520 | 9311523 | 247 | 1322 | 18 | 1 | 4 |
| 521 | 9311524 | 275 | 1472 | 29 | 2 | 2 |
| 522 | 9311525 | 166 | 783 | 18 | 3 | 1 |
| 523 | 9311526 | 227 | 968 | 21 | 8 | 4 |
| 524 | 9311527 | 222 | 938 | 19 | 0 | 2 |
| 525 | 9311528 | 204 | 933 | 18 | 5 | 2 |
| 526 | 9311529 | 231 | 1111 | 19 | 5 | 3 |
| 527 | 9311530 | 203 | 955 | 29 | 1 | 3 |
| 528 | 9311531 | 222 | 1006 | 18 | 4 | 3 |
| 529 | 9311532 | 214 | 1106 | 26 | 4 | 1 |
| 530 | 9311533 | 176 | 603 | 13 | 2 | 2 |
| 531 | 9311534 | 182 | 643 | 8 | 3 | 1 |
| 532 | 9311535 | 193 | 1000 | 17 | 2 | 3 |
| 533 | 9311536 | 198 | 810 | 15 | 1 | 1 |
| 534 | 9311537 | 215 | 988 | 15 | 6 | 1 |
| 535 | 9311538 | 198 | 826 | 12 | 2 | 2 |
| 536 | 9311539 | 197 | 957 | 7 | 1 | 4 |
| 537 | 9311540 | 175 | 780 | 24 | 5 | 0 |
| 538 | 9311541 | 197 | 1105 | 17 | 6 | 2 |
| 539 | 9311542 | 255 | 1235 | 21 | 6 | 2 |
| 540 | 9311543 | 190 | 918 | 17 | 5 | 2 |
| 541 | 9311544 | 167 | 595 | 19 | 2 | 5 |
| 542 | 9311545 | 183 | 838 | 9 | 5 | 1 |
| 543 | 9311546 | 223 | 1022 | 30 | 5 | 1 |
| 544 | 9311547 | 210 | 919 | 17 | 0 | 2 |
| 545 | 9311548 | 223 | 1235 | 15 | 7 | 2 |
| 546 | 9311549 | 232 | 1198 | 19 | 8 | 2 |
| 547 | 9311550 | 217 | 1064 | 29 | 1 | 2 |
| 548 | 9311551 | 183 | 470 | 10 | 2 | 3 |
| 549 | 9311552 | 179 | 814 | 13 | 2 | 2 |
| 550 | 9311553 | 185 | 911 | 23 | 2 | 3 |
| 551 | 9311554 | 214 | 984 | 21 | 1 | 2 |
| 552 | 9311555 | 230 | 791 | 24 | 4 | 3 |
| 553 | 9311556 | 181 | 954 | 13 | 4 | 2 |
| 554 | 9311557 | 243 | 1144 | 37 | 6 | 4 |
| 555 | 9311558 | 198 | 960 | 14 | 1 | 2 |
| 556 | 9311559 | 190 | 857 | 23 | 3 | 3 |
| 557 | 9311560 | 253 | 1397 | 12 | 4 | 3 |
| 558 | 9311561 | 230 | 1128 | 14 | 2 | 1 |
| 559 | 9311562 | 215 | 1015 | 22 | 3 | 2 |
| 560 | 9311563 | 293 | 1578 | 25 | 9 | 3 |
| 561 | 9311564 | 214 | 1175 | 14 | 2 | 2 |
| 562 | 9311565 | 279 | 1461 | 23 | 3 | 2 |
| 563 | 9311566 | 235 | 1000 | 26 | 3 | 3 |
| 564 | 9311567 | 220 | 1072 | 32 | 0 | 3 |
| 565 | 9311568 | 244 | 1160 | 20 | 3 | 2 |
| 566 | 9311569 | 223 | 1134 | 22 | 1 | 0 |
| 567 | 9311570 | 191 | 732 | 17 | 2 | 2 |
| 568 | 9311571 | 180 | 624 | 12 | 1 | 3 |
| 569 | 9311572 | 260 | 1401 | 21 | 9 | 1 |
| 570 | 9311573 | 192 | 766 | 17 | 0 | 3 |
| 571 | 9311574 | 220 | 954 | 15 | 4 | 3 |
| 572 | 9311575 | 278 | 1448 | 36 | 8 | 3 |
| 573 | 9311576 | 272 | 1457 | 32 | 3 | 2 |
| 574 | 9311577 | 262 | 1514 | 34 | 0 | 2 |
| 575 | 9311578 | 187 | 808 | 15 | 8 | 2 |
| 576 | 9311579 | 219 | 850 | 17 | 3 | 1 |
| 577 | 9311580 | 178 | 739 | 14 | 0 | 1 |
| 578 | 9311581 | 194 | 1068 | 19 | 1 | 1 |
| 579 | 9311582 | 278 | 1627 | 35 | 3 | 2 |
| 580 | 9311583 | 215 | 935 | 22 | 0 | 2 |
| 581 | 9311584 | 180 | 839 | 13 | 1 | 1 |
| 582 | 9311585 | 184 | 806 | 19 | 5 | 4 |
| 583 | 9311586 | 204 | 950 | 24 | 1 | 3 |
| 584 | 9311587 | 209 | 1081 | 34 | 3 | 3 |
| 585 | 9311588 | 172 | 853 | 14 | 2 | 0 |
| 586 | 9311589 | 211 | 1050 | 13 | 1 | 2 |
| 587 | 9311590 | 239 | 1076 | 15 | 4 | 3 |
| 588 | 9311591 | 212 | 1155 | 26 | 10 | 0 |
| 589 | 9311592 | 209 | 1047 | 16 | 3 | 2 |
| 590 | 9311593 | 178 | 866 | 21 | 9 | 3 |
| 591 | 9311594 | 191 | 1036 | 19 | 4 | 2 |
| 592 | 9311595 | 206 | 1023 | 16 | 6 | 1 |
| 593 | 9311596 | 172 | 764 | 12 | 6 | 1 |
| 594 | 9311597 | 204 | 1045 | 26 | 4 | 3 |
| 595 | 9311598 | 208 | 992 | 9 | 3 | 0 |
| 596 | 9311599 | 199 | 1095 | 33 | 2 | 5 |
| 597 | 9311600 | 175 | 939 | 13 | 1 | 0 |
| 598 | 9311601 | 189 | 1051 | 22 | 3 | 2 |
| 599 | 9311602 | 261 | 1452 | 34 | 5 | 1 |
| 600 | 9311603 | 196 | 844 | 20 | 4 | 2 |
| 601 | 9311604 | 253 | 1721 | 30 | 4 | 3 |
| 602 | 9311605 | 209 | 916 | 12 | 2 | 1 |
| 603 | 9311606 | 228 | 1345 | 21 | 2 | 2 |
| 604 | 9311607 | 212 | 1378 | 14 | 6 | 0 |
| 605 | 9311608 | 223 | 1311 | 25 | 3 | 2 |
| 606 | 9311609 | 225 | 1258 | 25 | 3 | 1 |
| 607 | 9311610 | 227 | 1504 | 36 | 3 | 1 |
| 608 | 9311611 | 216 | 1006 | 22 | 3 | 4 |
| 609 | 9311612 | 199 | 875 | 9 | 2 | 1 |
| 610 | 9311613 | 204 | 916 | 13 | 1 | 2 |
| 611 | 9311614 | 179 | 857 | 10 | 0 | 4 |
| 612 | 9311615 | 223 | 999 | 20 | 0 | 4 |
| 613 | 9311616 | 188 | 785 | 11 | 3 | 3 |
| 614 | 9311617 | 233 | 1240 | 22 | 0 | 3 |
| 615 | 9311618 | 181 | 853 | 14 | 1 | 1 |
| 616 | 9311619 | 178 | 789 | 21 | 4 | 3 |
| 617 | 9311620 | 214 | 1254 | 21 | 3 | 1 |
| 618 | 9311621 | 192 | 838 | 17 | 3 | 4 |
| 619 | 9311622 | 196 | 1208 | 19 | 9 | 3 |
| 620 | 9311623 | 178 | 854 | 11 | 2 | 3 |
| 621 | 9311624 | 198 | 1057 | 15 | 0 | 1 |
| 622 | 9311625 | 228 | 1191 | 27 | 2 | 2 |
| 623 | 9311626 | 214 | 1040 | 25 | 3 | 3 |
| 624 | 9311627 | 242 | 1153 | 36 | 5 | 3 |
| 625 | 9311628 | 195 | 807 | 9 | 1 | 3 |
| 626 | 9311629 | 201 | 852 | 9 | 3 | 0 |
| 627 | 9311630 | 239 | 1261 | 16 | 4 | 4 |
| 628 | 9311631 | 123 | 327 | 9 | 1 | 1 |
| 629 | 9311632 | 212 | 1186 | 25 | 0 | 2 |
| 630 | 9311633 | 192 | 870 | 16 | 4 | 2 |
| 631 | 9311634 | 191 | 980 | 20 | 5 | 1 |
| 632 | 9311635 | 181 | 876 | 16 | 2 | 1 |
| 633 | 9311636 | 180 | 726 | 22 | 5 | 4 |
| 634 | 9311637 | 199 | 728 | 20 | 2 | 2 |
| 635 | 9311638 | 182 | 580 | 15 | 2 | 3 |
| 636 | 9311639 | 243 | 1313 | 24 | 5 | 2 |
| 637 | 9311640 | 232 | 1344 | 22 | 4 | 1 |
| 638 | 9311641 | 246 | 1143 | 20 | 2 | 3 |
| 639 | 9311642 | 197 | 854 | 22 | 4 | 4 |
| 640 | 9311643 | 256 | 1465 | 22 | 2 | 3 |
| 641 | 9311644 | 214 | 1170 | 24 | 1 | 1 |
| 642 | 9311645 | 188 | 892 | 14 | 2 | 3 |
| 643 | 9311646 | 204 | 650 | 12 | 13 | 3 |
| 644 | 9311647 | 208 | 645 | 12 | 1 | 3 |
| 645 | 9311648 | 182 | 774 | 20 | 1 | 3 |
| 646 | 9311649 | 201 | 1040 | 22 | 3 | 3 |
| 647 | 9311650 | 179 | 812 | 21 | 1 | 3 |
| 648 | 9311651 | 199 | 997 | 12 | 7 | 1 |
| 649 | 9311652 | 176 | 758 | 15 | 3 | 0 |
| 650 | 9311653 | 181 | 782 | 21 | 0 | 2 |
| 651 | 9311654 | 204 | 931 | 12 | 2 | 2 |
| 652 | 9311655 | 204 | 804 | 23 | 1 | 2 |
| 653 | 9311656 | 195 | 902 | 18 | 2 | 3 |
| 654 | 9311657 | 275 | 1319 | 35 | 1 | 2 |
| 655 | 9311658 | 164 | 638 | 13 | 0 | 4 |
| 656 | 9311659 | 185 | 937 | 21 | 3 | 2 |
| 657 | 9311660 | 226 | 1041 | 20 | 3 | 1 |
| 658 | 9311661 | 184 | 711 | 20 | 0 | 3 |
| 659 | 9311662 | 210 | 947 | 15 | 4 | 1 |
| 660 | 9311663 | 227 | 1112 | 20 | 1 | 3 |
| 661 | 9311664 | 186 | 892 | 16 | 1 | 3 |
| 662 | 9311665 | 225 | 1160 | 25 | 2 | 3 |
| 663 | 9311666 | 219 | 1239 | 28 | 0 | 2 |
| 664 | 9311667 | 185 | 739 | 15 | 4 | 3 |
| 665 | 9311668 | 275 | 1553 | 42 | 3 | 4 |
| 666 | 9311669 | 221 | 955 | 23 | 4 | 3 |
| 667 | 9311670 | 158 | 600 | 14 | 0 | 1 |
| 668 | 9311671 | 187 | 867 | 19 | 4 | 3 |
| 669 | 9311672 | 187 | 961 | 12 | 1 | 3 |
| 670 | 9311673 | 238 | 1093 | 18 | 2 | 4 |
| 671 | 9311674 | 163 | 681 | 12 | 3 | 1 |
| 672 | 9311675 | 187 | 946 | 14 | 0 | 2 |
| 673 | 9311676 | 181 | 927 | 19 | 0 | 1 |
| 674 | 9311677 | 186 | 810 | 10 | 3 | 2 |
| 675 | 9311678 | 225 | 1077 | 25 | 5 | 3 |
| 676 | 9311679 | 232 | 1191 | 28 | 3 | 0 |
| 677 | 9311680 | 191 | 1120 | 24 | 5 | 2 |
| 678 | 9311681 | 162 | 752 | 8 | 3 | 0 |
| 679 | 9311682 | 203 | 851 | 12 | 1 | 0 |
| 680 | 9311683 | 190 | 949 | 16 | 3 | 1 |
| 681 | 9311684 | 165 | 684 | 12 | 6 | 2 |
| 682 | 9311685 | 207 | 905 | 10 | 3 | 2 |
| 683 | 9311686 | 219 | 1462 | 9 | 2 | 1 |
| 684 | 9311687 | 205 | 909 | 20 | 4 | 3 |
| 685 | 9311688 | 186 | 817 | 12 | 3 | 2 |
| 686 | 9311689 | 191 | 899 | 12 | 2 | 1 |
| 687 | 9311690 | 236 | 1614 | 16 | 2 | 2 |
| 688 | 9311691 | 177 | 754 | 22 | 4 | 2 |
| 689 | 9311692 | 259 | 1624 | 30 | 6 | 2 |
| 690 | 9311693 | 222 | 1016 | 19 | 3 | 3 |
| 691 | 9311694 | 164 | 885 | 10 | 4 | 2 |
| 692 | 9311695 | 179 | 757 | 13 | 3 | 2 |
| 693 | 9311696 | 217 | 1041 | 27 | 2 | 2 |
| 694 | 9311697 | 188 | 915 | 17 | 6 | 3 |
| 695 | 9311698 | 205 | 1037 | 7 | 1 | 2 |
| 696 | 9311699 | 193 | 752 | 14 | 0 | 4 |
| 697 | 9311700 | 217 | 946 | 16 | 1 | 1 |
| 698 | 9311701 | 195 | 720 | 15 | 0 | 4 |
| 699 | 9311702 | 188 | 980 | 11 | 1 | 3 |
| 700 | 9311703 | 189 | 692 | 20 | 2 | 2 |
| 701 | 9311704 | 179 | 809 | 14 | 0 | 2 |
| 702 | 9311705 | 207 | 1120 | 14 | 3 | 2 |
| 703 | 9311706 | 180 | 603 | 7 | 3 | 1 |
| 704 | 9311707 | 200 | 958 | 12 | 3 | 1 |
| 705 | 9311708 | 178 | 989 | 17 | 1 | 1 |
| 706 | 9311709 | 212 | 1080 | 20 | 5 | 1 |
| 707 | 9311710 | 220 | 950 | 18 | 5 | 3 |
| 708 | 9311711 | 250 | 1057 | 34 | 1 | 4 |
| 709 | 9311712 | 223 | 986 | 21 | 5 | 3 |
| 710 | 9311713 | 263 | 1337 | 23 | 8 | 3 |
| 711 | 9311714 | 166 | 689 | 11 | 4 | 1 |
| 712 | 9311715 | 195 | 887 | 13 | 5 | 4 |
| 713 | 9311716 | 181 | 726 | 15 | 0 | 2 |
| 714 | 9311717 | 187 | 914 | 21 | 3 | 1 |
| 715 | 9311718 | 227 | 1106 | 25 | 4 | 1 |
| 716 | 9311719 | 229 | 896 | 29 | 2 | 5 |
| 717 | 9311720 | 218 | 810 | 28 | 3 | 5 |
| 718 | 9311721 | 181 | 775 | 17 | 3 | 1 |
| 719 | 9311722 | 185 | 1038 | 19 | 3 | 1 |
| 720 | 9311723 | 168 | 791 | 14 | 1 | 1 |
| 721 | 9311724 | 155 | 535 | 5 | 5 | 3 |
| 722 | 9311725 | 195 | 582 | 8 | 2 | 3 |
| 723 | 9311726 | 202 | 1041 | 20 | 3 | 3 |
| 724 | 9311727 | 197 | 925 | 7 | 2 | 3 |
| 725 | 9311728 | 182 | 619 | 12 | 5 | 2 |
| 726 | 9311729 | 193 | 844 | 13 | 3 | 2 |
| 727 | 9311730 | 224 | 1038 | 26 | 4 | 3 |
| 728 | 9311731 | 226 | 890 | 17 | 0 | 4 |
| 729 | 9311732 | 187 | 673 | 15 | 1 | 0 |
| 730 | 9311733 | 205 | 1194 | 24 | 4 | 1 |
| 731 | 9311734 | 166 | 680 | 15 | 9 | 3 |
| 732 | 9311735 | 230 | 1122 | 21 | 2 | 2 |
| 733 | 9311736 | 175 | 795 | 20 | 1 | 3 |
| 734 | 9311737 | 218 | 908 | 8 | 5 | 1 |
| 735 | 9311738 | 239 | 1145 | 29 | 2 | 3 |
| 736 | 9311739 | 222 | 743 | 24 | 0 | 3 |
| 737 | 9311740 | 197 | 822 | 10 | 1 | 2 |
| 738 | 9311741 | 181 | 876 | 12 | 1 | 2 |
| 739 | 9311742 | 272 | 1583 | 31 | 5 | 1 |
| 740 | 9311743 | 207 | 945 | 24 | 2 | 1 |
| 741 | 9311744 | 175 | 623 | 15 | 2 | 1 |
| 742 | 9311745 | 176 | 960 | 22 | 8 | 3 |
| 743 | 9311746 | 217 | 1017 | 22 | 1 | 1 |
| 744 | 9311747 | 198 | 1254 | 23 | 2 | 1 |
| 745 | 9311748 | 222 | 1226 | 14 | 1 | 3 |
| 746 | 9311749 | 187 | 793 | 14 | 1 | 3 |
| 747 | 9311750 | 222 | 1337 | 25 | 3 | 2 |
| 748 | 9311751 | 197 | 864 | 21 | 1 | 2 |
| 749 | 9311752 | 249 | 1705 | 21 | 8 | 0 |
| 750 | 9311753 | 233 | 1260 | 25 | 3 | 1 |
| 751 | 9311754 | 178 | 671 | 16 | 0 | 3 |
| 752 | 9311755 | 237 | 1031 | 32 | 6 | 2 |
| 753 | 9311756 | 192 | 814 | 18 | 1 | 2 |
| 754 | 9311757 | 225 | 974 | 25 | 0 | 3 |
| 755 | 9311758 | 230 | 1142 | 23 | 1 | 2 |
| 756 | 9311759 | 210 | 1039 | 14 | 6 | 1 |
| 757 | 9311760 | 279 | 1663 | 42 | 1 | 2 |
| 758 | 9311761 | 244 | 1149 | 24 | 1 | 2 |
| 759 | 9311762 | 194 | 795 | 13 | 1 | 3 |
| 760 | 9311763 | 163 | 706 | 15 | 5 | 2 |
| 761 | 9311764 | 211 | 968 | 25 | 5 | 2 |
| 762 | 9311765 | 222 | 761 | 12 | 5 | 1 |
| 763 | 9311766 | 197 | 903 | 16 | 3 | 1 |
| 764 | 9311767 | 207 | 1169 | 29 | 3 | 1 |
| 765 | 9311768 | 226 | 1203 | 38 | 3 | 2 |
| 766 | 9311769 | 160 | 592 | 14 | 2 | 2 |
| 767 | 9311770 | 267 | 1275 | 23 | 7 | 3 |
| 768 | 9311771 | 266 | 1586 | 27 | 4 | 2 |
| 769 | 9311772 | 274 | 1505 | 26 | 3 | 0 |
| 770 | 9311773 | 239 | 1212 | 28 | 5 | 4 |
| 771 | 9311774 | 187 | 685 | 13 | 6 | 5 |
| 772 | 9311775 | 214 | 1078 | 18 | 0 | 3 |
| 773 | 9311776 | 263 | 1539 | 36 | 2 | 1 |
| 774 | 9311777 | 244 | 1332 | 24 | 0 | 2 |
| 775 | 9311778 | 202 | 765 | 17 | 4 | 3 |
| 776 | 9311779 | 204 | 903 | 14 | 6 | 3 |
| 777 | 9311780 | 203 | 1075 | 14 | 1 | 2 |
| 778 | 9311781 | 199 | 820 | 26 | 0 | 3 |
| 779 | 9311782 | 208 | 1147 | 10 | 6 | 2 |
| 780 | 9311783 | 218 | 1098 | 29 | 3 | 2 |
| 781 | 9311784 | 229 | 1150 | 15 | 6 | 3 |
| 782 | 9311785 | 164 | 676 | 8 | 2 | 3 |
| 783 | 9311786 | 232 | 1387 | 28 | 5 | 3 |
| 784 | 9311787 | 177 | 884 | 25 | 1 | 3 |
| 785 | 9311788 | 190 | 791 | 18 | 0 | 1 |
| 786 | 9311789 | 227 | 922 | 13 | 6 | 4 |
| 787 | 9311790 | 219 | 1081 | 25 | 3 | 3 |
| 788 | 9311791 | 220 | 985 | 16 | 4 | 2 |
| 789 | 9311792 | 188 | 686 | 18 | 3 | 2 |
| 790 | 9311793 | 199 | 899 | 16 | 3 | 2 |
| 791 | 9311794 | 195 | 715 | 11 | 0 | 2 |
| 792 | 9311795 | 291 | 1460 | 33 | 7 | 3 |
| 793 | 9311796 | 170 | 607 | 11 | 3 | 2 |
| 794 | 9311797 | 189 | 921 | 12 | 3 | 3 |
| 795 | 9311798 | 229 | 1052 | 19 | 0 | 2 |
| 796 | 9311799 | 216 | 919 | 18 | 2 | 3 |
| 797 | 9311800 | 199 | 1016 | 13 | 3 | 3 |
| 798 | 9311801 | 189 | 604 | 13 | 8 | 4 |
| 799 | 9311802 | 172 | 729 | 13 | 5 | 2 |
| 800 | 9311803 | 212 | 1030 | 12 | 3 | 1 |
| 801 | 9311804 | 191 | 909 | 14 | 3 | 2 |
| 802 | 9311805 | 175 | 684 | 11 | 2 | 2 |
| 803 | 9311806 | 203 | 1043 | 23 | 3 | 2 |
| 804 | 9311807 | 313 | 1475 | 41 | 6 | 1 |
| 805 | 9311808 | 230 | 925 | 22 | 2 | 3 |
| 806 | 9311809 | 225 | 1163 | 24 | 1 | 2 |
| 807 | 9311810 | 249 | 1145 | 28 | 6 | 4 |
| 808 | 9311811 | 262 | 1214 | 22 | 4 | 3 |
| 809 | 9311812 | 235 | 1019 | 18 | 7 | 2 |
| 810 | 9311813 | 186 | 782 | 12 | 3 | 1 |
| 811 | 9311814 | 235 | 953 | 20 | 1 | 1 |
| 812 | 9311815 | 187 | 953 | 27 | 3 | 2 |
| 813 | 9311816 | 162 | 647 | 8 | 5 | 2 |
| 814 | 9311817 | 205 | 1137 | 21 | 1 | 2 |
| 815 | 9311818 | 198 | 852 | 14 | 2 | 2 |
| 816 | 9311819 | 249 | 1275 | 25 | 6 | 3 |
| 817 | 9311820 | 206 | 882 | 19 | 1 | 1 |
| 818 | 9311821 | 193 | 985 | 19 | 3 | 2 |
| 819 | 9311822 | 227 | 1012 | 31 | 6 | 3 |
| 820 | 9311823 | 221 | 1073 | 14 | 7 | 1 |
| 821 | 9311824 | 225 | 924 | 17 | 6 | 5 |
| 822 | 9311825 | 174 | 826 | 19 | 2 | 3 |
| 823 | 9311826 | 213 | 973 | 24 | 3 | 3 |
| 824 | 9311827 | 230 | 1082 | 21 | 4 | 3 |
| 825 | 9311828 | 186 | 792 | 12 | 5 | 3 |
| 826 | 9311829 | 200 | 673 | 21 | 2 | 4 |
| 827 | 9311830 | 215 | 1227 | 19 | 7 | 1 |
| 828 | 9311831 | 260 | 1444 | 31 | 6 | 1 |
| 829 | 9311832 | 199 | 897 | 21 | 1 | 2 |
| 830 | 9311833 | 197 | 840 | 24 | 3 | 1 |
| 831 | 9311834 | 212 | 1085 | 15 | 0 | 2 |
| 832 | 9311835 | 176 | 667 | 15 | 1 | 3 |
| 833 | 9311836 | 188 | 770 | 9 | 3 | 2 |
| 834 | 9311837 | 215 | 1005 | 22 | 2 | 2 |
| 835 | 9311838 | 251 | 1703 | 40 | 5 | 2 |
| 836 | 9311839 | 205 | 1110 | 23 | 9 | 2 |
| 837 | 9311840 | 235 | 1210 | 28 | 1 | 3 |
| 838 | 9311841 | 230 | 1307 | 25 | 7 | 3 |
| 839 | 9311842 | 187 | 802 | 24 | 3 | 1 |
| 840 | 9311843 | 189 | 714 | 15 | 3 | 2 |
| 841 | 9311844 | 193 | 688 | 15 | 0 | 1 |
| 842 | 9311845 | 209 | 1033 | 24 | 1 | 2 |
| 843 | 9311846 | 166 | 868 | 22 | 0 | 3 |
| 844 | 9311847 | 174 | 675 | 17 | 3 | 2 |
| 845 | 9311848 | 190 | 692 | 22 | 0 | 1 |
| 846 | 9311849 | 197 | 974 | 22 | 1 | 2 |
| 847 | 9311850 | 197 | 958 | 13 | 5 | 0 |
| 848 | 9311851 | 226 | 1247 | 28 | 5 | 2 |
| 849 | 9311852 | 194 | 888 | 16 | 7 | 2 |
| 850 | 9311853 | 205 | 750 | 11 | 3 | 1 |
| 851 | 9311854 | 212 | 1134 | 23 | 5 | 1 |
| 852 | 9311855 | 231 | 1205 | 28 | 6 | 1 |
| 853 | 9311856 | 209 | 1152 | 21 | 3 | 1 |
| 854 | 9311857 | 195 | 987 | 16 | 2 | 2 |
| 855 | 9311858 | 176 | 935 | 18 | 1 | 4 |
| 856 | 9311859 | 179 | 760 | 15 | 2 | 2 |
| 857 | 9311860 | 185 | 1030 | 17 | 0 | 2 |
| 858 | 9311861 | 204 | 1195 | 15 | 3 | 2 |
| 859 | 9311862 | 211 | 1168 | 15 | 1 | 3 |
| 860 | 9311863 | 173 | 447 | 8 | 2 | 0 |
| 861 | 9311864 | 228 | 1168 | 28 | 1 | 1 |
| 862 | 9311865 | 204 | 1039 | 15 | 2 | 0 |
| 863 | 9311866 | 203 | 1158 | 23 | 3 | 2 |
| 864 | 9311867 | 181 | 919 | 14 | 5 | 2 |
| 865 | 9311868 | 265 | 1407 | 30 | 4 | 1 |
| 866 | 9311869 | 148 | 723 | 13 | 2 | 1 |
| 867 | 9311870 | 233 | 1031 | 18 | 1 | 4 |
| 868 | 9311871 | 206 | 1058 | 13 | 5 | 2 |
| 869 | 9311872 | 184 | 1008 | 26 | 4 | 1 |
| 870 | 9311873 | 210 | 1082 | 11 | 4 | 2 |
| 871 | 9311874 | 224 | 1126 | 25 | 5 | 4 |
| 872 | 9311875 | 209 | 1025 | 24 | 2 | 2 |
| 873 | 9311876 | 198 | 831 | 17 | 4 | 3 |
| 874 | 9311877 | 200 | 811 | 20 | 0 | 3 |
| 875 | 9311878 | 212 | 1075 | 24 | 8 | 1 |
| 876 | 9311879 | 185 | 1016 | 19 | 4 | 3 |
| 877 | 9311880 | 215 | 853 | 23 | 3 | 4 |
| 878 | 9311881 | 262 | 1180 | 15 | 1 | 1 |
| 879 | 9311882 | 205 | 782 | 13 | 2 | 3 |
| 880 | 9311883 | 181 | 758 | 10 | 2 | 1 |
| 881 | 9311884 | 188 | 907 | 12 | 2 | 2 |
| 882 | 9311885 | 172 | 882 | 8 | 2 | 2 |
| 883 | 9311886 | 217 | 754 | 15 | 1 | 3 |
| 884 | 9311887 | 186 | 893 | 18 | 1 | 2 |
| 885 | 9311888 | 215 | 1042 | 22 | 0 | 4 |
| 886 | 9311889 | 242 | 1136 | 24 | 6 | 2 |
| 887 | 9311890 | 242 | 865 | 24 | 2 | 4 |
| 888 | 9311891 | 214 | 1073 | 16 | 11 | 1 |
| 889 | 9311892 | 205 | 805 | 13 | 2 | 1 |
| 890 | 9311893 | 228 | 1174 | 23 | 1 | 2 |
| 891 | 9311894 | 211 | 1067 | 24 | 1 | 2 |
| 892 | 9311895 | 190 | 671 | 12 | 2 | 2 |
| 893 | 9311896 | 201 | 895 | 15 | 2 | 3 |
| 894 | 9311897 | 267 | 1480 | 31 | 6 | 1 |
| 895 | 9311898 | 188 | 928 | 11 | 2 | 2 |
| 896 | 9311899 | 243 | 1157 | 22 | 3 | 1 |
| 897 | 9311900 | 170 | 992 | 8 | 6 | 1 |
| 898 | 9311901 | 231 | 1164 | 21 | 9 | 1 |
| 899 | 9311902 | 198 | 858 | 17 | 6 | 2 |
| 900 | 9311903 | 214 | 903 | 24 | 3 | 3 |
| 901 | 9311904 | 166 | 705 | 13 | 9 | 2 |
| 902 | 9311905 | 180 | 772 | 15 | 1 | 1 |
| 903 | 9311906 | 184 | 802 | 21 | 3 | 3 |
| 904 | 9311907 | 216 | 898 | 27 | 1 | 5 |
| 905 | 9311908 | 237 | 1096 | 20 | 1 | 1 |
| 906 | 9311909 | 195 | 944 | 17 | 3 | 3 |
| 907 | 9311910 | 182 | 719 | 19 | 6 | 2 |
| 908 | 9311911 | 170 | 812 | 17 | 3 | 1 |
| 909 | 9311912 | 220 | 974 | 19 | 2 | 3 |
| 910 | 9311913 | 223 | 1003 | 28 | 3 | 5 |
| 911 | 9311914 | 196 | 761 | 20 | 2 | 4 |
| 912 | 9311915 | 265 | 1269 | 34 | 6 | 4 |
| 913 | 9311916 | 195 | 1005 | 18 | 2 | 1 |
| 914 | 9311917 | 220 | 1164 | 13 | 3 | 3 |
| 915 | 9311918 | 259 | 1191 | 35 | 1 | 4 |
| 916 | 9311919 | 209 | 865 | 18 | 8 | 3 |
| 917 | 9311920 | 186 | 746 | 14 | 0 | 2 |
| 918 | 9311921 | 185 | 804 | 8 | 1 | 3 |
| 919 | 9311922 | 234 | 1281 | 30 | 0 | 3 |
| 920 | 9311923 | 181 | 794 | 14 | 2 | 2 |
| 921 | 9311924 | 211 | 1020 | 12 | 1 | 2 |
| 922 | 9311925 | 185 | 751 | 17 | 4 | 1 |
| 923 | 9311926 | 218 | 1160 | 15 | 4 | 2 |
| 924 | 9311927 | 186 | 706 | 22 | 3 | 2 |
| 925 | 9311928 | 168 | 688 | 21 | 0 | 3 |
| 926 | 9311929 | 190 | 914 | 19 | 4 | 2 |
| 927 | 9311930 | 265 | 1387 | 25 | 5 | 4 |
| 928 | 9311931 | 211 | 1017 | 19 | 2 | 2 |
| 929 | 9311932 | 197 | 712 | 15 | 1 | 2 |
| 930 | 9311933 | 188 | 790 | 12 | 2 | 1 |
| 931 | 9311934 | 211 | 1206 | 27 | 1 | 2 |
| 932 | 9311935 | 200 | 1178 | 23 | 7 | 1 |
| 933 | 9311936 | 216 | 1041 | 23 | 0 | 4 |
| 934 | 9311937 | 219 | 877 | 20 | 3 | 2 |
| 935 | 9311938 | 183 | 885 | 15 | 0 | 2 |
| 936 | 9311939 | 233 | 1067 | 9 | 3 | 1 |
| 937 | 9311940 | 271 | 1318 | 34 | 5 | 1 |
| 938 | 9311941 | 187 | 965 | 20 | 0 | 2 |
| 939 | 9311942 | 258 | 1424 | 38 | 2 | 3 |
| 940 | 9311943 | 179 | 699 | 12 | 8 | 2 |
| 941 | 9311944 | 162 | 776 | 8 | 3 | 0 |
| 942 | 9311945 | 196 | 1039 | 15 | 5 | 0 |
| 943 | 9311946 | 216 | 1126 | 34 | 4 | 3 |
| 944 | 9311947 | 314 | 1858 | 26 | 5 | 5 |
| 945 | 9311948 | 208 | 1012 | 14 | 2 | 1 |
| 946 | 9311949 | 187 | 1065 | 26 | 5 | 4 |
| 947 | 9311950 | 169 | 772 | 21 | 6 | 3 |
| 948 | 9311951 | 227 | 1067 | 23 | 3 | 1 |
| 949 | 9311952 | 216 | 1036 | 13 | 3 | 1 |
| 950 | 9311953 | 234 | 982 | 22 | 3 | 3 |
| 951 | 9311954 | 209 | 1075 | 18 | 0 | 1 |
| 952 | 9311955 | 247 | 1237 | 28 | 9 | 3 |
| 953 | 9311956 | 200 | 1199 | 19 | 4 | 1 |
| 954 | 9311957 | 189 | 1175 | 16 | 2 | 0 |
| 955 | 9311958 | 207 | 980 | 17 | 3 | 1 |
| 956 | 9311959 | 180 | 909 | 10 | 1 | 2 |
| 957 | 9311960 | 237 | 1111 | 20 | 3 | 0 |
| 958 | 9311961 | 215 | 1200 | 14 | 2 | 3 |
| 959 | 9311962 | 245 | 1361 | 31 | 4 | 2 |
| 960 | 9311963 | 195 | 1029 | 19 | 3 | 2 |
| 961 | 9311964 | 186 | 912 | 11 | 4 | 3 |
| 962 | 9311965 | 201 | 783 | 18 | 0 | 3 |
| 963 | 9311966 | 220 | 1160 | 22 | 3 | 3 |
| 964 | 9311967 | 191 | 677 | 19 | 2 | 3 |
| 965 | 9311968 | 260 | 1344 | 33 | 5 | 4 |
| 966 | 9311969 | 310 | 1899 | 29 | 3 | 1 |
| 967 | 9311970 | 224 | 827 | 17 | 4 | 4 |
| 968 | 9311971 | 242 | 860 | 22 | 0 | 4 |
| 969 | 9311972 | 189 | 950 | 12 | 4 | 1 |
| 970 | 9311973 | 172 | 657 | 19 | 4 | 1 |
| 971 | 9311974 | 206 | 968 | 12 | 0 | 3 |
| 972 | 9311975 | 257 | 1362 | 26 | 5 | 2 |
| 973 | 9311976 | 212 | 938 | 20 | 0 | 4 |
| 974 | 9311977 | 201 | 931 | 19 | 3 | 2 |
| 975 | 9311978 | 182 | 995 | 16 | 0 | 2 |
| 976 | 9311979 | 252 | 1251 | 32 | 6 | 1 |
| 977 | 9311980 | 184 | 748 | 16 | 1 | 2 |
| 978 | 9311981 | 214 | 856 | 19 | 4 | 4 |
| 979 | 9311982 | 165 | 604 | 16 | 1 | 1 |
| 980 | 9311983 | 175 | 637 | 16 | 2 | 3 |
| 981 | 9311984 | 207 | 777 | 16 | 2 | 1 |
| 982 | 9311985 | 142 | 503 | 8 | 2 | 1 |
| 983 | 9311986 | 203 | 880 | 21 | 0 | 2 |
| 984 | 9311987 | 169 | 693 | 15 | 2 | 2 |
| 985 | 9311988 | 195 | 899 | 18 | 5 | 2 |
| 986 | 9311989 | 188 | 759 | 15 | 0 | 2 |
| 987 | 9311990 | 166 | 807 | 15 | 2 | 2 |
| 988 | 9311991 | 258 | 1160 | 33 | 2 | 3 |
| 989 | 9311992 | 196 | 916 | 13 | 2 | 2 |
| 990 | 9311993 | 176 | 607 | 8 | 1 | 2 |
| 991 | 9311994 | 176 | 677 | 11 | 6 | 2 |
| 992 | 9311995 | 238 | 933 | 26 | 4 | 4 |
| 993 | 9311996 | 201 | 740 | 16 | 0 | 3 |
| 994 | 9311997 | 196 | 924 | 26 | 5 | 3 |
| 995 | 9311998 | 217 | 973 | 28 | 1 | 3 |
| 996 | 9311999 | 184 | 835 | 11 | 4 | 2 |
| 997 | 9312000 | 206 | 704 | 14 | 4 | 3 |
| 998 | 9312001 | 193 | 1051 | 21 | 3 | 2 |
| 999 | 9312002 | 212 | 1134 | 23 | 3 | 3 |
| 1000 | 9312003 | 195 | 706 | 18 | 9 | 2 |
| 1001 | 9312004 | 216 | 814 | 18 | 4 | 3 |
| 1002 | 9312005 | 197 | 847 | 17 | 1 | 4 |
| 1003 | 9312006 | 232 | 902 | 21 | 3 | 3 |
| 1004 | 9312007 | 183 | 733 | 13 | 0 | 2 |
| 1005 | 9312008 | 194 | 915 | 19 | 3 | 2 |
| 1006 | 9312009 | 182 | 672 | 20 | 3 | 3 |
| 1007 | 9312010 | 222 | 1176 | 30 | 5 | 2 |
| 1008 | 9312011 | 205 | 914 | 26 | 2 | 2 |
| 1009 | 9312012 | 244 | 1416 | 37 | 5 | 1 |
| 1010 | 9312013 | 214 | 1043 | 19 | 0 | 1 |
| 1011 | 9312014 | 250 | 1171 | 29 | 3 | 4 |
| 1012 | 9312015 | 223 | 1096 | 31 | 2 | 3 |
| 1013 | 9312016 | 258 | 1265 | 23 | 6 | 1 |
| 1014 | 9312017 | 199 | 1056 | 19 | 2 | 3 |
| 1015 | 9312018 | 233 | 1073 | 30 | 3 | 3 |
| 1016 | 9312019 | 162 | 633 | 15 | 2 | 2 |
| 1017 | 9312020 | 176 | 943 | 24 | 2 | 1 |
| 1018 | 9312021 | 178 | 903 | 17 | 2 | 2 |
| 1019 | 9312022 | 248 | 1369 | 31 | 10 | 2 |
| 1020 | 9312023 | 181 | 822 | 12 | 2 | 1 |
| 1021 | 9312024 | 241 | 974 | 31 | 0 | 4 |
| 1022 | 9312025 | 181 | 989 | 15 | 2 | 1 |
| 1023 | 9312026 | 201 | 976 | 21 | 4 | 1 |
| 1024 | 9312027 | 225 | 1340 | 31 | 7 | 2 |
| 1025 | 9312028 | 206 | 1028 | 20 | 1 | 0 |
| 1026 | 9312029 | 216 | 1071 | 20 | 4 | 1 |
| 1027 | 9312030 | 255 | 1374 | 28 | 4 | 3 |
| 1028 | 9312031 | 181 | 739 | 15 | 1 | 0 |
| 1029 | 9312032 | 248 | 1374 | 24 | 6 | 1 |
| 1030 | 9312033 | 184 | 713 | 20 | 3 | 0 |
| 1031 | 9312034 | 257 | 1132 | 23 | 4 | 1 |
| 1032 | 9312035 | 211 | 1110 | 14 | 3 | 3 |
| 1033 | 9312036 | 198 | 562 | 9 | 7 | 2 |
| 1034 | 9312037 | 196 | 853 | 20 | 0 | 2 |
| 1035 | 9312038 | 227 | 1333 | 32 | 2 | 2 |
| 1036 | 9312039 | 224 | 1126 | 18 | 2 | 2 |
| 1037 | 9312040 | 185 | 803 | 10 | 4 | 1 |
| 1038 | 9312041 | 211 | 1212 | 10 | 6 | 2 |
| 1039 | 9312042 | 195 | 1015 | 9 | 1 | 1 |
| 1040 | 9312043 | 197 | 1089 | 22 | 4 | 3 |
| 1041 | 9312044 | 185 | 817 | 10 | 1 | 1 |
| 1042 | 9312045 | 182 | 979 | 18 | 4 | 2 |
| 1043 | 9312046 | 248 | 1196 | 31 | 2 | 4 |
| 1044 | 9312047 | 247 | 1460 | 29 | 2 | 2 |
| 1045 | 9312048 | 223 | 1392 | 35 | 3 | 2 |
| 1046 | 9312049 | 248 | 1061 | 26 | 3 | 2 |
| 1047 | 9312050 | 254 | 1249 | 21 | 14 | 3 |
| 1048 | 9312051 | 201 | 922 | 18 | 4 | 3 |
| 1049 | 9312052 | 187 | 566 | 17 | 0 | 4 |
| 1050 | 9312053 | 244 | 1355 | 30 | 3 | 4 |
| 1051 | 9312054 | 207 | 919 | 18 | 2 | 3 |
| 1052 | 9312055 | 197 | 894 | 21 | 4 | 1 |
| 1053 | 9312056 | 245 | 1086 | 30 | 4 | 3 |
| 1054 | 9312057 | 241 | 983 | 30 | 2 | 4 |
| 1055 | 9312058 | 189 | 583 | 18 | 1 | 4 |
| 1056 | 9312059 | 193 | 689 | 13 | 4 | 0 |
| 1057 | 9312060 | 246 | 1224 | 29 | 4 | 3 |
| 1058 | 9312061 | 190 | 895 | 16 | 5 | 2 |
| 1059 | 9312062 | 199 | 1063 | 27 | 3 | 2 |
| 1060 | 9312063 | 249 | 1427 | 19 | 0 | 3 |
| 1061 | 9312064 | 225 | 854 | 15 | 6 | 2 |
| 1062 | 9312065 | 190 | 510 | 8 | 2 | 1 |
| 1063 | 9312066 | 163 | 602 | 19 | 3 | 1 |
| 1064 | 9312067 | 179 | 702 | 11 | 3 | 2 |
| 1065 | 9312068 | 193 | 1004 | 14 | 4 | 2 |
| 1066 | 9312069 | 193 | 757 | 15 | 1 | 2 |
| 1067 | 9312070 | 183 | 741 | 11 | 2 | 2 |
| 1068 | 9312071 | 243 | 937 | 17 | 0 | 3 |
| 1069 | 9312072 | 195 | 844 | 24 | 4 | 3 |
| 1070 | 9312073 | 181 | 722 | 18 | 2 | 1 |
| 1071 | 9312074 | 176 | 702 | 9 | 4 | 1 |
| 1072 | 9312075 | 282 | 1573 | 37 | 6 | 2 |
| 1073 | 9312076 | 207 | 1052 | 15 | 2 | 2 |
| 1074 | 9312077 | 249 | 1157 | 21 | 1 | 5 |
| 1075 | 9312078 | 191 | 851 | 13 | 3 | 1 |
| 1076 | 9312079 | 202 | 985 | 16 | 8 | 1 |
| 1077 | 9312080 | 186 | 856 | 14 | 2 | 3 |
| 1078 | 9312081 | 181 | 647 | 15 | 1 | 2 |
| 1079 | 9312082 | 240 | 1052 | 21 | 6 | 3 |
| 1080 | 9312083 | 179 | 977 | 18 | 2 | 3 |
| 1081 | 9312084 | 202 | 870 | 10 | 9 | 2 |
| 1082 | 9312085 | 219 | 1041 | 21 | 1 | 2 |
| 1083 | 9312086 | 212 | 1022 | 26 | 2 | 3 |
| 1084 | 9312087 | 225 | 921 | 25 | 3 | 4 |
| 1085 | 9312088 | 197 | 975 | 19 | 0 | 2 |
| 1086 | 9312089 | 179 | 871 | 15 | 2 | 1 |
| 1087 | 9312090 | 202 | 989 | 23 | 3 | 4 |
| 1088 | 9312091 | 170 | 568 | 9 | 1 | 1 |
| 1089 | 9312092 | 217 | 1166 | 16 | 1 | 2 |
| 1090 | 9312093 | 254 | 1295 | 22 | 2 | 1 |
| 1091 | 9312094 | 192 | 950 | 22 | 4 | 1 |
| 1092 | 9312095 | 234 | 1228 | 27 | 1 | 3 |
| 1093 | 9312096 | 200 | 884 | 18 | 0 | 2 |
| 1094 | 9312097 | 193 | 981 | 18 | 3 | 2 |
| 1095 | 9312098 | 205 | 986 | 13 | 3 | 2 |
| 1096 | 9312099 | 201 | 970 | 21 | 3 | 1 |
| 1097 | 9312100 | 207 | 896 | 16 | 4 | 1 |
| 1098 | 9312101 | 241 | 1033 | 27 | 0 | 4 |
| 1099 | 9312102 | 263 | 1267 | 27 | 7 | 3 |
| 1100 | 9312103 | 220 | 1431 | 14 | 7 | 2 |
| 1101 | 9312104 | 200 | 1058 | 23 | 4 | 2 |
| 1102 | 9312105 | 182 | 847 | 12 | 2 | 2 |
| 1103 | 9312106 | 210 | 1005 | 16 | 4 | 2 |
| 1104 | 9312107 | 183 | 663 | 16 | 1 | 1 |
| 1105 | 9312108 | 257 | 1346 | 29 | 3 | 3 |
| 1106 | 9312109 | 193 | 789 | 16 | 2 | 3 |
| 1107 | 9312110 | 229 | 1255 | 28 | 5 | 2 |
| 1108 | 9312111 | 206 | 908 | 22 | 6 | 4 |
| 1109 | 9312112 | 236 | 1240 | 27 | 1 | 2 |
| 1110 | 9312113 | 216 | 1073 | 26 | 2 | 3 |
| 1111 | 9312114 | 187 | 852 | 21 | 6 | 2 |
| 1112 | 9312115 | 196 | 942 | 21 | 3 | 4 |
| 1113 | 9312116 | 219 | 814 | 22 | 1 | 2 |
| 1114 | 9312117 | 170 | 548 | 13 | 2 | 2 |
| 1115 | 9312118 | 207 | 1164 | 25 | 3 | 1 |
| 1116 | 9312119 | 184 | 971 | 13 | 2 | 1 |
| 1117 | 9312120 | 177 | 859 | 11 | 3 | 0 |
| 1118 | 9312121 | 170 | 677 | 13 | 4 | 2 |
| 1119 | 9312122 | 227 | 1003 | 21 | 1 | 3 |
| 1120 | 9312123 | 204 | 1070 | 13 | 2 | 1 |
| 1121 | 9312124 | 202 | 954 | 8 | 7 | 3 |
| 1122 | 9312125 | 195 | 1045 | 14 | 5 | 2 |
| 1123 | 9312126 | 207 | 911 | 24 | 0 | 2 |
| 1124 | 9312127 | 218 | 1201 | 26 | 4 | 2 |
| 1125 | 9312128 | 191 | 999 | 15 | 4 | 2 |
| 1126 | 9312129 | 191 | 1006 | 14 | 5 | 0 |
| 1127 | 9312130 | 243 | 1384 | 24 | 2 | 2 |
| 1128 | 9312131 | 182 | 1001 | 9 | 0 | 2 |
| 1129 | 9312132 | 202 | 685 | 7 | 13 | 2 |
| 1130 | 9312133 | 177 | 840 | 13 | 0 | 1 |
| 1131 | 9312134 | 214 | 1132 | 23 | 2 | 1 |
| 1132 | 9312135 | 210 | 1088 | 10 | 0 | 1 |
| 1133 | 9312136 | 199 | 1025 | 15 | 4 | 2 |
| 1134 | 9312137 | 216 | 790 | 7 | 5 | 1 |
| 1135 | 9312138 | 213 | 1245 | 27 | 1 | 1 |
| 1136 | 9312139 | 191 | 888 | 14 | 1 | 2 |
| 1137 | 9312140 | 196 | 1032 | 23 | 4 | 2 |
| 1138 | 9312141 | 220 | 879 | 22 | 5 | 3 |
| 1139 | 9312142 | 232 | 944 | 19 | 3 | 2 |
| 1140 | 9312143 | 230 | 730 | 11 | 2 | 3 |
| 1141 | 9312144 | 183 | 788 | 14 | 5 | 2 |
| 1142 | 9312145 | 180 | 603 | 13 | 6 | 2 |
| 1143 | 9312146 | 268 | 1404 | 38 | 3 | 3 |
| 1144 | 9312147 | 243 | 1277 | 20 | 2 | 2 |
| 1145 | 9312148 | 175 | 736 | 6 | 3 | 2 |
| 1146 | 9312149 | 191 | 971 | 16 | 2 | 2 |
| 1147 | 9312150 | 177 | 827 | 20 | 2 | 3 |
| 1148 | 9312151 | 212 | 816 | 20 | 6 | 3 |
| 1149 | 9312152 | 185 | 687 | 12 | 0 | 1 |
| 1150 | 9312153 | 173 | 750 | 15 | 4 | 1 |
| 1151 | 9312154 | 236 | 1073 | 14 | 7 | 2 |
| 1152 | 9312155 | 157 | 640 | 21 | 3 | 2 |
| 1153 | 9312156 | 189 | 988 | 22 | 7 | 3 |
| 1154 | 9312157 | 226 | 964 | 14 | 2 | 2 |
| 1155 | 9312158 | 193 | 907 | 17 | 7 | 2 |
| 1156 | 9312159 | 190 | 988 | 14 | 2 | 2 |
| 1157 | 9312160 | 246 | 1459 | 19 | 1 | 2 |
| 1158 | 9312161 | 207 | 969 | 10 | 2 | 2 |
| 1159 | 9312162 | 181 | 842 | 16 | 5 | 2 |
| 1160 | 9312163 | 217 | 1216 | 12 | 9 | 1 |
| 1161 | 9312164 | 265 | 1338 | 25 | 4 | 1 |
| 1162 | 9312165 | 203 | 881 | 15 | 4 | 2 |
| 1163 | 9312166 | 212 | 878 | 25 | 4 | 4 |
| 1164 | 9312167 | 183 | 760 | 8 | 3 | 2 |
| 1165 | 9312168 | 201 | 966 | 16 | 0 | 1 |
| 1166 | 9312169 | 200 | 836 | 16 | 8 | 3 |
| 1167 | 9312170 | 229 | 1240 | 22 | 2 | 2 |
| 1168 | 9312171 | 247 | 1085 | 28 | 7 | 2 |
| 1169 | 9312172 | 190 | 1082 | 12 | 0 | 1 |
| 1170 | 9312173 | 199 | 918 | 19 | 5 | 2 |
| 1171 | 9312174 | 203 | 854 | 34 | 8 | 3 |
| 1172 | 9312175 | 184 | 592 | 12 | 3 | 3 |
| 1173 | 9312176 | 244 | 1482 | 22 | 1 | 3 |
| 1174 | 9312177 | 182 | 687 | 17 | 2 | 3 |
| 1175 | 9312178 | 214 | 1087 | 17 | 0 | 3 |
| 1176 | 9312179 | 221 | 1239 | 19 | 4 | 4 |
| 1177 | 9312180 | 221 | 997 | 23 | 4 | 1 |
| 1178 | 9312181 | 190 | 851 | 13 | 2 | 3 |
| 1179 | 9312182 | 201 | 963 | 19 | 4 | 2 |
| 1180 | 9312183 | 181 | 633 | 16 | 0 | 4 |
| 1181 | 9312184 | 227 | 1372 | 24 | 1 | 2 |
| 1182 | 9312185 | 193 | 941 | 13 | 4 | 1 |
| 1183 | 9312186 | 216 | 729 | 19 | 7 | 5 |
| 1184 | 9312187 | 189 | 882 | 15 | 4 | 2 |
| 1185 | 9312188 | 214 | 792 | 14 | 1 | 1 |
| 1186 | 9312189 | 187 | 898 | 26 | 2 | 2 |
| 1187 | 9312190 | 163 | 673 | 17 | 2 | 2 |
| 1188 | 9312191 | 240 | 1358 | 14 | 6 | 3 |
| 1189 | 9312192 | 200 | 866 | 21 | 1 | 6 |
| 1190 | 9312193 | 197 | 1180 | 11 | 3 | 3 |
| 1191 | 9312194 | 221 | 1171 | 19 | 3 | 3 |
| 1192 | 9312195 | 181 | 678 | 20 | 4 | 1 |
| 1193 | 9312196 | 232 | 1091 | 16 | 0 | 2 |
| 1194 | 9312197 | 189 | 835 | 23 | 1 | 2 |
| 1195 | 9312198 | 184 | 655 | 20 | 0 | 3 |
| 1196 | 9312199 | 203 | 745 | 22 | 2 | 2 |
| 1197 | 9312200 | 214 | 888 | 25 | 1 | 2 |
| 1198 | 9312201 | 220 | 1295 | 41 | 1 | 3 |
| 1199 | 9312202 | 205 | 854 | 33 | 2 | 4 |
| 1200 | 9312203 | 218 | 1045 | 29 | 5 | 1 |
| 1201 | 9312204 | 232 | 1044 | 23 | 5 | 2 |
| 1202 | 9312205 | 192 | 856 | 19 | 3 | 2 |
| 1203 | 9312206 | 211 | 1019 | 22 | 4 | 2 |
| 1204 | 9312207 | 168 | 755 | 12 | 0 | 1 |
| 1205 | 9312208 | 183 | 915 | 23 | 2 | 2 |
| 1206 | 9312209 | 204 | 1100 | 18 | 3 | 0 |
| 1207 | 9312210 | 209 | 1063 | 23 | 8 | 2 |
| 1208 | 9312211 | 194 | 1055 | 16 | 7 | 2 |
| 1209 | 9312212 | 163 | 855 | 14 | 6 | 1 |
| 1210 | 9312213 | 223 | 1191 | 19 | 10 | 0 |
| 1211 | 9312214 | 166 | 918 | 14 | 1 | 3 |
| 1212 | 9312215 | 204 | 840 | 13 | 5 | 2 |
| 1213 | 9312216 | 231 | 971 | 19 | 2 | 2 |
| 1214 | 9312217 | 241 | 1193 | 14 | 4 | 1 |
| 1215 | 9312218 | 240 | 1366 | 27 | 2 | 0 |
| 1216 | 9312219 | 184 | 813 | 5 | 1 | 1 |
| 1217 | 9312220 | 223 | 1281 | 26 | 8 | 3 |
| 1218 | 9312221 | 200 | 881 | 18 | 4 | 2 |
| 1219 | 9312222 | 196 | 969 | 14 | 5 | 1 |
| 1220 | 9312223 | 214 | 1238 | 18 | 7 | 0 |
| 1221 | 9312224 | 245 | 1461 | 24 | 6 | 3 |
| 1222 | 9312225 | 192 | 823 | 16 | 2 | 4 |
| 1223 | 9312226 | 185 | 804 | 5 | 5 | 2 |
| 1224 | 9312227 | 173 | 851 | 15 | 2 | 3 |
| 1225 | 9312228 | 217 | 1130 | 33 | 6 | 2 |
| 1226 | 9312229 | 210 | 827 | 16 | 0 | 2 |
| 1227 | 9312230 | 196 | 958 | 10 | 6 | 2 |
| 1228 | 9312231 | 216 | 997 | 23 | 1 | 3 |
| 1229 | 9312232 | 195 | 519 | 13 | 2 | 3 |
| 1230 | 9312233 | 233 | 966 | 15 | 5 | 2 |
| 1231 | 9312234 | 226 | 1139 | 24 | 3 | 4 |
| 1232 | 9312235 | 194 | 958 | 23 | 4 | 1 |
| 1233 | 9312236 | 222 | 1065 | 21 | 4 | 3 |
| 1234 | 9312237 | 200 | 980 | 14 | 3 | 2 |
| 1235 | 9312238 | 210 | 778 | 18 | 3 | 2 |
| 1236 | 9312239 | 188 | 829 | 3 | 8 | 1 |
| 1237 | 9312240 | 252 | 1341 | 34 | 1 | 3 |
| 1238 | 9312241 | 178 | 698 | 9 | 1 | 4 |
| 1239 | 9312242 | 197 | 1070 | 21 | 4 | 2 |
| 1240 | 9312243 | 194 | 801 | 13 | 5 | 2 |
| 1241 | 9312244 | 210 | 939 | 27 | 3 | 4 |
| 1242 | 9312245 | 210 | 853 | 19 | 2 | 3 |
| 1243 | 9312246 | 187 | 712 | 20 | 2 | 2 |
| 1244 | 9312247 | 198 | 1222 | 23 | 4 | 3 |
| 1245 | 9312248 | 176 | 566 | 13 | 0 | 1 |
| 1246 | 9312249 | 205 | 1072 | 17 | 3 | 3 |
| 1247 | 9312250 | 215 | 876 | 21 | 5 | 3 |
| 1248 | 9312251 | 224 | 1163 | 17 | 4 | 1 |
| 1249 | 9312252 | 230 | 935 | 20 | 6 | 4 |
| 1250 | 9312253 | 221 | 855 | 23 | 5 | 3 |
| 1251 | 9312254 | 204 | 946 | 18 | 2 | 1 |
| 1252 | 9312255 | 211 | 1025 | 21 | 4 | 3 |
| 1253 | 9312256 | 223 | 999 | 13 | 4 | 2 |
| 1254 | 9312257 | 221 | 1123 | 28 | 5 | 3 |
| 1255 | 9312258 | 187 | 821 | 11 | 8 | 2 |
| 1256 | 9312259 | 253 | 1344 | 24 | 6 | 4 |
| 1257 | 9312260 | 240 | 1028 | 21 | 4 | 2 |
| 1258 | 9312261 | 209 | 1036 | 20 | 6 | 3 |
| 1259 | 9312262 | 199 | 917 | 22 | 2 | 4 |
| 1260 | 9312263 | 238 | 1225 | 31 | 1 | 3 |
| 1261 | 9312264 | 208 | 900 | 25 | 4 | 3 |
| 1262 | 9312265 | 183 | 691 | 20 | 3 | 2 |
| 1263 | 9312266 | 218 | 763 | 21 | 2 | 4 |
| 1264 | 9312267 | 232 | 1250 | 29 | 4 | 2 |
| 1265 | 9312268 | 257 | 1275 | 33 | 3 | 3 |
| 1266 | 9312269 | 221 | 1036 | 21 | 1 | 3 |
| 1267 | 9312270 | 199 | 765 | 14 | 4 | 2 |
| 1268 | 9312271 | 217 | 1003 | 19 | 8 | 3 |
| 1269 | 9312272 | 235 | 1173 | 19 | 1 | 2 |
| 1270 | 9312273 | 211 | 1185 | 19 | 5 | 4 |
| 1271 | 9312274 | 223 | 1282 | 28 | 1 | 2 |
| 1272 | 9312275 | 196 | 1054 | 18 | 7 | 2 |
| 1273 | 9312276 | 220 | 997 | 24 | 0 | 4 |
| 1274 | 9312277 | 229 | 1145 | 21 | 2 | 3 |
| 1275 | 9312278 | 223 | 1328 | 21 | 2 | 1 |
| 1276 | 9312279 | 178 | 694 | 13 | 0 | 1 |
| 1277 | 9312280 | 244 | 1393 | 40 | 7 | 2 |
| 1278 | 9312281 | 178 | 845 | 14 | 4 | 2 |
| 1279 | 9312282 | 225 | 1201 | 29 | 2 | 2 |
| 1280 | 9312283 | 263 | 1181 | 28 | 1 | 2 |
| 1281 | 9312284 | 216 | 746 | 20 | 2 | 3 |
| 1282 | 9312285 | 238 | 1050 | 27 | 3 | 4 |
| 1283 | 9312286 | 166 | 572 | 16 | 1 | 1 |
| 1284 | 9312287 | 186 | 805 | 14 | 1 | 3 |
| 1285 | 9312288 | 202 | 837 | 15 | 0 | 2 |
| 1286 | 9312289 | 223 | 980 | 19 | 4 | 3 |
| 1287 | 9312290 | 249 | 1329 | 28 | 1 | 4 |
| 1288 | 9312291 | 150 | 671 | 8 | 3 | 1 |
| 1289 | 9312292 | 182 | 669 | 14 | 3 | 1 |
| 1290 | 9312293 | 178 | 741 | 12 | 2 | 1 |
| 1291 | 9312294 | 201 | 1226 | 25 | 2 | 2 |
| 1292 | 9312295 | 199 | 752 | 12 | 3 | 1 |
| 1293 | 9312296 | 163 | 538 | 12 | 4 | 0 |
| 1294 | 9312297 | 196 | 1057 | 18 | 0 | 1 |
| 1295 | 9312298 | 192 | 957 | 17 | 3 | 1 |
| 1296 | 9312299 | 230 | 1234 | 26 | 2 | 3 |
| 1297 | 9312300 | 225 | 1276 | 20 | 1 | 3 |
| 1298 | 9312301 | 245 | 1395 | 22 | 7 | 1 |
| 1299 | 9312302 | 206 | 1057 | 27 | 3 | 2 |
| 1300 | 9312303 | 210 | 957 | 10 | 5 | 0 |
| 1301 | 9312304 | 210 | 964 | 19 | 5 | 2 |
| 1302 | 9312305 | 215 | 1112 | 16 | 4 | 1 |
| 1303 | 9312306 | 293 | 1621 | 26 | 1 | 1 |
| 1304 | 9312307 | 212 | 1013 | 25 | 1 | 2 |
| 1305 | 9312308 | 216 | 1187 | 31 | 0 | 1 |
| 1306 | 9312309 | 185 | 763 | 18 | 2 | 3 |
| 1307 | 9312310 | 187 | 896 | 11 | 0 | 1 |
| 1308 | 9312311 | 222 | 936 | 13 | 3 | 1 |
| 1309 | 9312312 | 204 | 842 | 20 | 0 | 2 |
| 1310 | 9312313 | 190 | 948 | 12 | 3 | 3 |
| 1311 | 9312314 | 220 | 1424 | 26 | 4 | 2 |
| 1312 | 9312315 | 246 | 1140 | 23 | 2 | 3 |
| 1313 | 9312316 | 200 | 1120 | 19 | 0 | 2 |
| 1314 | 9312317 | 250 | 967 | 20 | 2 | 4 |
| 1315 | 9312318 | 203 | 935 | 11 | 4 | 1 |
| 1316 | 9312319 | 197 | 863 | 14 | 1 | 3 |
| 1317 | 9312320 | 227 | 967 | 17 | 1 | 2 |
| 1318 | 9312321 | 194 | 872 | 24 | 4 | 4 |
| 1319 | 9312322 | 281 | 1733 | 30 | 4 | 4 |
| 1320 | 9312323 | 209 | 1015 | 17 | 2 | 4 |
| 1321 | 9312324 | 209 | 994 | 23 | 2 | 4 |
| 1322 | 9312325 | 183 | 766 | 10 | 6 | 1 |
| 1323 | 9312326 | 182 | 820 | 19 | 1 | 2 |
| 1324 | 9312327 | 178 | 626 | 17 | 2 | 3 |
| 1325 | 9312328 | 186 | 742 | 25 | 4 | 2 |
| 1326 | 9312329 | 192 | 881 | 16 | 5 | 2 |
| 1327 | 9312330 | 177 | 671 | 15 | 1 | 2 |
| 1328 | 9312331 | 181 | 858 | 23 | 5 | 5 |
| 1329 | 9312332 | 209 | 966 | 11 | 1 | 2 |
| 1330 | 9312333 | 158 | 624 | 12 | 5 | 2 |
| 1331 | 9312334 | 208 | 1020 | 10 | 2 | 3 |
| 1332 | 9312335 | 196 | 863 | 25 | 2 | 2 |
| 1333 | 9312336 | 208 | 1036 | 30 | 4 | 2 |
| 1334 | 9312337 | 232 | 1316 | 28 | 5 | 1 |
| 1335 | 9312338 | 193 | 762 | 17 | 4 | 2 |
| 1336 | 9312339 | 193 | 926 | 17 | 4 | 2 |
| 1337 | 9312340 | 197 | 1072 | 15 | 3 | 1 |
| 1338 | 9312341 | 229 | 1183 | 17 | 9 | 1 |
| 1339 | 9312342 | 209 | 1111 | 16 | 8 | 2 |
| 1340 | 9312343 | 182 | 719 | 16 | 1 | 3 |
| 1341 | 9312344 | 211 | 905 | 21 | 7 | 4 |
| 1342 | 9312345 | 205 | 864 | 17 | 3 | 1 |
| 1343 | 9312346 | 178 | 886 | 17 | 3 | 1 |
| 1344 | 9312347 | 161 | 426 | 6 | 2 | 2 |
| 1345 | 9312348 | 182 | 773 | 14 | 3 | 3 |
| 1346 | 9312349 | 214 | 1071 | 21 | 0 | 2 |
| 1347 | 9312350 | 223 | 1180 | 29 | 3 | 4 |
| 1348 | 9312351 | 226 | 844 | 29 | 4 | 5 |
| 1349 | 9312352 | 176 | 697 | 18 | 3 | 2 |
| 1350 | 9312353 | 215 | 1035 | 15 | 3 | 4 |
| 1351 | 9312354 | 207 | 776 | 18 | 3 | 3 |
| 1352 | 9312355 | 217 | 913 | 15 | 2 | 3 |
| 1353 | 9312356 | 205 | 918 | 8 | 3 | 1 |
| 1354 | 9312357 | 221 | 1140 | 27 | 5 | 2 |
| 1355 | 9312358 | 225 | 1047 | 18 | 0 | 4 |
| 1356 | 9312359 | 282 | 1131 | 25 | 0 | 3 |
| 1357 | 9312360 | 217 | 1119 | 29 | 3 | 1 |
| 1358 | 9312361 | 207 | 596 | 21 | 1 | 4 |
| 1359 | 9312362 | 267 | 1019 | 16 | 4 | 2 |
| 1360 | 9312363 | 316 | 1657 | 36 | 2 | 4 |
| 1361 | 9312364 | 230 | 1024 | 23 | 4 | 3 |
| 1362 | 9312365 | 268 | 1311 | 27 | 1 | 3 |
| 1363 | 9312366 | 182 | 588 | 14 | 0 | 2 |
| 1364 | 9312367 | 229 | 1254 | 34 | 3 | 3 |
| 1365 | 9312368 | 281 | 1399 | 45 | 4 | 5 |
| 1366 | 9312369 | 213 | 1138 | 20 | 1 | 1 |
| 1367 | 9312370 | 184 | 1033 | 21 | 1 | 3 |
| 1368 | 9312371 | 194 | 981 | 23 | 0 | 2 |
| 1369 | 9312372 | 194 | 680 | 13 | 1 | 1 |
| 1370 | 9312373 | 192 | 1048 | 8 | 3 | 2 |
| 1371 | 9312374 | 201 | 1109 | 17 | 3 | 0 |
| 1372 | 9312375 | 199 | 806 | 16 | 4 | 1 |
| 1373 | 9312376 | 245 | 1489 | 28 | 6 | 3 |
| 1374 | 9312377 | 184 | 836 | 16 | 2 | 2 |
| 1375 | 9312378 | 244 | 1301 | 26 | 3 | 1 |
| 1376 | 9312379 | 211 | 922 | 21 | 3 | 3 |
| 1377 | 9312380 | 225 | 955 | 27 | 2 | 2 |
| 1378 | 9312381 | 185 | 884 | 18 | 3 | 2 |
| 1379 | 9312382 | 208 | 1048 | 25 | 5 | 2 |
| 1380 | 9312383 | 178 | 1096 | 16 | 2 | 1 |
| 1381 | 9312384 | 259 | 1280 | 25 | 3 | 1 |
| 1382 | 9312385 | 203 | 1129 | 17 | 5 | 0 |
| 1383 | 9312386 | 165 | 585 | 18 | 6 | 2 |
| 1384 | 9312387 | 222 | 1121 | 33 | 0 | 1 |
| 1385 | 9312388 | 193 | 913 | 15 | 0 | 2 |
| 1386 | 9312389 | 202 | 1095 | 14 | 4 | 2 |
| 1387 | 9312390 | 215 | 1387 | 19 | 3 | 2 |
| 1388 | 9312391 | 183 | 885 | 13 | 4 | 1 |
| 1389 | 9312392 | 165 | 733 | 3 | 5 | 1 |
| 1390 | 9312393 | 229 | 1073 | 19 | 4 | 2 |
| 1391 | 9312394 | 202 | 1217 | 16 | 2 | 0 |
| 1392 | 9312395 | 199 | 1062 | 22 | 3 | 3 |
| 1393 | 9312396 | 243 | 1211 | 27 | 4 | 2 |
| 1394 | 9312397 | 221 | 1221 | 17 | 1 | 2 |
| 1395 | 9312398 | 219 | 841 | 19 | 8 | 3 |
| 1396 | 9312399 | 219 | 966 | 23 | 2 | 3 |
| 1397 | 9312400 | 292 | 1488 | 27 | 6 | 3 |
| 1398 | 9312401 | 195 | 1060 | 10 | 3 | 0 |
| 1399 | 9312402 | 187 | 1102 | 8 | 4 | 2 |
| 1400 | 9312403 | 207 | 898 | 25 | 2 | 3 |
| 1401 | 9312404 | 200 | 907 | 13 | 1 | 1 |
| 1402 | 9312405 | 222 | 1221 | 13 | 3 | 2 |
| 1403 | 9312406 | 188 | 601 | 14 | 1 | 3 |
| 1404 | 9312407 | 231 | 1203 | 17 | 1 | 3 |
| 1405 | 9312408 | 192 | 910 | 20 | 1 | 2 |
| 1406 | 9312409 | 208 | 896 | 23 | 1 | 3 |
| 1407 | 9312410 | 214 | 1167 | 23 | 3 | 2 |
| 1408 | 9312411 | 215 | 943 | 19 | 1 | 2 |
| 1409 | 9312412 | 211 | 1080 | 13 | 2 | 1 |
| 1410 | 9312413 | 201 | 872 | 22 | 4 | 0 |
| 1411 | 9312414 | 214 | 959 | 21 | 3 | 2 |
| 1412 | 9312415 | 200 | 972 | 17 | 6 | 3 |
| 1413 | 9312416 | 184 | 857 | 17 | 6 | 0 |
| 1414 | 9312417 | 221 | 1055 | 16 | 4 | 2 |
| 1415 | 9312418 | 180 | 494 | 11 | 1 | 3 |
| 1416 | 9312419 | 161 | 577 | 15 | 5 | 2 |
| 1417 | 9312420 | 199 | 1093 | 18 | 6 | 0 |
| 1418 | 9312421 | 205 | 1031 | 19 | 1 | 0 |
| 1419 | 9312422 | 187 | 843 | 17 | 2 | 3 |
| 1420 | 9312423 | 209 | 954 | 13 | 11 | 1 |
| 1421 | 9312424 | 189 | 776 | 19 | 2 | 1 |
| 1422 | 9312425 | 249 | 1213 | 21 | 4 | 3 |
| 1423 | 9312426 | 191 | 865 | 16 | 3 | 2 |
| 1424 | 9312427 | 202 | 981 | 13 | 3 | 1 |
| 1425 | 9312428 | 241 | 861 | 19 | 2 | 4 |
| 1426 | 9312429 | 197 | 732 | 14 | 4 | 2 |
| 1427 | 9312430 | 216 | 1063 | 14 | 7 | 2 |
| 1428 | 9312431 | 265 | 1246 | 24 | 1 | 3 |
| 1429 | 9312432 | 199 | 754 | 16 | 7 | 2 |
| 1430 | 9312433 | 238 | 1207 | 32 | 2 | 1 |
| 1431 | 9312434 | 216 | 845 | 13 | 1 | 5 |
| 1432 | 9312435 | 198 | 787 | 16 | 0 | 3 |
| 1433 | 9312436 | 216 | 1228 | 24 | 3 | 1 |
| 1434 | 9312437 | 254 | 1371 | 26 | 2 | 2 |
| 1435 | 9312438 | 208 | 800 | 13 | 2 | 2 |
| 1436 | 9312439 | 186 | 739 | 16 | 2 | 4 |
| 1437 | 9312440 | 228 | 1372 | 21 | 4 | 3 |
| 1438 | 9312441 | 333 | 1863 | 43 | 10 | 2 |
| 1439 | 9312442 | 195 | 705 | 7 | 0 | 1 |
| 1440 | 9312443 | 203 | 989 | 26 | 3 | 2 |
| 1441 | 9312444 | 191 | 785 | 10 | 1 | 1 |
| 1442 | 9312445 | 233 | 1230 | 43 | 1 | 4 |
| 1443 | 9312446 | 172 | 711 | 15 | 2 | 1 |
| 1444 | 9312447 | 167 | 702 | 8 | 4 | 3 |
| 1445 | 9312448 | 211 | 1212 | 19 | 0 | 1 |
| 1446 | 9312449 | 179 | 846 | 10 | 1 | 2 |
| 1447 | 9312450 | 194 | 684 | 12 | 3 | 1 |
| 1448 | 9312451 | 207 | 1098 | 18 | 0 | 2 |
| 1449 | 9312452 | 221 | 1249 | 26 | 9 | 4 |
| 1450 | 9312453 | 247 | 1249 | 18 | 3 | 2 |
| 1451 | 9312454 | 190 | 957 | 20 | 0 | 3 |
| 1452 | 9312455 | 207 | 959 | 30 | 0 | 1 |
| 1453 | 9312456 | 237 | 1190 | 30 | 3 | 3 |
| 1454 | 9312457 | 233 | 980 | 30 | 2 | 3 |
| 1455 | 9312458 | 202 | 639 | 8 | 0 | 2 |
| 1456 | 9312459 | 208 | 1151 | 21 | 1 | 2 |
| 1457 | 9312460 | 248 | 947 | 16 | 3 | 2 |
| 1458 | 9312461 | 140 | 662 | 11 | 2 | 1 |
| 1459 | 9312462 | 201 | 948 | 24 | 2 | 3 |
| 1460 | 9312463 | 204 | 1027 | 18 | 1 | 2 |
| 1461 | 9312464 | 195 | 937 | 15 | 3 | 1 |
| 1462 | 9312465 | 231 | 1128 | 24 | 2 | 2 |
| 1463 | 9312466 | 187 | 870 | 17 | 2 | 2 |
| 1464 | 9312467 | 201 | 1132 | 30 | 5 | 3 |
| 1465 | 9312468 | 258 | 1357 | 33 | 1 | 3 |
| 1466 | 9312469 | 178 | 862 | 13 | 4 | 1 |
| 1467 | 9312470 | 201 | 798 | 16 | 1 | 1 |
| 1468 | 9312471 | 227 | 1207 | 34 | 1 | 3 |
| 1469 | 9312472 | 163 | 796 | 12 | 2 | 0 |
| 1470 | 9312473 | 164 | 748 | 15 | 3 | 2 |
| 1471 | 9312474 | 152 | 670 | 12 | 1 | 1 |
| 1472 | 9312475 | 220 | 1389 | 17 | 3 | 2 |
| 1473 | 9312476 | 192 | 1100 | 14 | 1 | 3 |
| 1474 | 9312477 | 203 | 1136 | 26 | 1 | 3 |
| 1475 | 9312478 | 186 | 745 | 15 | 2 | 3 |
| 1476 | 9312479 | 245 | 1289 | 32 | 1 | 1 |
| 1477 | 9312480 | 233 | 1260 | 21 | 1 | 0 |
| 1478 | 9312481 | 220 | 966 | 31 | 3 | 3 |
| 1479 | 9312482 | 206 | 1052 | 29 | 5 | 1 |
| 1480 | 9312483 | 234 | 1309 | 20 | 6 | 0 |
| 1481 | 9312484 | 223 | 1133 | 17 | 8 | 2 |
| 1482 | 9312485 | 174 | 808 | 10 | 3 | 1 |
| 1483 | 9312486 | 205 | 909 | 15 | 2 | 2 |
| 1484 | 9312487 | 227 | 982 | 15 | 0 | 2 |
| 1485 | 9312488 | 265 | 1441 | 28 | 4 | 1 |
| 1486 | 9312489 | 177 | 780 | 5 | 4 | 3 |
| 1487 | 9312490 | 209 | 1177 | 36 | 2 | 3 |
| 1488 | 9312491 | 215 | 905 | 23 | 5 | 4 |
| 1489 | 9312492 | 193 | 1006 | 14 | 5 | 2 |
| 1490 | 9312493 | 208 | 905 | 24 | 0 | 5 |
| 1491 | 9312494 | 228 | 889 | 20 | 0 | 3 |
| 1492 | 9312495 | 210 | 640 | 17 | 4 | 3 |
| 1493 | 9312496 | 221 | 1051 | 12 | 3 | 2 |
| 1494 | 9312497 | 200 | 907 | 14 | 2 | 2 |
| 1495 | 9312498 | 231 | 1046 | 12 | 4 | 2 |
| 1496 | 9312499 | 201 | 1127 | 20 | 2 | 2 |
| 1497 | 9312500 | 198 | 778 | 13 | 3 | 2 |
| 1498 | 9312501 | 196 | 842 | 12 | 2 | 1 |
| 1499 | 9312502 | 204 | 819 | 23 | 4 | 4 |
| 1500 | 9312503 | 223 | 1058 | 14 | 2 | 1 |
| 1501 | 9312504 | 262 | 1505 | 26 | 4 | 3 |
| 1502 | 9312505 | 208 | 1048 | 15 | 4 | 1 |
| 1503 | 9312506 | 177 | 751 | 16 | 0 | 1 |
| 1504 | 9312507 | 227 | 869 | 31 | 4 | 4 |
| 1505 | 9312508 | 204 | 1016 | 11 | 2 | 2 |
| 1506 | 9312509 | 218 | 959 | 23 | 6 | 2 |
| 1507 | 9312510 | 187 | 710 | 11 | 2 | 2 |
| 1508 | 9312511 | 246 | 1226 | 23 | 1 | 1 |
| 1509 | 9312512 | 179 | 665 | 10 | 4 | 1 |
| 1510 | 9312513 | 170 | 909 | 25 | 0 | 1 |
| 1511 | 9312514 | 203 | 881 | 25 | 7 | 2 |
| 1512 | 9312515 | 225 | 987 | 24 | 4 | 0 |
| 1513 | 9312516 | 194 | 792 | 17 | 4 | 3 |
| 1514 | 9312517 | 212 | 967 | 12 | 8 | 2 |
| 1515 | 9312518 | 226 | 1130 | 28 | 3 | 1 |
| 1516 | 9312519 | 199 | 759 | 18 | 3 | 2 |
| 1517 | 9312520 | 232 | 1163 | 31 | 3 | 2 |
| 1518 | 9312521 | 274 | 1471 | 27 | 7 | 5 |
| 1519 | 9312522 | 260 | 1130 | 30 | 3 | 3 |
| 1520 | 9312523 | 183 | 798 | 12 | 1 | 3 |
| 1521 | 9312524 | 240 | 1169 | 31 | 1 | 1 |
| 1522 | 9312525 | 210 | 924 | 19 | 3 | 0 |
| 1523 | 9312526 | 187 | 824 | 17 | 3 | 2 |
| 1524 | 9312527 | 270 | 1242 | 27 | 2 | 3 |
| 1525 | 9312528 | 183 | 834 | 20 | 4 | 3 |
| 1526 | 9312529 | 216 | 1124 | 21 | 1 | 1 |
| 1527 | 9312530 | 190 | 936 | 22 | 1 | 2 |
| 1528 | 9312531 | 231 | 760 | 21 | 5 | 1 |
| 1529 | 9312532 | 199 | 792 | 15 | 1 | 1 |
| 1530 | 9312533 | 239 | 1212 | 25 | 5 | 3 |
| 1531 | 9312534 | 215 | 1196 | 25 | 4 | 1 |
| 1532 | 9312535 | 173 | 694 | 20 | 3 | 3 |
| 1533 | 9312536 | 208 | 1054 | 33 | 1 | 4 |
| 1534 | 9312537 | 182 | 677 | 13 | 3 | 2 |
| 1535 | 9312538 | 218 | 1125 | 19 | 6 | 2 |
| 1536 | 9312539 | 189 | 703 | 18 | 6 | 2 |
| 1537 | 9312540 | 169 | 642 | 13 | 1 | 2 |
| 1538 | 9312541 | 212 | 996 | 13 | 10 | 1 |
| 1539 | 9312542 | 200 | 641 | 14 | 4 | 4 |
| 1540 | 9312543 | 206 | 916 | 19 | 2 | 3 |
| 1541 | 9312544 | 200 | 648 | 19 | 3 | 4 |
| 1542 | 9312545 | 182 | 844 | 21 | 2 | 2 |
| 1543 | 9312546 | 259 | 1203 | 26 | 4 | 2 |
| 1544 | 9312547 | 175 | 590 | 9 | 2 | 3 |
| 1545 | 9312548 | 141 | 557 | 6 | 2 | 1 |
| 1546 | 9312549 | 234 | 1282 | 31 | 2 | 3 |
| 1547 | 9312550 | 181 | 603 | 14 | 5 | 2 |
| 1548 | 9312551 | 225 | 1203 | 25 | 0 | 1 |
| 1549 | 9312552 | 231 | 1208 | 19 | 4 | 1 |
| 1550 | 9312553 | 204 | 1026 | 21 | 1 | 2 |
| 1551 | 9312554 | 236 | 1179 | 18 | 2 | 2 |
| 1552 | 9312555 | 231 | 1299 | 22 | 0 | 2 |
| 1553 | 9312556 | 183 | 921 | 24 | 2 | 1 |
| 1554 | 9312557 | 191 | 782 | 21 | 4 | 2 |
| 1555 | 9312558 | 202 | 1013 | 21 | 0 | 1 |
| 1556 | 9312559 | 188 | 964 | 17 | 2 | 2 |
| 1557 | 9312560 | 202 | 925 | 19 | 2 | 1 |
| 1558 | 9312561 | 195 | 745 | 19 | 8 | 3 |
| 1559 | 9312562 | 188 | 1007 | 16 | 2 | 1 |
| 1560 | 9312563 | 176 | 861 | 11 | 2 | 1 |
| 1561 | 9312564 | 211 | 1195 | 27 | 2 | 3 |
| 1562 | 9312565 | 247 | 942 | 16 | 1 | 1 |
| 1563 | 9312566 | 213 | 1041 | 15 | 3 | 3 |
| 1564 | 9312567 | 233 | 1265 | 21 | 3 | 1 |
| 1565 | 9312568 | 217 | 1223 | 19 | 3 | 2 |
| 1566 | 9312569 | 195 | 1198 | 15 | 2 | 2 |
| 1567 | 9312570 | 201 | 1049 | 18 | 5 | 2 |
| 1568 | 9312571 | 197 | 907 | 8 | 1 | 0 |
| 1569 | 9312572 | 196 | 891 | 11 | 4 | 0 |
| 1570 | 9312573 | 206 | 1073 | 19 | 4 | 0 |
| 1571 | 9312574 | 213 | 1165 | 20 | 8 | 3 |
| 1572 | 9312575 | 231 | 1316 | 23 | 11 | 1 |
| 1573 | 9312576 | 215 | 1110 | 15 | 1 | 1 |
| 1574 | 9312577 | 225 | 1099 | 30 | 2 | 3 |
| 1575 | 9312578 | 177 | 623 | 9 | 2 | 1 |
| 1576 | 9312579 | 213 | 938 | 17 | 5 | 4 |
| 1577 | 9312580 | 196 | 982 | 18 | 2 | 2 |
| 1578 | 9312581 | 181 | 914 | 19 | 2 | 2 |
| 1579 | 9312582 | 219 | 843 | 17 | 4 | 1 |
| 1580 | 9312583 | 208 | 976 | 28 | 2 | 3 |
| 1581 | 9312584 | 178 | 633 | 15 | 0 | 4 |
| 1582 | 9312585 | 255 | 1514 | 29 | 4 | 3 |
| 1583 | 9312586 | 190 | 973 | 19 | 2 | 3 |
| 1584 | 9312587 | 222 | 1036 | 13 | 5 | 3 |
| 1585 | 9312588 | 189 | 646 | 12 | 2 | 1 |
| 1586 | 9312589 | 195 | 805 | 16 | 7 | 3 |
| 1587 | 9312590 | 254 | 1326 | 24 | 4 | 1 |
| 1588 | 9312591 | 190 | 900 | 21 | 2 | 2 |
| 1589 | 9312592 | 252 | 1313 | 19 | 2 | 1 |
| 1590 | 9312593 | 249 | 956 | 35 | 2 | 5 |
| 1591 | 9312594 | 210 | 1053 | 24 | 4 | 3 |
| 1592 | 9312595 | 155 | 580 | 14 | 3 | 1 |
| 1593 | 9312596 | 196 | 1010 | 22 | 1 | 3 |
| 1594 | 9312597 | 208 | 974 | 15 | 2 | 3 |
| 1595 | 9312598 | 185 | 788 | 12 | 4 | 1 |
| 1596 | 9312599 | 210 | 948 | 13 | 7 | 0 |
| 1597 | 9312600 | 188 | 911 | 16 | 6 | 1 |
| 1598 | 9312601 | 177 | 666 | 17 | 4 | 2 |
| 1599 | 9312602 | 160 | 535 | 10 | 2 | 2 |
| 1600 | 9312603 | 187 | 739 | 17 | 4 | 4 |
| 1601 | 9312604 | 215 | 1037 | 16 | 4 | 2 |
| 1602 | 9312605 | 185 | 747 | 11 | 4 | 4 |
| 1603 | 9312606 | 205 | 1013 | 18 | 5 | 1 |
| 1604 | 9312607 | 226 | 1024 | 18 | 9 | 4 |
| 1605 | 9312608 | 194 | 916 | 15 | 7 | 3 |
| 1606 | 9312609 | 184 | 789 | 13 | 2 | 1 |
| 1607 | 9312610 | 190 | 824 | 14 | 7 | 2 |
| 1608 | 9312611 | 197 | 1016 | 18 | 3 | 2 |
| 1609 | 9312612 | 201 | 729 | 8 | 3 | 2 |
| 1610 | 9312613 | 166 | 551 | 13 | 4 | 2 |
| 1611 | 9312614 | 225 | 1014 | 14 | 6 | 3 |
| 1612 | 9312615 | 197 | 1067 | 25 | 6 | 3 |
| 1613 | 9312616 | 187 | 762 | 19 | 6 | 2 |
| 1614 | 9312617 | 194 | 747 | 14 | 1 | 3 |
| 1615 | 9312618 | 239 | 1138 | 19 | 4 | 1 |
| 1616 | 9312619 | 235 | 1085 | 21 | 7 | 3 |
| 1617 | 9312620 | 206 | 765 | 18 | 3 | 1 |
| 1618 | 9312621 | 184 | 796 | 14 | 2 | 3 |
| 1619 | 9312622 | 237 | 1271 | 20 | 1 | 2 |
| 1620 | 9312623 | 216 | 1155 | 26 | 2 | 2 |
| 1621 | 9312624 | 230 | 965 | 20 | 7 | 4 |
| 1622 | 9312625 | 209 | 998 | 26 | 0 | 2 |
| 1623 | 9312626 | 236 | 897 | 20 | 1 | 3 |
| 1624 | 9312627 | 217 | 1140 | 19 | 2 | 2 |
| 1625 | 9312628 | 172 | 671 | 19 | 0 | 3 |
| 1626 | 9312629 | 227 | 1260 | 30 | 4 | 3 |
| 1627 | 9312630 | 194 | 764 | 17 | 2 | 1 |
| 1628 | 9312631 | 172 | 700 | 13 | 4 | 2 |
| 1629 | 9312632 | 169 | 692 | 11 | 2 | 3 |
| 1630 | 9312633 | 208 | 924 | 20 | 7 | 3 |
| 1631 | 9312634 | 188 | 813 | 23 | 1 | 2 |
| 1632 | 9312635 | 153 | 727 | 20 | 4 | 2 |
| 1633 | 9312636 | 141 | 426 | 6 | 0 | 1 |
| 1634 | 9312637 | 172 | 510 | 11 | 0 | 2 |
| 1635 | 9312638 | 207 | 927 | 18 | 0 | 2 |
| 1636 | 9312639 | 216 | 1131 | 17 | 0 | 1 |
| 1637 | 9312640 | 220 | 945 | 14 | 4 | 2 |
| 1638 | 9312641 | 201 | 834 | 14 | 4 | 2 |
| 1639 | 9312642 | 196 | 736 | 16 | 1 | 2 |
| 1640 | 9312643 | 289 | 1260 | 30 | 8 | 2 |
| 1641 | 9312644 | 218 | 783 | 11 | 11 | 1 |
| 1642 | 9312645 | 240 | 1264 | 28 | 3 | 2 |
| 1643 | 9312646 | 183 | 794 | 17 | 1 | 1 |
| 1644 | 9312647 | 188 | 848 | 17 | 3 | 2 |
| 1645 | 9312648 | 194 | 998 | 14 | 1 | 2 |
| 1646 | 9312649 | 185 | 901 | 17 | 1 | 1 |
| 1647 | 9312650 | 224 | 1247 | 15 | 5 | 2 |
| 1648 | 9312651 | 205 | 1092 | 23 | 8 | 1 |
| 1649 | 9312652 | 194 | 939 | 10 | 3 | 1 |
| 1650 | 9312653 | 253 | 1594 | 35 | 1 | 3 |
| 1651 | 9312654 | 165 | 767 | 10 | 8 | 0 |
| 1652 | 9312655 | 203 | 1036 | 16 | 1 | 1 |
| 1653 | 9312656 | 191 | 802 | 20 | 1 | 3 |
| 1654 | 9312657 | 183 | 603 | 11 | 0 | 3 |
| 1655 | 9312658 | 212 | 943 | 29 | 3 | 1 |
| 1656 | 9312659 | 190 | 1174 | 17 | 4 | 1 |
| 1657 | 9312660 | 189 | 870 | 17 | 7 | 2 |
| 1658 | 9312661 | 259 | 1446 | 22 | 7 | 1 |
| 1659 | 9312662 | 189 | 887 | 19 | 0 | 1 |
| 1660 | 9312663 | 208 | 1178 | 23 | 4 | 2 |
| 1661 | 9312664 | 220 | 1310 | 29 | 5 | 3 |
| 1662 | 9312665 | 193 | 1004 | 15 | 9 | 1 |
| 1663 | 9312666 | 238 | 1495 | 31 | 2 | 1 |
| 1664 | 9312667 | 178 | 765 | 14 | 0 | 4 |
| 1665 | 9312668 | 260 | 1263 | 26 | 5 | 2 |
| 1666 | 9312669 | 194 | 678 | 14 | 2 | 3 |
| 1667 | 9312670 | 198 | 902 | 17 | 1 | 2 |
| 1668 | 9312671 | 231 | 993 | 22 | 3 | 4 |
| 1669 | 9312672 | 242 | 1415 | 22 | 2 | 4 |
| 1670 | 9312673 | 217 | 975 | 23 | 4 | 2 |
| 1671 | 9312674 | 219 | 939 | 13 | 2 | 2 |
| 1672 | 9312675 | 167 | 710 | 15 | 3 | 1 |
| 1673 | 9312676 | 175 | 803 | 8 | 6 | 1 |
| 1674 | 9312677 | 210 | 1033 | 10 | 1 | 2 |
| 1675 | 9312678 | 199 | 1052 | 18 | 3 | 1 |
| 1676 | 9312679 | 201 | 860 | 6 | 2 | 2 |
| 1677 | 9312680 | 235 | 1076 | 35 | 4 | 4 |
| 1678 | 9312681 | 212 | 970 | 12 | 5 | 2 |
| 1679 | 9312682 | 224 | 1025 | 19 | 2 | 3 |
| 1680 | 9312683 | 179 | 658 | 12 | 4 | 2 |
| 1681 | 9312684 | 178 | 516 | 13 | 1 | 3 |
| 1682 | 9312685 | 200 | 870 | 20 | 12 | 3 |
| 1683 | 9312686 | 212 | 936 | 24 | 0 | 3 |
| 1684 | 9312687 | 175 | 749 | 23 | 1 | 2 |
| 1685 | 9312688 | 165 | 596 | 14 | 3 | 3 |
| 1686 | 9312689 | 199 | 1120 | 21 | 3 | 1 |
| 1687 | 9312690 | 213 | 875 | 17 | 2 | 3 |
| 1688 | 9312691 | 196 | 886 | 11 | 5 | 1 |
| 1689 | 9312692 | 191 | 761 | 15 | 7 | 1 |
| 1690 | 9312693 | 179 | 694 | 13 | 3 | 2 |
| 1691 | 9312694 | 215 | 972 | 25 | 2 | 3 |
| 1692 | 9312695 | 197 | 880 | 18 | 5 | 2 |
| 1693 | 9312696 | 222 | 885 | 20 | 2 | 3 |
| 1694 | 9312697 | 253 | 1254 | 20 | 4 | 1 |
| 1695 | 9312698 | 164 | 675 | 12 | 6 | 2 |
| 1696 | 9312699 | 214 | 943 | 22 | 2 | 5 |
| 1697 | 9312700 | 230 | 903 | 21 | 0 | 3 |
| 1698 | 9312701 | 216 | 1077 | 23 | 5 | 2 |
| 1699 | 9312702 | 198 | 1079 | 27 | 3 | 0 |
| 1700 | 9312703 | 216 | 1121 | 21 | 4 | 1 |
| 1701 | 9312704 | 216 | 1049 | 21 | 3 | 3 |
| 1702 | 9312705 | 223 | 1006 | 12 | 2 | 3 |
| 1703 | 9312706 | 191 | 875 | 18 | 3 | 3 |
| 1704 | 9312707 | 227 | 1080 | 13 | 6 | 2 |
| 1705 | 9312708 | 194 | 846 | 22 | 3 | 2 |
| 1706 | 9312709 | 201 | 954 | 22 | 4 | 2 |
| 1707 | 9312710 | 216 | 1219 | 27 | 4 | 2 |
| 1708 | 9312711 | 217 | 1068 | 14 | 4 | 3 |
| 1709 | 9312712 | 229 | 1256 | 22 | 1 | 2 |
| 1710 | 9312713 | 220 | 1134 | 19 | 3 | 4 |
| 1711 | 9312714 | 230 | 1058 | 17 | 6 | 4 |
| 1712 | 9312715 | 198 | 825 | 18 | 1 | 3 |
| 1713 | 9312716 | 177 | 891 | 14 | 3 | 3 |
| 1714 | 9312717 | 194 | 901 | 10 | 1 | 1 |
| 1715 | 9312718 | 191 | 806 | 13 | 3 | 3 |
| 1716 | 9312719 | 201 | 872 | 27 | 2 | 2 |
| 1717 | 9312720 | 230 | 988 | 28 | 4 | 3 |
| 1718 | 9312721 | 164 | 711 | 8 | 2 | 2 |
| 1719 | 9312722 | 212 | 1054 | 24 | 5 | 2 |
| 1720 | 9312723 | 165 | 562 | 7 | 0 | 3 |
| 1721 | 9312724 | 203 | 960 | 20 | 1 | 2 |
| 1722 | 9312725 | 171 | 665 | 17 | 2 | 2 |
| 1723 | 9312726 | 225 | 1173 | 21 | 3 | 3 |
| 1724 | 9312727 | 185 | 800 | 12 | 3 | 2 |
| 1725 | 9312728 | 207 | 1041 | 29 | 3 | 4 |
| 1726 | 9312729 | 222 | 1110 | 30 | 9 | 2 |
| 1727 | 9312730 | 192 | 923 | 18 | 2 | 2 |
| 1728 | 9312731 | 224 | 951 | 20 | 2 | 3 |
| 1729 | 9312732 | 185 | 961 | 13 | 2 | 1 |
| 1730 | 9312733 | 188 | 978 | 19 | 2 | 0 |
| 1731 | 9312734 | 195 | 1025 | 15 | 2 | 1 |
| 1732 | 9312735 | 181 | 731 | 19 | 4 | 3 |
| 1733 | 9312736 | 219 | 1144 | 22 | 6 | 3 |
| 1734 | 9312737 | 186 | 960 | 18 | 1 | 2 |
| 1735 | 9312738 | 194 | 943 | 19 | 3 | 1 |
| 1736 | 9312739 | 180 | 875 | 17 | 1 | 2 |
| 1737 | 9312740 | 209 | 1274 | 22 | 2 | 3 |
| 1738 | 9312741 | 219 | 1090 | 20 | 4 | 1 |
| 1739 | 9312742 | 202 | 812 | 19 | 5 | 1 |
| 1740 | 9312743 | 212 | 1108 | 15 | 6 | 2 |
| 1741 | 9312744 | 229 | 1197 | 21 | 3 | 1 |
| 1742 | 9312745 | 160 | 586 | 9 | 4 | 1 |
| 1743 | 9312746 | 204 | 1041 | 19 | 1 | 2 |
| 1744 | 9312747 | 211 | 1183 | 25 | 9 | 1 |
| 1745 | 9312748 | 204 | 1010 | 20 | 3 | 0 |
| 1746 | 9312749 | 201 | 863 | 23 | 3 | 2 |
| 1747 | 9312750 | 181 | 950 | 21 | 3 | 2 |
| 1748 | 9312751 | 203 | 1111 | 18 | 5 | 1 |
| 1749 | 9312752 | 202 | 1139 | 16 | 4 | 2 |
| 1750 | 9312753 | 212 | 973 | 10 | 5 | 1 |
| 1751 | 9312754 | 238 | 1182 | 22 | 7 | 1 |
| 1752 | 9312755 | 248 | 1031 | 16 | 0 | 3 |
| 1753 | 9312756 | 236 | 875 | 31 | 2 | 4 |
| 1754 | 9312757 | 206 | 809 | 13 | 2 | 3 |
| 1755 | 9312758 | 208 | 882 | 20 | 4 | 2 |
| 1756 | 9312759 | 197 | 640 | 8 | 2 | 4 |
| 1757 | 9312760 | 243 | 1285 | 24 | 4 | 2 |
| 1758 | 9312761 | 178 | 600 | 11 | 1 | 4 |
| 1759 | 9312762 | 185 | 711 | 20 | 1 | 3 |
| 1760 | 9312763 | 262 | 1555 | 27 | 2 | 2 |
| 1761 | 9312764 | 199 | 934 | 14 | 5 | 2 |
| 1762 | 9312765 | 188 | 822 | 19 | 1 | 3 |
| 1763 | 9312766 | 165 | 625 | 12 | 1 | 2 |
| 1764 | 9312767 | 223 | 1238 | 30 | 4 | 3 |
| 1765 | 9312768 | 196 | 692 | 5 | 1 | 2 |
| 1766 | 9312769 | 203 | 879 | 20 | 3 | 2 |
| 1767 | 9312770 | 176 | 895 | 15 | 2 | 2 |
| 1768 | 9312771 | 209 | 1195 | 26 | 6 | 1 |
| 1769 | 9312772 | 226 | 1273 | 27 | 8 | 1 |
| 1770 | 9312773 | 187 | 946 | 14 | 2 | 3 |
| 1771 | 9312774 | 210 | 1018 | 22 | 4 | 1 |
| 1772 | 9312775 | 162 | 603 | 5 | 9 | 1 |
| 1773 | 9312776 | 172 | 608 | 17 | 2 | 2 |
| 1774 | 9312777 | 166 | 679 | 13 | 2 | 0 |
| 1775 | 9312778 | 207 | 905 | 17 | 3 | 1 |
| 1776 | 9312779 | 197 | 699 | 8 | 5 | 3 |
| 1777 | 9312780 | 185 | 615 | 13 | 1 | 2 |
| 1778 | 9312781 | 175 | 726 | 16 | 2 | 2 |
| 1779 | 9312782 | 207 | 922 | 15 | 1 | 0 |
| 1780 | 9312783 | 207 | 832 | 13 | 3 | 2 |
| 1781 | 9312784 | 166 | 805 | 12 | 3 | 1 |
| 1782 | 9312785 | 184 | 740 | 15 | 0 | 1 |
| 1783 | 9312786 | 221 | 906 | 31 | 7 | 5 |
| 1784 | 9312787 | 198 | 807 | 21 | 4 | 2 |
| 1785 | 9312788 | 228 | 926 | 25 | 2 | 4 |
| 1786 | 9312789 | 238 | 1303 | 30 | 1 | 4 |
| 1787 | 9312790 | 226 | 938 | 21 | 2 | 2 |
| 1788 | 9312791 | 202 | 1109 | 14 | 4 | 2 |
| 1789 | 9312792 | 221 | 1164 | 16 | 2 | 3 |
| 1790 | 9312793 | 229 | 1166 | 21 | 4 | 2 |
| 1791 | 9312794 | 189 | 985 | 13 | 3 | 4 |
| 1792 | 9312795 | 228 | 1080 | 22 | 4 | 1 |
| 1793 | 9312796 | 205 | 863 | 22 | 2 | 3 |
| 1794 | 9312797 | 217 | 988 | 25 | 1 | 2 |
| 1795 | 9312798 | 211 | 997 | 14 | 2 | 1 |
| 1796 | 9312799 | 230 | 938 | 13 | 2 | 2 |
| 1797 | 9312800 | 233 | 1209 | 14 | 2 | 1 |
| 1798 | 9312801 | 211 | 947 | 26 | 3 | 0 |
| 1799 | 9312802 | 226 | 1010 | 17 | 5 | 1 |
| 1800 | 9312803 | 198 | 894 | 18 | 7 | 3 |
| 1801 | 9312804 | 170 | 768 | 10 | 4 | 1 |
| 1802 | 9312805 | 196 | 842 | 19 | 2 | 1 |
| 1803 | 9312806 | 182 | 551 | 8 | 2 | 3 |
| 1804 | 9312807 | 201 | 930 | 20 | 3 | 2 |
| 1805 | 9312808 | 265 | 1437 | 31 | 1 | 3 |
| 1806 | 9312809 | 203 | 1126 | 16 | 7 | 3 |
| 1807 | 9312810 | 215 | 795 | 19 | 1 | 4 |
| 1808 | 9312811 | 304 | 1710 | 26 | 3 | 4 |
| 1809 | 9312812 | 187 | 750 | 17 | 0 | 4 |
| 1810 | 9312813 | 214 | 1177 | 22 | 3 | 3 |
| 1811 | 9312814 | 223 | 1083 | 21 | 7 | 2 |
| 1812 | 9312815 | 206 | 1057 | 17 | 2 | 2 |
| 1813 | 9312816 | 196 | 605 | 20 | 0 | 5 |
| 1814 | 9312817 | 215 | 841 | 21 | 5 | 1 |
| 1815 | 9312818 | 228 | 1210 | 24 | 7 | 2 |
| 1816 | 9312819 | 203 | 952 | 21 | 10 | 1 |
| 1817 | 9312820 | 208 | 1194 | 22 | 3 | 2 |
| 1818 | 9312821 | 207 | 892 | 25 | 3 | 2 |
| 1819 | 9312822 | 171 | 551 | 14 | 4 | 2 |
| 1820 | 9312823 | 201 | 909 | 23 | 2 | 1 |
| 1821 | 9312824 | 191 | 947 | 19 | 3 | 1 |
| 1822 | 9312825 | 228 | 1152 | 32 | 6 | 4 |
| 1823 | 9312826 | 123 | 441 | 7 | 1 | 2 |
| 1824 | 9312827 | 187 | 882 | 11 | 3 | 0 |
| 1825 | 9312828 | 196 | 922 | 14 | 3 | 2 |
| 1826 | 9312829 | 203 | 941 | 21 | 7 | 2 |
| 1827 | 9312830 | 220 | 1087 | 27 | 0 | 2 |
| 1828 | 9312831 | 240 | 1336 | 23 | 7 | 2 |
| 1829 | 9312832 | 202 | 992 | 15 | 8 | 2 |
| 1830 | 9312833 | 189 | 1130 | 24 | 1 | 1 |
| 1831 | 9312834 | 214 | 1214 | 22 | 1 | 2 |
| 1832 | 9312835 | 192 | 870 | 16 | 4 | 2 |
| 1833 | 9312836 | 195 | 999 | 15 | 1 | 1 |
| 1834 | 9312837 | 205 | 1080 | 12 | 3 | 2 |
| 1835 | 9312838 | 187 | 1176 | 19 | 2 | 1 |
| 1836 | 9312839 | 202 | 801 | 18 | 4 | 3 |
| 1837 | 9312840 | 270 | 1623 | 27 | 1 | 2 |
| 1838 | 9312841 | 242 | 1195 | 25 | 6 | 1 |
| 1839 | 9312842 | 188 | 862 | 14 | 4 | 1 |
| 1840 | 9312843 | 220 | 991 | 17 | 2 | 2 |
| 1841 | 9312844 | 230 | 1210 | 22 | 3 | 2 |
| 1842 | 9312845 | 214 | 1017 | 24 | 4 | 3 |
| 1843 | 9312846 | 201 | 926 | 16 | 2 | 3 |
| 1844 | 9312847 | 220 | 945 | 16 | 0 | 2 |
| 1845 | 9312848 | 213 | 1049 | 28 | 1 | 3 |
| 1846 | 9312849 | 295 | 1376 | 35 | 4 | 3 |
| 1847 | 9312850 | 176 | 593 | 15 | 2 | 2 |
| 1848 | 9312851 | 191 | 912 | 21 | 5 | 0 |
| 1849 | 9312852 | 195 | 975 | 17 | 1 | 1 |
| 1850 | 9312853 | 190 | 847 | 10 | 5 | 2 |
| 1851 | 9312854 | 190 | 738 | 13 | 4 | 2 |
| 1852 | 9312855 | 236 | 1179 | 25 | 2 | 0 |
| 1853 | 9312856 | 188 | 636 | 14 | 6 | 2 |
| 1854 | 9312857 | 120 | 282 | 9 | 3 | 2 |
| 1855 | 9312858 | 251 | 1063 | 30 | 4 | 5 |
| 1856 | 9312859 | 256 | 1387 | 21 | 3 | 1 |
| 1857 | 9312860 | 203 | 957 | 17 | 1 | 2 |
| 1858 | 9312861 | 190 | 923 | 27 | 4 | 2 |
| 1859 | 9312862 | 197 | 918 | 26 | 2 | 2 |
| 1860 | 9312863 | 198 | 930 | 20 | 2 | 2 |
| 1861 | 9312864 | 196 | 993 | 19 | 5 | 3 |
| 1862 | 9312865 | 194 | 949 | 14 | 0 | 1 |
| 1863 | 9312866 | 194 | 646 | 18 | 2 | 4 |
| 1864 | 9312867 | 198 | 897 | 21 | 2 | 2 |
| 1865 | 9312868 | 211 | 918 | 16 | 6 | 2 |
| 1866 | 9312869 | 230 | 997 | 21 | 2 | 1 |
| 1867 | 9312870 | 206 | 1120 | 18 | 7 | 0 |
| 1868 | 9312871 | 186 | 760 | 19 | 6 | 3 |
| 1869 | 9312872 | 200 | 678 | 17 | 4 | 3 |
| 1870 | 9312873 | 224 | 1260 | 19 | 10 | 3 |
| 1871 | 9312874 | 211 | 832 | 24 | 4 | 3 |
| 1872 | 9312875 | 231 | 1070 | 24 | 6 | 4 |
| 1873 | 9312876 | 245 | 1167 | 22 | 2 | 2 |
| 1874 | 9312877 | 177 | 742 | 12 | 2 | 1 |
| 1875 | 9312878 | 180 | 602 | 13 | 4 | 2 |
| 1876 | 9312879 | 203 | 900 | 17 | 1 | 2 |
| 1877 | 9312880 | 236 | 1014 | 20 | 4 | 2 |
| 1878 | 9312881 | 237 | 851 | 18 | 1 | 3 |
| 1879 | 9312882 | 234 | 1071 | 19 | 1 | 1 |
| 1880 | 9312883 | 200 | 838 | 8 | 2 | 3 |
| 1881 | 9312884 | 217 | 932 | 17 | 2 | 1 |
| 1882 | 9312885 | 212 | 916 | 17 | 4 | 2 |
| 1883 | 9312886 | 180 | 693 | 10 | 3 | 2 |
| 1884 | 9312887 | 181 | 706 | 5 | 2 | 2 |
| 1885 | 9312888 | 193 | 954 | 12 | 2 | 2 |
| 1886 | 9312889 | 237 | 1328 | 29 | 4 | 2 |
| 1887 | 9312890 | 183 | 777 | 16 | 3 | 2 |
| 1888 | 9312891 | 213 | 1278 | 32 | 1 | 2 |
| 1889 | 9312892 | 216 | 807 | 10 | 4 | 1 |
| 1890 | 9312893 | 209 | 1118 | 25 | 1 | 1 |
| 1891 | 9312894 | 191 | 957 | 20 | 1 | 2 |
| 1892 | 9312895 | 223 | 649 | 14 | 0 | 2 |
| 1893 | 9312896 | 200 | 996 | 18 | 2 | 3 |
| 1894 | 9312897 | 190 | 754 | 16 | 5 | 3 |
| 1895 | 9312898 | 202 | 838 | 22 | 1 | 5 |
| 1896 | 9312899 | 221 | 1036 | 14 | 1 | 1 |
| 1897 | 9312900 | 237 | 1090 | 22 | 2 | 1 |
| 1898 | 9312901 | 189 | 803 | 19 | 1 | 2 |
| 1899 | 9312902 | 222 | 1082 | 24 | 3 | 3 |
| 1900 | 9312903 | 228 | 1191 | 25 | 2 | 2 |
| 1901 | 9312904 | 154 | 620 | 13 | 2 | 2 |
| 1902 | 9312905 | 258 | 1441 | 32 | 10 | 1 |
| 1903 | 9312906 | 200 | 908 | 27 | 2 | 3 |
| 1904 | 9312907 | 173 | 1020 | 16 | 1 | 2 |
| 1905 | 9312908 | 198 | 994 | 21 | 1 | 1 |
| 1906 | 9312909 | 185 | 884 | 17 | 1 | 3 |
| 1907 | 9312910 | 203 | 973 | 17 | 3 | 2 |
| 1908 | 9312911 | 225 | 1383 | 21 | 4 | 2 |
| 1909 | 9312912 | 208 | 1109 | 22 | 5 | 4 |
| 1910 | 9312913 | 186 | 876 | 21 | 4 | 3 |
| 1911 | 9312914 | 187 | 886 | 15 | 9 | 1 |
| 1912 | 9312915 | 190 | 830 | 12 | 2 | 0 |
| 1913 | 9312916 | 219 | 1205 | 21 | 1 | 1 |
| 1914 | 9312917 | 248 | 1190 | 25 | 2 | 3 |
| 1915 | 9312918 | 169 | 795 | 16 | 3 | 1 |
| 1916 | 9312919 | 220 | 1358 | 22 | 1 | 2 |
| 1917 | 9312920 | 216 | 1195 | 19 | 7 | 1 |
| 1918 | 9312921 | 190 | 824 | 11 | 4 | 1 |
| 1919 | 9312922 | 208 | 1346 | 18 | 4 | 1 |
| 1920 | 9312923 | 195 | 1070 | 19 | 11 | 2 |
| 1921 | 9312924 | 212 | 1273 | 12 | 8 | 3 |
| 1922 | 9312925 | 185 | 1044 | 23 | 8 | 2 |
| 1923 | 9312926 | 207 | 1202 | 12 | 6 | 1 |
| 1924 | 9312927 | 188 | 680 | 11 | 6 | 2 |
| 1925 | 9312928 | 237 | 1417 | 18 | 1 | 1 |
| 1926 | 9312929 | 236 | 1249 | 35 | 4 | 2 |
| 1927 | 9312930 | 237 | 1172 | 27 | 9 | 1 |
| 1928 | 9312931 | 241 | 1277 | 25 | 0 | 3 |
| 1929 | 9312932 | 206 | 951 | 25 | 3 | 3 |
| 1930 | 9312933 | 214 | 1055 | 22 | 4 | 2 |
| 1931 | 9312934 | 197 | 896 | 12 | 1 | 3 |
| 1932 | 9312935 | 196 | 761 | 14 | 3 | 3 |
| 1933 | 9312936 | 176 | 968 | 17 | 2 | 1 |
| 1934 | 9312937 | 214 | 1001 | 24 | 2 | 2 |
| 1935 | 9312938 | 178 | 638 | 14 | 2 | 3 |
| 1936 | 9312939 | 198 | 766 | 19 | 3 | 2 |
| 1937 | 9312940 | 228 | 1085 | 11 | 3 | 1 |
| 1938 | 9312941 | 234 | 1223 | 27 | 4 | 2 |
| 1939 | 9312942 | 203 | 945 | 26 | 8 | 2 |
| 1940 | 9312943 | 192 | 819 | 19 | 2 | 2 |
| 1941 | 9312944 | 200 | 968 | 12 | 1 | 1 |
| 1942 | 9312945 | 211 | 1007 | 24 | 5 | 1 |
| 1943 | 9312946 | 205 | 836 | 17 | 1 | 3 |
| 1944 | 9312947 | 184 | 605 | 10 | 3 | 2 |
| 1945 | 9312948 | 223 | 902 | 19 | 1 | 2 |
| 1946 | 9312949 | 182 | 700 | 12 | 3 | 2 |
| 1947 | 9312950 | 194 | 960 | 18 | 4 | 1 |
| 1948 | 9312951 | 191 | 847 | 14 | 4 | 2 |
| 1949 | 9312952 | 174 | 601 | 12 | 1 | 3 |
| 1950 | 9312953 | 276 | 1336 | 34 | 1 | 3 |
| 1951 | 9312954 | 230 | 1187 | 34 | 1 | 2 |
| 1952 | 9312955 | 171 | 670 | 11 | 1 | 2 |
| 1953 | 9312956 | 197 | 973 | 15 | 1 | 1 |
| 1954 | 9312957 | 213 | 998 | 19 | 7 | 3 |
| 1955 | 9312958 | 199 | 991 | 25 | 5 | 1 |
| 1956 | 9312959 | 248 | 1367 | 34 | 1 | 2 |
| 1957 | 9312960 | 228 | 940 | 30 | 3 | 2 |
| 1958 | 9312961 | 268 | 1152 | 19 | 1 | 1 |
| 1959 | 9312962 | 213 | 1097 | 21 | 1 | 1 |
| 1960 | 9312963 | 190 | 857 | 20 | 4 | 1 |
| 1961 | 9312964 | 295 | 1433 | 44 | 0 | 3 |
| 1962 | 9312965 | 179 | 740 | 16 | 1 | 2 |
| 1963 | 9312966 | 166 | 677 | 12 | 6 | 3 |
| 1964 | 9312967 | 172 | 602 | 9 | 5 | 3 |
| 1965 | 9312968 | 212 | 830 | 11 | 1 | 3 |
| 1966 | 9312969 | 199 | 863 | 30 | 5 | 2 |
| 1967 | 9312970 | 232 | 1027 | 30 | 2 | 3 |
| 1968 | 9312971 | 182 | 695 | 9 | 2 | 2 |
| 1969 | 9312972 | 225 | 1152 | 8 | 0 | 1 |
| 1970 | 9312973 | 202 | 967 | 24 | 6 | 3 |
| 1971 | 9312974 | 242 | 1323 | 25 | 1 | 3 |
| 1972 | 9312975 | 216 | 1033 | 41 | 4 | 2 |
| 1973 | 9312976 | 188 | 903 | 14 | 4 | 0 |
| 1974 | 9312977 | 173 | 791 | 4 | 3 | 2 |
| 1975 | 9312978 | 241 | 929 | 22 | 2 | 2 |
| 1976 | 9312979 | 211 | 916 | 14 | 0 | 2 |
| 1977 | 9312980 | 220 | 911 | 25 | 1 | 3 |
| 1978 | 9312981 | 236 | 1127 | 27 | 5 | 1 |
| 1979 | 9312982 | 162 | 575 | 13 | 2 | 4 |
| 1980 | 9312983 | 218 | 1355 | 25 | 3 | 1 |
| 1981 | 9312984 | 192 | 938 | 20 | 3 | 3 |
| 1982 | 9312985 | 213 | 942 | 18 | 1 | 2 |
| 1983 | 9312986 | 183 | 770 | 18 | 2 | 1 |
| 1984 | 9312987 | 201 | 679 | 15 | 0 | 3 |
| 1985 | 9312988 | 223 | 1036 | 18 | 3 | 4 |
| 1986 | 9312989 | 241 | 1243 | 25 | 0 | 4 |
| 1987 | 9312990 | 179 | 663 | 9 | 1 | 2 |
| 1988 | 9312991 | 182 | 772 | 10 | 4 | 3 |
| 1989 | 9312992 | 239 | 933 | 25 | 4 | 3 |
| 1990 | 9312993 | 191 | 1003 | 13 | 3 | 1 |
| 1991 | 9312994 | 222 | 856 | 19 | 0 | 3 |
| 1992 | 9312995 | 168 | 846 | 12 | 1 | 3 |
| 1993 | 9312996 | 195 | 778 | 14 | 0 | 2 |
| 1994 | 9312997 | 217 | 887 | 16 | 2 | 3 |
| 1995 | 9312998 | 199 | 1032 | 21 | 4 | 2 |
| 1996 | 9312999 | 248 | 1215 | 26 | 0 | 2 |
| 1997 | 9313000 | 195 | 841 | 15 | 11 | 2 |
| 1998 | 9313001 | 190 | 963 | 18 | 3 | 3 |
| 1999 | 9313002 | 243 | 1200 | 24 | 2 | 2 |
| 2000 | 9313003 | 195 | 1132 | 16 | 5 | 1 |
| 2001 | 9313004 | 214 | 1284 | 21 | 2 | 3 |
| 2002 | 9313005 | 261 | 1509 | 25 | 1 | 4 |
| 2003 | 9313006 | 195 | 951 | 15 | 2 | 3 |
| 2004 | 9313007 | 185 | 981 | 20 | 1 | 2 |
| 2005 | 9313008 | 177 | 708 | 9 | 0 | 1 |
| 2006 | 9313009 | 212 | 808 | 17 | 5 | 2 |
| 2007 | 9313010 | 186 | 1037 | 21 | 2 | 0 |
| 2008 | 9313011 | 247 | 1045 | 24 | 4 | 3 |
| 2009 | 9313012 | 188 | 1058 | 14 | 2 | 2 |
| 2010 | 9313013 | 192 | 889 | 14 | 4 | 3 |
| 2011 | 9313014 | 260 | 1385 | 34 | 2 | 3 |
| 2012 | 9313015 | 216 | 829 | 23 | 13 | 5 |
| 2013 | 9313016 | 242 | 1245 | 29 | 3 | 2 |
| 2014 | 9313017 | 192 | 957 | 24 | 1 | 3 |
| 2015 | 9313018 | 206 | 1048 | 21 | 4 | 2 |
| 2016 | 9313019 | 196 | 905 | 15 | 0 | 4 |
| 2017 | 9313020 | 195 | 847 | 15 | 1 | 4 |
| 2018 | 9313021 | 220 | 1060 | 30 | 4 | 4 |
| 2019 | 9313022 | 236 | 1143 | 17 | 3 | 2 |
| 2020 | 9313023 | 220 | 1008 | 13 | 4 | 3 |
| 2021 | 9313024 | 188 | 925 | 23 | 1 | 3 |
| 2022 | 9313025 | 206 | 837 | 12 | 5 | 3 |
| 2023 | 9313026 | 210 | 1028 | 30 | 5 | 3 |
| 2024 | 9313027 | 188 | 945 | 19 | 3 | 3 |
| 2025 | 9313028 | 153 | 667 | 7 | 5 | 0 |
| 2026 | 9313029 | 203 | 861 | 18 | 0 | 1 |
| 2027 | 9313030 | 178 | 633 | 6 | 4 | 2 |
| 2028 | 9313031 | 150 | 605 | 8 | 3 | 1 |
| 2029 | 9313032 | 191 | 884 | 20 | 3 | 4 |
| 2030 | 9313033 | 215 | 806 | 14 | 0 | 2 |
| 2031 | 9313034 | 215 | 1008 | 18 | 5 | 1 |
| 2032 | 9313035 | 193 | 956 | 22 | 6 | 3 |
| 2033 | 9313036 | 172 | 819 | 14 | 4 | 2 |
| 2034 | 9313037 | 254 | 1509 | 33 | 0 | 3 |
| 2035 | 9313038 | 173 | 819 | 16 | 2 | 2 |
| 2036 | 9313039 | 230 | 1180 | 17 | 4 | 1 |
| 2037 | 9313040 | 186 | 642 | 12 | 6 | 1 |
| 2038 | 9313041 | 255 | 1316 | 37 | 0 | 3 |
| 2039 | 9313042 | 232 | 1117 | 20 | 3 | 1 |
| 2040 | 9313043 | 229 | 959 | 17 | 6 | 2 |
| 2041 | 9313044 | 189 | 889 | 24 | 3 | 4 |
| 2042 | 9313045 | 265 | 1500 | 31 | 1 | 4 |
| 2043 | 9313046 | 196 | 947 | 24 | 1 | 2 |
| 2044 | 9313047 | 191 | 879 | 15 | 5 | 2 |
| 2045 | 9313048 | 217 | 1065 | 29 | 4 | 4 |
| 2046 | 9313049 | 229 | 946 | 23 | 6 | 4 |
| 2047 | 9313050 | 208 | 1022 | 27 | 3 | 2 |
| 2048 | 9313051 | 162 | 591 | 8 | 3 | 3 |
| 2049 | 9313052 | 220 | 1040 | 20 | 0 | 3 |
| 2050 | 9313053 | 181 | 894 | 12 | 1 | 1 |
| 2051 | 9313054 | 213 | 953 | 17 | 5 | 3 |
| 2052 | 9313055 | 205 | 815 | 19 | 1 | 2 |
| 2053 | 9313056 | 204 | 1064 | 14 | 2 | 2 |
| 2054 | 9313057 | 172 | 765 | 6 | 3 | 2 |
| 2055 | 9313058 | 229 | 1224 | 28 | 5 | 5 |
| 2056 | 9313059 | 206 | 849 | 25 | 5 | 3 |
| 2057 | 9313060 | 163 | 576 | 9 | 1 | 2 |
| 2058 | 9313061 | 186 | 701 | 14 | 1 | 2 |
| 2059 | 9313062 | 210 | 939 | 31 | 1 | 4 |
| 2060 | 9313063 | 195 | 917 | 10 | 2 | 3 |
| 2061 | 9313064 | 223 | 939 | 15 | 1 | 2 |
| 2062 | 9313065 | 185 | 605 | 16 | 2 | 4 |
| 2063 | 9313066 | 212 | 862 | 19 | 5 | 1 |
| 2064 | 9313067 | 209 | 725 | 12 | 3 | 2 |
| 2065 | 9313068 | 207 | 919 | 14 | 2 | 2 |
| 2066 | 9313069 | 193 | 1047 | 17 | 2 | 3 |
| 2067 | 9313070 | 234 | 1042 | 30 | 3 | 4 |
| 2068 | 9313071 | 188 | 1087 | 15 | 0 | 2 |
| 2069 | 9313072 | 197 | 946 | 14 | 2 | 2 |
| 2070 | 9313073 | 199 | 1052 | 23 | 1 | 2 |
| 2071 | 9313074 | 219 | 1031 | 21 | 7 | 2 |
| 2072 | 9313075 | 232 | 679 | 13 | 7 | 3 |
| 2073 | 9313076 | 167 | 395 | 5 | 0 | 1 |
| 2074 | 9313077 | 194 | 1139 | 9 | 2 | 0 |
| 2075 | 9313078 | 212 | 871 | 19 | 3 | 2 |
| 2076 | 9313079 | 239 | 1308 | 35 | 6 | 2 |
| 2077 | 9313080 | 181 | 703 | 16 | 7 | 4 |
| 2078 | 9313081 | 203 | 920 | 17 | 3 | 2 |
| 2079 | 9313082 | 187 | 689 | 20 | 1 | 3 |
| 2080 | 9313083 | 221 | 1054 | 23 | 4 | 3 |
| 2081 | 9313084 | 222 | 1085 | 29 | 0 | 1 |
| 2082 | 9313085 | 164 | 634 | 9 | 2 | 0 |
| 2083 | 9313086 | 204 | 1063 | 20 | 3 | 3 |
| 2084 | 9313087 | 221 | 1261 | 32 | 3 | 4 |
| 2085 | 9313088 | 195 | 1014 | 29 | 4 | 2 |
| 2086 | 9313089 | 180 | 777 | 13 | 4 | 0 |
| 2087 | 9313090 | 187 | 1047 | 11 | 2 | 0 |
| 2088 | 9313091 | 185 | 871 | 8 | 3 | 4 |
| 2089 | 9313092 | 212 | 1255 | 24 | 4 | 1 |
| 2090 | 9313093 | 222 | 1010 | 21 | 6 | 2 |
| 2091 | 9313094 | 185 | 1020 | 15 | 3 | 1 |
| 2092 | 9313095 | 201 | 1135 | 17 | 2 | 2 |
| 2093 | 9313096 | 184 | 1006 | 11 | 1 | 1 |
| 2094 | 9313097 | 228 | 1174 | 11 | 4 | 1 |
| 2095 | 9313098 | 225 | 1141 | 17 | 1 | 4 |
| 2096 | 9313099 | 244 | 1319 | 23 | 6 | 3 |
| 2097 | 9313100 | 177 | 589 | 5 | 3 | 1 |
| 2098 | 9313101 | 195 | 1129 | 14 | 3 | 3 |
| 2099 | 9313102 | 192 | 901 | 14 | 3 | 0 |
| 2100 | 9313103 | 218 | 1058 | 17 | 1 | 1 |
| 2101 | 9313104 | 209 | 1162 | 17 | 6 | 2 |
| 2102 | 9313105 | 177 | 700 | 6 | 3 | 1 |
| 2103 | 9313106 | 193 | 767 | 12 | 1 | 2 |
| 2104 | 9313107 | 245 | 1028 | 27 | 0 | 5 |
| 2105 | 9313108 | 235 | 1250 | 22 | 2 | 1 |
| 2106 | 9313109 | 241 | 1291 | 23 | 5 | 1 |
| 2107 | 9313110 | 194 | 900 | 20 | 2 | 1 |
| 2108 | 9313111 | 252 | 898 | 15 | 4 | 3 |
| 2109 | 9313112 | 227 | 1163 | 17 | 1 | 1 |
| 2110 | 9313113 | 208 | 1064 | 19 | 1 | 3 |
| 2111 | 9313114 | 201 | 873 | 14 | 6 | 3 |

## Throughput

- Turns simulated: 437474 (first play of each game)
- Aggregate: 375.1 turns/s over 1166.4s wall
- Per game thread: 62.6 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
