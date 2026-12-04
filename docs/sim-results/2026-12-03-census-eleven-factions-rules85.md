# Simulation: census-eleven-factions-rules85 (2026-12-03)

2112 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 6 threads, started 2026-12-03T01:35:20Z. Wall time 1198.4s.

Source checkout at run start: `041ab586abc4892be14a25a76272ac81044e73b6`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["./target/release/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9311003","--threads","6","--label","census-eleven-factions-rules85"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 202.3 / 199 / 128-327 |
| Win reason mix | VP hold 99.8%, Capitals 0.2% |
| Median end turn | 199 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 0.2% / 99.8% / 0.0% / 0.0% |
| Games reaching the World War era (any empire) | 2007 of 2112 (95.0%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 3116 / 565 / 2142 / 409 |
| Hold break rate | 18.1% of started; 20.9% of resolved (broken / (broken + completed)) |
| Hold wins | 2108 |
| First reach to win, turns (mean / median / min-max) | 10.5 / 9 / 9-78 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 206 |
| Wins by a team another team beat to its target | 165 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 2108 | 202.3 / 199 / 128-327 |
| Capitals | 4 | 212.0 / 209 / 187-252 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 137 | 6.5% |
| India | 152 | 7.2% |
| Byzantium | 235 | 11.1% |
| Germany | 218 | 10.3% |
| Celts | 326 | 15.4% |
| Mongols | 139 | 6.6% |
| Sparta | 94 | 4.5% |
| Athens | 349 | 16.5% |
| Aztecs | 212 | 10.0% |
| Egypt | 140 | 6.6% |
| Rome | 110 | 5.2% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 2108 | 99.8% |
| Conquest | 0 | 0.0% |
| Capitals | 4 | 0.2% |
| Turn limit | 0 | 0.0% |
| Draw | 0 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 137 | 8.9% |
| India | 1536 | 152 | 9.9% |
| Byzantium | 1536 | 235 | 15.3% |
| Germany | 1536 | 218 | 14.2% |
| Celts | 1536 | 326 | 21.2% |
| Mongols | 1536 | 139 | 9.0% |
| Sparta | 1536 | 94 | 6.1% |
| Athens | 1536 | 349 | 22.7% |
| Aztecs | 1536 | 212 | 13.8% |
| Egypt | 1536 | 140 | 9.1% |
| Rome | 1536 | 110 | 7.2% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2112 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 137 | 8.9% |
| India | Hard | 1536 | 152 | 9.9% |
| Byzantium | Hard | 1536 | 235 | 15.3% |
| Germany | Hard | 1536 | 218 | 14.2% |
| Celts | Hard | 1536 | 326 | 21.2% |
| Mongols | Hard | 1536 | 139 | 9.0% |
| Sparta | Hard | 1536 | 94 | 6.1% |
| Athens | Hard | 1536 | 349 | 22.7% |
| Aztecs | Hard | 1536 | 212 | 13.8% |
| Egypt | Hard | 1536 | 140 | 9.1% |
| Rome | Hard | 1536 | 110 | 7.2% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 57 | 3.7% | 118 | 152 | 178 | 211 | 256 |
| India | 1536 | 473 | 30.8% | 62 | 87 | 124 | 186 | 310 |
| Byzantium | 1536 | 1173 | 76.4% | 73 | 83 | 99 | 140 | 243 |
| Germany | 1536 | 312 | 20.3% | 102 | 135 | 170 | 209 | 264 |
| Celts | 1536 | 757 | 49.3% | 40 | 158 | 189 | 210 | 224 |
| Mongols | 1536 | 95 | 6.2% | 121 | 157 | 188 | 222 | 250 |
| Sparta | 1536 | 38 | 2.5% | 110 | 167 | 199 | 247 | 266 |
| Athens | 1536 | 450 | 29.3% | 113 | 158 | 183 | 229 | 255 |
| Aztecs | 1536 | 333 | 21.7% | 119 | 172 | 200 | 227 | 273 |
| Egypt | 1536 | 269 | 17.5% | 118 | 194 | 200 | 229 | 286 |
| Rome | 1536 | 34 | 2.2% | 122 | 149 | 190 | 240 | 297 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 254 | 201 | 254 | 210 | 37 | 42 | 0 | - | - | 599 | 185 | 9.6 | 0.5 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 0 | - | - | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 128 | 174 | 199 | 236 | 327 |
| Winning team VP | 5 | 10 | 11 | 13 | 17 |
| First Soldier completed (turn, per empire) | 6 | 8 | 12 | 53 | 237 |
| First Settler completed (turn, per empire) | 2 | 12 | 16 | 28 | 199 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 5 | 17 | 23 | 52 | 280 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16071 | 825 |
| First Settler completed | 14656 | 2240 |
| First city founded | 16896 | 0 |
| Second city founded | 15764 | 1132 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 3111 |
| 1 | 1943 |
| 2 | 1770 |
| 3 | 1609 |
| 4 | 1510 |
| 5 | 1168 |
| 6 | 1104 |
| 7 | 882 |
| 8 | 702 |
| 9 | 545 |
| 10 | 1198 |
| 11 | 789 |
| 12 | 334 |
| 13 | 142 |
| 14 | 65 |
| 15 | 15 |
| 16 | 8 |
| 17 | 1 |

## End state

- Average game length: 202.3 turns
- Average cities per empire: 4.30
- Average techs per empire: 25.38
- Average eliminations per game: 2.15

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2112 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.5056** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 8619 | 544 | 6.3% | 51.0% | 25.8% |
| Wide | 4237 | 1372 | 32.4% | 25.1% | 65.0% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 33 | 2 | 6.1% | 0.2% | 0.1% |
| Economic | 1077 | 148 | 13.7% | 6.4% | 7.0% |
| Generalist | 2930 | 46 | 1.6% | 17.3% | 2.2% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 16.1% / 3.7% (1962) | n/a / n/a (0) | 15.5% / 10.0% (31) | 24.8% / 6.2% (844) | 84.7% / 2.5% (1796) |
| Wide | 80.2% / 3.7% (1962) | — | n/a / n/a (0) | 67.9% / 6.4% (32) | 64.4% / 4.6% (782) | 95.9% / 0.7% (1659) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 74.5% / 10.0% (31) | 25.7% / 6.4% (32) | n/a / n/a (0) | — | 72.2% / 0.0% (9) | 92.3% / 4.2% (28) |
| Economic | 69.0% / 6.2% (844) | 31.0% / 4.6% (782) | n/a / n/a (0) | 27.8% / 0.0% (9) | — | 92.1% / 1.6% (701) |
| Generalist | 12.8% / 2.5% (1796) | 3.4% / 0.7% (1659) | n/a / n/a (0) | 3.6% / 4.2% (28) | 6.2% / 1.6% (701) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 16 / 507 | 107 / 538 | 0 / 0 | 0 / 0 | 14 / 194 | 0 / 297 |
| India | 57 / 817 | 94 / 350 | 0 / 0 | 0 / 0 | 0 / 13 | 1 / 356 |
| Byzantium | 19 / 406 | 188 / 547 | 0 / 0 | 0 / 4 | 26 / 198 | 2 / 381 |
| Germany | 47 / 648 | 152 / 482 | 0 / 0 | 0 / 0 | 14 / 83 | 5 / 323 |
| Celts | 49 / 506 | 265 / 645 | 0 / 0 | 0 / 2 | 11 / 109 | 1 / 274 |
| Mongols | 99 / 1183 | 39 / 85 | 0 / 0 | 0 / 0 | 1 / 16 | 0 / 252 |
| Sparta | 54 / 1315 | 21 / 85 | 0 / 0 | 1 / 25 | 13 / 48 | 5 / 63 |
| Athens | 45 / 457 | 240 / 538 | 0 / 0 | 1 / 1 | 36 / 133 | 27 / 407 |
| Aztecs | 37 / 595 | 155 / 464 | 0 / 0 | 0 / 0 | 15 / 124 | 5 / 353 |
| Egypt | 30 / 808 | 100 / 465 | 0 / 0 | 0 / 1 | 10 / 119 | 0 / 143 |
| Rome | 91 / 1377 | 11 / 38 | 0 / 0 | 0 / 0 | 8 / 40 | 0 / 81 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 6.

- insufficient evidence: 6 under-sampled matchups; 2112 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 29270/2112 | 13.859 | 2112/2112 (100.0%) |
| Peace offers | 129605/2112 | 61.366 | 2112/2112 (100.0%) |
| Peace agreements | 22114/2112 | 10.471 | 2109/2112 (99.9%) |
| Battles | 2018522/2112 | 955.740 | 2112/2112 (100.0%) |
| City captures | 38391/2112 | 18.178 | 2112/2112 (100.0%) |
| Settler captures | 6219/2112 | 2.945 | 1909/2112 (90.4%) |
| Eliminations | 4533/2112 | 2.146 | 2017/2112 (95.5%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 15018/16896 | 15018/16896 | 5906/2112 |
| Faction goals | 7134/16896 | 7134/16896 | 3018/2112 |
| Era objectives | 46862/16896 | 46862/16896 | 11925/2112 |
| Capitals taken | 4288/16896 | 4288/16896 | 2290/2112 |
| Total VP | 73302/16896 | 73302/16896 | 23139/2112 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 122/1323 (9.2%) | 0 |
| Tied leaders (winner in set) | 505/789 (64.0%) | 0 |
| Any leader set | 627/2112 (29.7%) | 0 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 14929/16896 | 7 | 38 | 46 | 52 | 195 | -1.2 (2112) |
| Medieval | 14678/16896 | 36 | 67 | 75 | 96 | 205 | -5.2 (2112) |
| Renaissance | 14100/16896 | 87 | 107 | 118 | 136 | 243 | -7.4 (2112) |
| Industrial | 12168/16896 | 95 | 132 | 154 | 176 | 267 | -14.7 (2110) |
| Machine Age | 7698/16896 | 138 | 165 | 184 | 205 | 299 | -7.1 (1942) |
| World War | 7176/16896 | 141 | 168 | 186 | 206 | 299 | -6.8 (1939) |
| Modern | 1309/16896 | 171 | 198 | 221 | 253 | 295 | -3.7 (484) |
| Future | 161/16896 | 186 | 212 | 245 | 277 | 321 | -1.0 (82) |

Research idle turns (techs left, no research set): 4032, of which stalled (two or more in a row): 1.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16795/16896 | 8 | 3276 BC | 6000 BC |
| Ancient | Bronze Working | 14942/16896 | 16 | 2449 BC | 3300 BC |
| Ancient | Masonry | 16887/16896 | 14 | 2656 BC | 3000 BC |
| Ancient | Currency | 15011/16896 | 46 | 201 BC | 600 BC |
| Ancient | Writing | 15509/16896 | 34 | 801 BC | 3200 BC |
| Classical | Mathematics | 15097/16896 | 41 | 451 BC | 300 BC |
| Classical | Engineering | 14846/16896 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15720/16896 | 29 | 1104 BC | 1200 BC |
| Classical | Code of Laws | 14763/16896 | 71 | 830 AD | 1754 BC |
| Classical | Philosophy | 14681/16896 | 71 | 830 AD | 500 BC |
| Medieval | Feudalism | 14719/16896 | 80 | 1100 AD | n/a |
| Medieval | Machinery | 14782/16896 | 64 | 620 AD | n/a |
| Medieval | Chivalry | 13342/16896 | 90 | 1400 AD | n/a |
| Medieval | Education | 14207/16896 | 113 | 1630 AD | 1088 AD |
| Medieval | Crop Rotation | 14143/16896 | 117 | 1670 AD | n/a |
| Renaissance | Gunpowder | 14605/16896 | 89 | 1370 AD | n/a |
| Renaissance | Metallurgy | 14385/16896 | 106 | 1560 AD | n/a |
| Renaissance | Military Engineering | 14440/16896 | 102 | 1520 AD | n/a |
| Renaissance | Banking | 13196/16896 | 142 | 1813 AD | 1397 AD |
| Renaissance | Printing Press | 12252/16896 | 153 | 1854 AD | 1440 AD |
| Industrial | Rifling | 13430/16896 | 137 | 1794 AD | n/a |
| Industrial | Military Science | 13661/16896 | 128 | 1761 AD | n/a |
| Industrial | Ballistics | 12865/16896 | 145 | 1824 AD | n/a |
| Industrial | Industrialization | 12539/16896 | 150 | 1842 AD | 1769 AD |
| Industrial | Railways | 7715/16896 | 184 | 1907 AD | 1825 AD |
| Machine Age | Replaceable Parts | 11226/16896 | 162 | 1882 AD | 1800 AD |
| Machine Age | Combustion | 9632/16896 | 172 | 1893 AD | 1876 AD |
| Machine Age | Steel | 10459/16896 | 167 | 1887 AD | 1856 AD |
| Machine Age | Flight | 8601/16896 | 178 | 1900 AD | 1903 AD |
| Machine Age | Electricity | 8141/16896 | 182 | 1904 AD | 1879 AD |
| World War | Mass Mobilisation | 3286/16896 | 204 | 1934 AD | n/a |
| World War | Rocketry | 2621/16896 | 208 | 1939 AD | 1926 AD |
| World War | Armoured Warfare | 2092/16896 | 212 | 1945 AD | 1916 AD |
| World War | Air Power | 1863/16896 | 213 | 1947 AD | n/a |
| World War | Electronics | 5828/16896 | 192 | 1916 AD | n/a |
| Modern | Mechanised Warfare | 523/16896 | 227 | 1978 AD | n/a |
| Modern | Composite Armour | 453/16896 | 230 | 1986 AD | n/a |
| Modern | Guided Missiles | 652/16896 | 225 | 1974 AD | n/a |
| Modern | Jet Engines | 502/16896 | 222 | 1966 AD | 1939 AD |
| Modern | Green Revolution | 4113/16896 | 199 | 1926 AD | n/a |
| Future | Autonomous Systems | 127/16896 | 254 | 2030 AD | n/a |
| Future | Robotics | 273/16896 | 243 | 2014 AD | n/a |
| Future | Fusion Power | 648/16896 | 228 | 1981 AD | n/a |
| Future | Stealth Technology | 133/16896 | 247 | 2021 AD | n/a |
| Future | Recursive AI | 125/16896 | 256 | 2032 AD | n/a |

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
| 0 | 0.00 | 58.91 |
| 1 | 59.16 | 12.65 |
| 2 | 15.57 | 2.88 |
| 3 | 3.32 | 0.65 |
| 4 | 0.56 | 0.13 |
| 5 | 0.07 | 0.02 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 9311003 | 212 | 1183 | 27 | 5 | 1 |
| 1 | 9311004 | 189 | 783 | 4 | 7 | 0 |
| 2 | 9311005 | 200 | 849 | 15 | 3 | 2 |
| 3 | 9311006 | 207 | 1140 | 15 | 6 | 1 |
| 4 | 9311007 | 206 | 713 | 14 | 3 | 3 |
| 5 | 9311008 | 191 | 1028 | 24 | 2 | 2 |
| 6 | 9311009 | 174 | 776 | 19 | 3 | 2 |
| 7 | 9311010 | 182 | 839 | 14 | 1 | 3 |
| 8 | 9311011 | 154 | 498 | 14 | 4 | 4 |
| 9 | 9311012 | 188 | 669 | 9 | 7 | 2 |
| 10 | 9311013 | 181 | 982 | 15 | 3 | 1 |
| 11 | 9311014 | 163 | 616 | 12 | 4 | 3 |
| 12 | 9311015 | 197 | 883 | 22 | 0 | 3 |
| 13 | 9311016 | 175 | 868 | 16 | 1 | 4 |
| 14 | 9311017 | 168 | 691 | 10 | 8 | 1 |
| 15 | 9311018 | 188 | 861 | 16 | 3 | 1 |
| 16 | 9311019 | 183 | 622 | 10 | 2 | 2 |
| 17 | 9311020 | 188 | 938 | 13 | 4 | 1 |
| 18 | 9311021 | 217 | 1154 | 25 | 6 | 3 |
| 19 | 9311022 | 223 | 1140 | 11 | 3 | 2 |
| 20 | 9311023 | 224 | 949 | 20 | 4 | 2 |
| 21 | 9311024 | 187 | 867 | 19 | 5 | 2 |
| 22 | 9311025 | 208 | 568 | 8 | 7 | 3 |
| 23 | 9311026 | 211 | 1006 | 19 | 4 | 2 |
| 24 | 9311027 | 177 | 702 | 13 | 1 | 2 |
| 25 | 9311028 | 212 | 908 | 16 | 3 | 1 |
| 26 | 9311029 | 200 | 977 | 14 | 6 | 1 |
| 27 | 9311030 | 194 | 726 | 11 | 4 | 3 |
| 28 | 9311031 | 222 | 848 | 19 | 3 | 3 |
| 29 | 9311032 | 227 | 1031 | 25 | 3 | 1 |
| 30 | 9311033 | 221 | 944 | 21 | 0 | 3 |
| 31 | 9311034 | 173 | 808 | 8 | 2 | 3 |
| 32 | 9311035 | 192 | 1026 | 22 | 4 | 2 |
| 33 | 9311036 | 234 | 1270 | 23 | 6 | 0 |
| 34 | 9311037 | 237 | 1031 | 21 | 9 | 3 |
| 35 | 9311038 | 229 | 928 | 21 | 1 | 2 |
| 36 | 9311039 | 215 | 1125 | 14 | 2 | 1 |
| 37 | 9311040 | 186 | 770 | 23 | 6 | 4 |
| 38 | 9311041 | 227 | 1087 | 24 | 5 | 4 |
| 39 | 9311042 | 231 | 888 | 23 | 2 | 5 |
| 40 | 9311043 | 199 | 843 | 19 | 0 | 3 |
| 41 | 9311044 | 190 | 808 | 18 | 1 | 4 |
| 42 | 9311045 | 176 | 722 | 12 | 1 | 1 |
| 43 | 9311046 | 195 | 865 | 21 | 1 | 4 |
| 44 | 9311047 | 223 | 829 | 13 | 2 | 3 |
| 45 | 9311048 | 182 | 850 | 15 | 3 | 2 |
| 46 | 9311049 | 171 | 695 | 17 | 2 | 3 |
| 47 | 9311050 | 196 | 753 | 11 | 2 | 2 |
| 48 | 9311051 | 203 | 1068 | 25 | 0 | 2 |
| 49 | 9311052 | 182 | 719 | 22 | 0 | 2 |
| 50 | 9311053 | 204 | 980 | 21 | 1 | 1 |
| 51 | 9311054 | 176 | 613 | 10 | 0 | 2 |
| 52 | 9311055 | 184 | 1063 | 17 | 2 | 0 |
| 53 | 9311056 | 186 | 920 | 21 | 2 | 3 |
| 54 | 9311057 | 223 | 970 | 21 | 4 | 2 |
| 55 | 9311058 | 167 | 894 | 12 | 0 | 1 |
| 56 | 9311059 | 217 | 1085 | 18 | 0 | 0 |
| 57 | 9311060 | 215 | 1063 | 16 | 2 | 1 |
| 58 | 9311061 | 193 | 1052 | 24 | 1 | 1 |
| 59 | 9311062 | 203 | 1147 | 21 | 8 | 1 |
| 60 | 9311063 | 181 | 789 | 20 | 4 | 4 |
| 61 | 9311064 | 215 | 1359 | 13 | 3 | 2 |
| 62 | 9311065 | 247 | 1284 | 32 | 3 | 2 |
| 63 | 9311066 | 174 | 732 | 16 | 4 | 1 |
| 64 | 9311067 | 174 | 861 | 13 | 2 | 1 |
| 65 | 9311068 | 194 | 992 | 10 | 3 | 1 |
| 66 | 9311069 | 190 | 1069 | 13 | 4 | 2 |
| 67 | 9311070 | 189 | 1092 | 18 | 1 | 1 |
| 68 | 9311071 | 238 | 1173 | 10 | 1 | 2 |
| 69 | 9311072 | 202 | 1086 | 26 | 5 | 2 |
| 70 | 9311073 | 200 | 875 | 15 | 2 | 2 |
| 71 | 9311074 | 198 | 1282 | 15 | 1 | 0 |
| 72 | 9311075 | 211 | 1138 | 8 | 2 | 1 |
| 73 | 9311076 | 286 | 1441 | 33 | 5 | 2 |
| 74 | 9311077 | 298 | 1977 | 35 | 7 | 4 |
| 75 | 9311078 | 176 | 646 | 10 | 4 | 3 |
| 76 | 9311079 | 208 | 1254 | 26 | 1 | 2 |
| 77 | 9311080 | 168 | 909 | 16 | 3 | 2 |
| 78 | 9311081 | 202 | 1024 | 24 | 1 | 1 |
| 79 | 9311082 | 238 | 1267 | 24 | 6 | 3 |
| 80 | 9311083 | 183 | 766 | 19 | 2 | 3 |
| 81 | 9311084 | 276 | 1427 | 24 | 5 | 2 |
| 82 | 9311085 | 260 | 1218 | 26 | 1 | 3 |
| 83 | 9311086 | 211 | 957 | 18 | 3 | 3 |
| 84 | 9311087 | 238 | 975 | 23 | 4 | 2 |
| 85 | 9311088 | 236 | 1014 | 16 | 1 | 3 |
| 86 | 9311089 | 204 | 1287 | 14 | 2 | 1 |
| 87 | 9311090 | 213 | 955 | 18 | 4 | 2 |
| 88 | 9311091 | 276 | 1393 | 22 | 1 | 3 |
| 89 | 9311092 | 213 | 822 | 15 | 2 | 3 |
| 90 | 9311093 | 189 | 651 | 10 | 3 | 3 |
| 91 | 9311094 | 178 | 762 | 13 | 4 | 3 |
| 92 | 9311095 | 228 | 846 | 17 | 4 | 2 |
| 93 | 9311096 | 194 | 916 | 13 | 3 | 3 |
| 94 | 9311097 | 225 | 1028 | 24 | 1 | 3 |
| 95 | 9311098 | 201 | 881 | 14 | 2 | 3 |
| 96 | 9311099 | 180 | 797 | 22 | 3 | 2 |
| 97 | 9311100 | 207 | 812 | 20 | 6 | 3 |
| 98 | 9311101 | 188 | 724 | 14 | 2 | 3 |
| 99 | 9311102 | 240 | 1416 | 26 | 1 | 1 |
| 100 | 9311103 | 227 | 917 | 14 | 2 | 3 |
| 101 | 9311104 | 185 | 770 | 6 | 1 | 2 |
| 102 | 9311105 | 186 | 737 | 24 | 1 | 2 |
| 103 | 9311106 | 191 | 781 | 16 | 4 | 2 |
| 104 | 9311107 | 196 | 889 | 16 | 6 | 1 |
| 105 | 9311108 | 176 | 790 | 12 | 1 | 2 |
| 106 | 9311109 | 147 | 617 | 14 | 1 | 2 |
| 107 | 9311110 | 204 | 967 | 18 | 4 | 2 |
| 108 | 9311111 | 185 | 656 | 13 | 3 | 1 |
| 109 | 9311112 | 204 | 957 | 20 | 6 | 1 |
| 110 | 9311113 | 204 | 1102 | 10 | 5 | 1 |
| 111 | 9311114 | 245 | 1417 | 22 | 3 | 2 |
| 112 | 9311115 | 214 | 1156 | 19 | 1 | 4 |
| 113 | 9311116 | 213 | 997 | 19 | 1 | 1 |
| 114 | 9311117 | 174 | 763 | 7 | 2 | 3 |
| 115 | 9311118 | 198 | 697 | 17 | 3 | 5 |
| 116 | 9311119 | 202 | 1011 | 19 | 6 | 2 |
| 117 | 9311120 | 201 | 1328 | 30 | 1 | 2 |
| 118 | 9311121 | 235 | 1104 | 21 | 6 | 4 |
| 119 | 9311122 | 201 | 808 | 15 | 0 | 3 |
| 120 | 9311123 | 214 | 1159 | 25 | 4 | 2 |
| 121 | 9311124 | 216 | 1079 | 24 | 5 | 4 |
| 122 | 9311125 | 204 | 885 | 18 | 2 | 4 |
| 123 | 9311126 | 179 | 704 | 17 | 2 | 2 |
| 124 | 9311127 | 176 | 779 | 9 | 0 | 1 |
| 125 | 9311128 | 199 | 1025 | 18 | 0 | 3 |
| 126 | 9311129 | 191 | 760 | 17 | 1 | 2 |
| 127 | 9311130 | 212 | 963 | 14 | 0 | 3 |
| 128 | 9311131 | 185 | 864 | 23 | 3 | 2 |
| 129 | 9311132 | 185 | 889 | 13 | 5 | 3 |
| 130 | 9311133 | 164 | 576 | 13 | 2 | 3 |
| 131 | 9311134 | 241 | 1264 | 25 | 2 | 3 |
| 132 | 9311135 | 195 | 942 | 18 | 0 | 3 |
| 133 | 9311136 | 264 | 1356 | 24 | 0 | 2 |
| 134 | 9311137 | 191 | 892 | 20 | 0 | 3 |
| 135 | 9311138 | 178 | 849 | 20 | 1 | 1 |
| 136 | 9311139 | 198 | 854 | 23 | 0 | 2 |
| 137 | 9311140 | 240 | 892 | 15 | 0 | 4 |
| 138 | 9311141 | 193 | 918 | 18 | 3 | 1 |
| 139 | 9311142 | 184 | 854 | 18 | 1 | 1 |
| 140 | 9311143 | 187 | 885 | 15 | 2 | 2 |
| 141 | 9311144 | 189 | 878 | 14 | 1 | 2 |
| 142 | 9311145 | 199 | 971 | 14 | 3 | 3 |
| 143 | 9311146 | 197 | 830 | 27 | 1 | 4 |
| 144 | 9311147 | 220 | 1106 | 33 | 2 | 2 |
| 145 | 9311148 | 178 | 832 | 17 | 3 | 0 |
| 146 | 9311149 | 232 | 908 | 13 | 3 | 1 |
| 147 | 9311150 | 180 | 757 | 22 | 5 | 0 |
| 148 | 9311151 | 179 | 790 | 18 | 1 | 3 |
| 149 | 9311152 | 201 | 1075 | 18 | 2 | 2 |
| 150 | 9311153 | 186 | 895 | 20 | 0 | 3 |
| 151 | 9311154 | 179 | 984 | 16 | 3 | 1 |
| 152 | 9311155 | 225 | 1301 | 19 | 8 | 2 |
| 153 | 9311156 | 224 | 1068 | 24 | 4 | 3 |
| 154 | 9311157 | 186 | 1156 | 21 | 2 | 2 |
| 155 | 9311158 | 212 | 1092 | 23 | 2 | 0 |
| 156 | 9311159 | 170 | 769 | 10 | 2 | 0 |
| 157 | 9311160 | 196 | 1030 | 8 | 3 | 3 |
| 158 | 9311161 | 196 | 1142 | 24 | 3 | 3 |
| 159 | 9311162 | 188 | 796 | 7 | 2 | 2 |
| 160 | 9311163 | 190 | 1057 | 12 | 1 | 1 |
| 161 | 9311164 | 211 | 1195 | 16 | 3 | 3 |
| 162 | 9311165 | 230 | 1438 | 31 | 5 | 2 |
| 163 | 9311166 | 185 | 1023 | 17 | 1 | 3 |
| 164 | 9311167 | 232 | 1475 | 22 | 9 | 1 |
| 165 | 9311168 | 210 | 1121 | 22 | 1 | 2 |
| 166 | 9311169 | 191 | 1052 | 18 | 3 | 1 |
| 167 | 9311170 | 284 | 1737 | 22 | 0 | 3 |
| 168 | 9311171 | 200 | 833 | 20 | 3 | 2 |
| 169 | 9311172 | 161 | 781 | 11 | 0 | 2 |
| 170 | 9311173 | 192 | 816 | 22 | 3 | 2 |
| 171 | 9311174 | 225 | 962 | 17 | 2 | 3 |
| 172 | 9311175 | 188 | 808 | 20 | 4 | 3 |
| 173 | 9311176 | 213 | 907 | 12 | 1 | 3 |
| 174 | 9311177 | 206 | 996 | 19 | 3 | 1 |
| 175 | 9311178 | 195 | 975 | 23 | 2 | 1 |
| 176 | 9311179 | 264 | 1035 | 25 | 10 | 1 |
| 177 | 9311180 | 203 | 820 | 15 | 4 | 2 |
| 178 | 9311181 | 243 | 1322 | 25 | 1 | 2 |
| 179 | 9311182 | 204 | 927 | 17 | 3 | 2 |
| 180 | 9311183 | 183 | 794 | 17 | 3 | 1 |
| 181 | 9311184 | 176 | 810 | 19 | 2 | 2 |
| 182 | 9311185 | 211 | 907 | 23 | 0 | 2 |
| 183 | 9311186 | 175 | 570 | 10 | 1 | 1 |
| 184 | 9311187 | 174 | 797 | 15 | 4 | 1 |
| 185 | 9311188 | 206 | 932 | 15 | 5 | 2 |
| 186 | 9311189 | 252 | 1162 | 17 | 4 | 3 |
| 187 | 9311190 | 184 | 711 | 11 | 3 | 1 |
| 188 | 9311191 | 211 | 1027 | 27 | 4 | 2 |
| 189 | 9311192 | 178 | 715 | 19 | 4 | 2 |
| 190 | 9311193 | 190 | 711 | 10 | 2 | 3 |
| 191 | 9311194 | 198 | 717 | 11 | 1 | 3 |
| 192 | 9311195 | 221 | 1187 | 19 | 5 | 1 |
| 193 | 9311196 | 192 | 786 | 17 | 2 | 3 |
| 194 | 9311197 | 192 | 935 | 9 | 1 | 1 |
| 195 | 9311198 | 262 | 1411 | 28 | 2 | 3 |
| 196 | 9311199 | 208 | 975 | 25 | 5 | 3 |
| 197 | 9311200 | 208 | 947 | 13 | 4 | 3 |
| 198 | 9311201 | 198 | 838 | 22 | 8 | 1 |
| 199 | 9311202 | 197 | 764 | 20 | 7 | 2 |
| 200 | 9311203 | 184 | 988 | 18 | 4 | 2 |
| 201 | 9311204 | 204 | 1035 | 17 | 2 | 2 |
| 202 | 9311205 | 260 | 1354 | 40 | 11 | 4 |
| 203 | 9311206 | 195 | 896 | 22 | 2 | 4 |
| 204 | 9311207 | 215 | 1099 | 31 | 3 | 3 |
| 205 | 9311208 | 166 | 686 | 10 | 3 | 4 |
| 206 | 9311209 | 189 | 744 | 20 | 3 | 3 |
| 207 | 9311210 | 191 | 567 | 11 | 2 | 2 |
| 208 | 9311211 | 197 | 802 | 15 | 3 | 2 |
| 209 | 9311212 | 220 | 982 | 12 | 1 | 1 |
| 210 | 9311213 | 208 | 957 | 15 | 11 | 3 |
| 211 | 9311214 | 215 | 1131 | 27 | 5 | 4 |
| 212 | 9311215 | 177 | 613 | 11 | 1 | 2 |
| 213 | 9311216 | 180 | 611 | 20 | 3 | 4 |
| 214 | 9311217 | 234 | 1028 | 11 | 4 | 2 |
| 215 | 9311218 | 229 | 894 | 10 | 5 | 1 |
| 216 | 9311219 | 200 | 1007 | 30 | 2 | 4 |
| 217 | 9311220 | 193 | 1064 | 21 | 3 | 3 |
| 218 | 9311221 | 203 | 964 | 31 | 2 | 4 |
| 219 | 9311222 | 193 | 1148 | 18 | 4 | 2 |
| 220 | 9311223 | 217 | 1054 | 20 | 3 | 2 |
| 221 | 9311224 | 275 | 1438 | 33 | 5 | 2 |
| 222 | 9311225 | 190 | 1075 | 22 | 1 | 2 |
| 223 | 9311226 | 227 | 1138 | 22 | 5 | 2 |
| 224 | 9311227 | 206 | 976 | 22 | 2 | 2 |
| 225 | 9311228 | 212 | 866 | 19 | 2 | 3 |
| 226 | 9311229 | 176 | 854 | 11 | 3 | 1 |
| 227 | 9311230 | 193 | 783 | 14 | 3 | 3 |
| 228 | 9311231 | 276 | 1368 | 35 | 0 | 3 |
| 229 | 9311232 | 189 | 831 | 24 | 1 | 2 |
| 230 | 9311233 | 213 | 1110 | 17 | 2 | 2 |
| 231 | 9311234 | 167 | 643 | 14 | 3 | 2 |
| 232 | 9311235 | 229 | 1290 | 22 | 3 | 1 |
| 233 | 9311236 | 213 | 1159 | 35 | 1 | 3 |
| 234 | 9311237 | 209 | 938 | 15 | 2 | 1 |
| 235 | 9311238 | 205 | 994 | 19 | 1 | 2 |
| 236 | 9311239 | 186 | 888 | 14 | 4 | 1 |
| 237 | 9311240 | 190 | 980 | 16 | 2 | 2 |
| 238 | 9311241 | 169 | 880 | 15 | 2 | 1 |
| 239 | 9311242 | 182 | 575 | 11 | 7 | 1 |
| 240 | 9311243 | 202 | 942 | 16 | 3 | 1 |
| 241 | 9311244 | 198 | 930 | 13 | 1 | 2 |
| 242 | 9311245 | 207 | 876 | 16 | 1 | 1 |
| 243 | 9311246 | 191 | 1045 | 15 | 1 | 0 |
| 244 | 9311247 | 191 | 1017 | 11 | 2 | 1 |
| 245 | 9311248 | 198 | 864 | 14 | 4 | 1 |
| 246 | 9311249 | 194 | 795 | 27 | 5 | 3 |
| 247 | 9311250 | 227 | 1357 | 26 | 1 | 1 |
| 248 | 9311251 | 223 | 1193 | 23 | 1 | 1 |
| 249 | 9311252 | 194 | 997 | 21 | 3 | 2 |
| 250 | 9311253 | 233 | 1249 | 15 | 3 | 5 |
| 251 | 9311254 | 285 | 1912 | 26 | 2 | 2 |
| 252 | 9311255 | 185 | 817 | 20 | 3 | 1 |
| 253 | 9311256 | 183 | 1003 | 22 | 2 | 1 |
| 254 | 9311257 | 207 | 1142 | 20 | 4 | 1 |
| 255 | 9311258 | 188 | 1046 | 17 | 4 | 1 |
| 256 | 9311259 | 201 | 861 | 19 | 1 | 3 |
| 257 | 9311260 | 183 | 657 | 14 | 5 | 2 |
| 258 | 9311261 | 201 | 1007 | 18 | 4 | 2 |
| 259 | 9311262 | 234 | 1170 | 19 | 0 | 3 |
| 260 | 9311263 | 201 | 882 | 12 | 2 | 3 |
| 261 | 9311264 | 223 | 967 | 21 | 0 | 4 |
| 262 | 9311265 | 193 | 741 | 15 | 2 | 4 |
| 263 | 9311266 | 233 | 895 | 15 | 1 | 4 |
| 264 | 9311267 | 177 | 716 | 7 | 4 | 1 |
| 265 | 9311268 | 175 | 776 | 7 | 3 | 1 |
| 266 | 9311269 | 203 | 919 | 12 | 2 | 1 |
| 267 | 9311270 | 195 | 981 | 15 | 5 | 0 |
| 268 | 9311271 | 189 | 732 | 11 | 5 | 1 |
| 269 | 9311272 | 196 | 957 | 12 | 2 | 2 |
| 270 | 9311273 | 200 | 877 | 17 | 4 | 3 |
| 271 | 9311274 | 196 | 830 | 24 | 6 | 2 |
| 272 | 9311275 | 215 | 938 | 18 | 8 | 1 |
| 273 | 9311276 | 179 | 822 | 17 | 3 | 3 |
| 274 | 9311277 | 168 | 755 | 17 | 2 | 2 |
| 275 | 9311278 | 209 | 1053 | 24 | 5 | 3 |
| 276 | 9311279 | 189 | 752 | 11 | 2 | 2 |
| 277 | 9311280 | 200 | 831 | 15 | 3 | 2 |
| 278 | 9311281 | 200 | 1042 | 18 | 5 | 1 |
| 279 | 9311282 | 204 | 768 | 17 | 3 | 2 |
| 280 | 9311283 | 298 | 1991 | 48 | 8 | 3 |
| 281 | 9311284 | 242 | 1081 | 29 | 3 | 1 |
| 282 | 9311285 | 189 | 1034 | 16 | 5 | 2 |
| 283 | 9311286 | 283 | 1421 | 40 | 4 | 2 |
| 284 | 9311287 | 203 | 1257 | 20 | 4 | 2 |
| 285 | 9311288 | 239 | 1402 | 28 | 6 | 3 |
| 286 | 9311289 | 227 | 966 | 10 | 6 | 2 |
| 287 | 9311290 | 193 | 864 | 16 | 1 | 3 |
| 288 | 9311291 | 204 | 1032 | 21 | 1 | 2 |
| 289 | 9311292 | 180 | 836 | 11 | 5 | 1 |
| 290 | 9311293 | 214 | 1159 | 31 | 7 | 1 |
| 291 | 9311294 | 211 | 1193 | 29 | 3 | 0 |
| 292 | 9311295 | 221 | 1017 | 19 | 2 | 3 |
| 293 | 9311296 | 185 | 656 | 15 | 1 | 3 |
| 294 | 9311297 | 211 | 1183 | 15 | 4 | 3 |
| 295 | 9311298 | 192 | 954 | 19 | 3 | 4 |
| 296 | 9311299 | 216 | 901 | 17 | 1 | 2 |
| 297 | 9311300 | 225 | 793 | 27 | 2 | 3 |
| 298 | 9311301 | 203 | 959 | 19 | 2 | 3 |
| 299 | 9311302 | 245 | 661 | 19 | 3 | 3 |
| 300 | 9311303 | 170 | 654 | 9 | 1 | 1 |
| 301 | 9311304 | 190 | 555 | 13 | 2 | 3 |
| 302 | 9311305 | 198 | 934 | 12 | 5 | 3 |
| 303 | 9311306 | 208 | 1150 | 11 | 3 | 3 |
| 304 | 9311307 | 209 | 1018 | 16 | 2 | 4 |
| 305 | 9311308 | 180 | 901 | 17 | 2 | 1 |
| 306 | 9311309 | 157 | 660 | 11 | 2 | 2 |
| 307 | 9311310 | 200 | 921 | 23 | 2 | 3 |
| 308 | 9311311 | 179 | 690 | 21 | 2 | 3 |
| 309 | 9311312 | 191 | 943 | 17 | 1 | 3 |
| 310 | 9311313 | 194 | 794 | 13 | 2 | 4 |
| 311 | 9311314 | 212 | 893 | 18 | 1 | 1 |
| 312 | 9311315 | 178 | 796 | 10 | 1 | 1 |
| 313 | 9311316 | 205 | 1026 | 17 | 1 | 2 |
| 314 | 9311317 | 223 | 910 | 18 | 2 | 3 |
| 315 | 9311318 | 194 | 924 | 9 | 4 | 1 |
| 316 | 9311319 | 213 | 855 | 28 | 2 | 2 |
| 317 | 9311320 | 210 | 887 | 18 | 1 | 3 |
| 318 | 9311321 | 179 | 885 | 14 | 4 | 3 |
| 319 | 9311322 | 218 | 1125 | 21 | 2 | 3 |
| 320 | 9311323 | 206 | 910 | 14 | 3 | 0 |
| 321 | 9311324 | 189 | 1040 | 16 | 4 | 1 |
| 322 | 9311325 | 192 | 992 | 20 | 3 | 0 |
| 323 | 9311326 | 178 | 692 | 22 | 3 | 4 |
| 324 | 9311327 | 179 | 856 | 14 | 3 | 1 |
| 325 | 9311328 | 219 | 1158 | 22 | 2 | 1 |
| 326 | 9311329 | 205 | 1007 | 28 | 0 | 2 |
| 327 | 9311330 | 212 | 1051 | 22 | 5 | 3 |
| 328 | 9311331 | 216 | 1105 | 17 | 3 | 1 |
| 329 | 9311332 | 173 | 903 | 17 | 1 | 2 |
| 330 | 9311333 | 189 | 910 | 11 | 1 | 2 |
| 331 | 9311334 | 207 | 1043 | 20 | 6 | 3 |
| 332 | 9311335 | 237 | 1276 | 28 | 2 | 2 |
| 333 | 9311336 | 201 | 1021 | 15 | 0 | 1 |
| 334 | 9311337 | 177 | 666 | 22 | 3 | 2 |
| 335 | 9311338 | 216 | 1133 | 17 | 3 | 3 |
| 336 | 9311339 | 201 | 1219 | 18 | 6 | 2 |
| 337 | 9311340 | 207 | 1021 | 16 | 4 | 2 |
| 338 | 9311341 | 180 | 719 | 18 | 9 | 0 |
| 339 | 9311342 | 198 | 897 | 16 | 5 | 1 |
| 340 | 9311343 | 203 | 1164 | 18 | 1 | 2 |
| 341 | 9311344 | 174 | 971 | 19 | 3 | 3 |
| 342 | 9311345 | 245 | 1475 | 29 | 3 | 2 |
| 343 | 9311346 | 216 | 1227 | 20 | 2 | 2 |
| 344 | 9311347 | 196 | 969 | 20 | 3 | 2 |
| 345 | 9311348 | 192 | 763 | 19 | 5 | 4 |
| 346 | 9311349 | 198 | 873 | 7 | 2 | 1 |
| 347 | 9311350 | 190 | 857 | 13 | 0 | 3 |
| 348 | 9311351 | 203 | 761 | 22 | 6 | 3 |
| 349 | 9311352 | 185 | 847 | 13 | 3 | 2 |
| 350 | 9311353 | 213 | 938 | 18 | 3 | 3 |
| 351 | 9311354 | 312 | 1694 | 30 | 0 | 1 |
| 352 | 9311355 | 202 | 775 | 20 | 3 | 4 |
| 353 | 9311356 | 184 | 921 | 17 | 3 | 2 |
| 354 | 9311357 | 182 | 889 | 7 | 2 | 0 |
| 355 | 9311358 | 206 | 798 | 7 | 5 | 2 |
| 356 | 9311359 | 202 | 852 | 14 | 3 | 1 |
| 357 | 9311360 | 205 | 951 | 22 | 7 | 3 |
| 358 | 9311361 | 164 | 610 | 22 | 2 | 3 |
| 359 | 9311362 | 184 | 724 | 15 | 5 | 2 |
| 360 | 9311363 | 199 | 888 | 11 | 1 | 3 |
| 361 | 9311364 | 199 | 898 | 10 | 4 | 2 |
| 362 | 9311365 | 236 | 1302 | 20 | 4 | 3 |
| 363 | 9311366 | 173 | 657 | 15 | 5 | 2 |
| 364 | 9311367 | 189 | 873 | 13 | 2 | 1 |
| 365 | 9311368 | 180 | 825 | 10 | 5 | 2 |
| 366 | 9311369 | 174 | 845 | 14 | 1 | 1 |
| 367 | 9311370 | 208 | 807 | 19 | 2 | 1 |
| 368 | 9311371 | 156 | 582 | 10 | 2 | 1 |
| 369 | 9311372 | 183 | 668 | 15 | 8 | 4 |
| 370 | 9311373 | 174 | 763 | 8 | 1 | 0 |
| 371 | 9311374 | 169 | 751 | 12 | 3 | 2 |
| 372 | 9311375 | 208 | 1036 | 15 | 6 | 1 |
| 373 | 9311376 | 184 | 785 | 19 | 2 | 0 |
| 374 | 9311377 | 237 | 1144 | 26 | 2 | 4 |
| 375 | 9311378 | 239 | 1124 | 18 | 7 | 2 |
| 376 | 9311379 | 173 | 575 | 21 | 4 | 5 |
| 377 | 9311380 | 183 | 667 | 13 | 1 | 2 |
| 378 | 9311381 | 176 | 730 | 16 | 3 | 1 |
| 379 | 9311382 | 236 | 1244 | 27 | 2 | 2 |
| 380 | 9311383 | 196 | 863 | 12 | 2 | 2 |
| 381 | 9311384 | 182 | 871 | 13 | 1 | 2 |
| 382 | 9311385 | 185 | 772 | 16 | 1 | 2 |
| 383 | 9311386 | 218 | 915 | 14 | 5 | 3 |
| 384 | 9311387 | 208 | 1141 | 17 | 0 | 3 |
| 385 | 9311388 | 202 | 1078 | 16 | 3 | 1 |
| 386 | 9311389 | 200 | 1124 | 21 | 1 | 3 |
| 387 | 9311390 | 206 | 966 | 23 | 2 | 2 |
| 388 | 9311391 | 180 | 812 | 22 | 0 | 4 |
| 389 | 9311392 | 187 | 930 | 21 | 1 | 3 |
| 390 | 9311393 | 171 | 586 | 15 | 2 | 3 |
| 391 | 9311394 | 188 | 920 | 16 | 1 | 2 |
| 392 | 9311395 | 162 | 847 | 8 | 3 | 0 |
| 393 | 9311396 | 183 | 911 | 18 | 2 | 4 |
| 394 | 9311397 | 200 | 1100 | 19 | 2 | 3 |
| 395 | 9311398 | 208 | 976 | 26 | 0 | 4 |
| 396 | 9311399 | 183 | 982 | 24 | 1 | 3 |
| 397 | 9311400 | 187 | 830 | 14 | 3 | 3 |
| 398 | 9311401 | 231 | 1317 | 31 | 1 | 2 |
| 399 | 9311402 | 198 | 759 | 21 | 1 | 4 |
| 400 | 9311403 | 211 | 847 | 17 | 2 | 2 |
| 401 | 9311404 | 211 | 952 | 17 | 5 | 2 |
| 402 | 9311405 | 187 | 452 | 13 | 2 | 4 |
| 403 | 9311406 | 209 | 1320 | 21 | 2 | 3 |
| 404 | 9311407 | 209 | 766 | 25 | 5 | 3 |
| 405 | 9311408 | 181 | 865 | 14 | 5 | 2 |
| 406 | 9311409 | 189 | 867 | 21 | 3 | 2 |
| 407 | 9311410 | 216 | 831 | 23 | 1 | 1 |
| 408 | 9311411 | 169 | 856 | 19 | 4 | 2 |
| 409 | 9311412 | 221 | 1193 | 26 | 2 | 1 |
| 410 | 9311413 | 223 | 1107 | 22 | 2 | 1 |
| 411 | 9311414 | 196 | 1031 | 26 | 1 | 5 |
| 412 | 9311415 | 193 | 995 | 21 | 3 | 2 |
| 413 | 9311416 | 178 | 804 | 14 | 5 | 2 |
| 414 | 9311417 | 180 | 813 | 18 | 2 | 2 |
| 415 | 9311418 | 239 | 1323 | 27 | 3 | 0 |
| 416 | 9311419 | 192 | 1103 | 18 | 3 | 3 |
| 417 | 9311420 | 204 | 1073 | 18 | 6 | 1 |
| 418 | 9311421 | 192 | 863 | 14 | 4 | 3 |
| 419 | 9311422 | 184 | 761 | 26 | 3 | 3 |
| 420 | 9311423 | 203 | 1240 | 17 | 2 | 2 |
| 421 | 9311424 | 203 | 1120 | 10 | 6 | 1 |
| 422 | 9311425 | 213 | 1146 | 25 | 4 | 3 |
| 423 | 9311426 | 181 | 949 | 12 | 2 | 2 |
| 424 | 9311427 | 239 | 1125 | 29 | 3 | 2 |
| 425 | 9311428 | 223 | 1176 | 25 | 3 | 3 |
| 426 | 9311429 | 199 | 874 | 12 | 6 | 2 |
| 427 | 9311430 | 227 | 1156 | 28 | 4 | 3 |
| 428 | 9311431 | 201 | 1181 | 20 | 1 | 0 |
| 429 | 9311432 | 174 | 857 | 11 | 2 | 0 |
| 430 | 9311433 | 155 | 866 | 14 | 2 | 1 |
| 431 | 9311434 | 185 | 942 | 22 | 2 | 3 |
| 432 | 9311435 | 165 | 733 | 17 | 0 | 4 |
| 433 | 9311436 | 244 | 1179 | 34 | 1 | 4 |
| 434 | 9311437 | 227 | 1044 | 18 | 3 | 1 |
| 435 | 9311438 | 214 | 1129 | 30 | 4 | 3 |
| 436 | 9311439 | 194 | 861 | 9 | 5 | 3 |
| 437 | 9311440 | 247 | 1206 | 20 | 3 | 2 |
| 438 | 9311441 | 259 | 1119 | 29 | 3 | 4 |
| 439 | 9311442 | 231 | 1208 | 16 | 5 | 1 |
| 440 | 9311443 | 190 | 877 | 11 | 6 | 3 |
| 441 | 9311444 | 200 | 841 | 17 | 0 | 1 |
| 442 | 9311445 | 154 | 600 | 10 | 7 | 1 |
| 443 | 9311446 | 258 | 1531 | 26 | 4 | 3 |
| 444 | 9311447 | 193 | 921 | 17 | 2 | 2 |
| 445 | 9311448 | 208 | 908 | 25 | 11 | 3 |
| 446 | 9311449 | 236 | 1122 | 29 | 2 | 2 |
| 447 | 9311450 | 179 | 800 | 22 | 1 | 2 |
| 448 | 9311451 | 212 | 1425 | 14 | 5 | 2 |
| 449 | 9311452 | 206 | 1136 | 13 | 4 | 2 |
| 450 | 9311453 | 219 | 1007 | 22 | 4 | 2 |
| 451 | 9311454 | 163 | 685 | 17 | 5 | 1 |
| 452 | 9311455 | 184 | 909 | 22 | 0 | 4 |
| 453 | 9311456 | 183 | 685 | 18 | 6 | 3 |
| 454 | 9311457 | 202 | 994 | 18 | 6 | 3 |
| 455 | 9311458 | 167 | 774 | 11 | 2 | 1 |
| 456 | 9311459 | 184 | 745 | 13 | 1 | 2 |
| 457 | 9311460 | 174 | 767 | 8 | 0 | 1 |
| 458 | 9311461 | 183 | 713 | 12 | 1 | 3 |
| 459 | 9311462 | 214 | 806 | 17 | 1 | 3 |
| 460 | 9311463 | 197 | 974 | 16 | 3 | 3 |
| 461 | 9311464 | 198 | 972 | 21 | 5 | 3 |
| 462 | 9311465 | 215 | 899 | 16 | 4 | 3 |
| 463 | 9311466 | 232 | 1244 | 20 | 6 | 3 |
| 464 | 9311467 | 203 | 796 | 23 | 1 | 3 |
| 465 | 9311468 | 182 | 778 | 11 | 2 | 2 |
| 466 | 9311469 | 212 | 924 | 19 | 3 | 3 |
| 467 | 9311470 | 192 | 907 | 13 | 2 | 4 |
| 468 | 9311471 | 180 | 954 | 9 | 1 | 0 |
| 469 | 9311472 | 182 | 683 | 7 | 4 | 1 |
| 470 | 9311473 | 176 | 910 | 8 | 4 | 3 |
| 471 | 9311474 | 189 | 666 | 11 | 1 | 3 |
| 472 | 9311475 | 193 | 643 | 14 | 4 | 2 |
| 473 | 9311476 | 263 | 1117 | 15 | 5 | 4 |
| 474 | 9311477 | 187 | 930 | 19 | 4 | 1 |
| 475 | 9311478 | 211 | 778 | 11 | 4 | 3 |
| 476 | 9311479 | 232 | 931 | 24 | 2 | 2 |
| 477 | 9311480 | 175 | 770 | 18 | 2 | 3 |
| 478 | 9311481 | 218 | 1083 | 17 | 1 | 2 |
| 479 | 9311482 | 166 | 593 | 12 | 6 | 2 |
| 480 | 9311483 | 215 | 1119 | 26 | 2 | 3 |
| 481 | 9311484 | 174 | 644 | 19 | 1 | 3 |
| 482 | 9311485 | 173 | 794 | 19 | 1 | 2 |
| 483 | 9311486 | 178 | 793 | 22 | 3 | 3 |
| 484 | 9311487 | 209 | 737 | 21 | 2 | 3 |
| 485 | 9311488 | 202 | 977 | 21 | 1 | 3 |
| 486 | 9311489 | 210 | 1292 | 20 | 3 | 1 |
| 487 | 9311490 | 218 | 1086 | 19 | 4 | 2 |
| 488 | 9311491 | 228 | 917 | 11 | 3 | 2 |
| 489 | 9311492 | 210 | 927 | 21 | 4 | 2 |
| 490 | 9311493 | 246 | 982 | 20 | 1 | 3 |
| 491 | 9311494 | 227 | 1186 | 15 | 1 | 2 |
| 492 | 9311495 | 184 | 856 | 22 | 2 | 2 |
| 493 | 9311496 | 236 | 1064 | 24 | 4 | 2 |
| 494 | 9311497 | 223 | 1121 | 22 | 2 | 2 |
| 495 | 9311498 | 147 | 588 | 10 | 0 | 2 |
| 496 | 9311499 | 255 | 1218 | 18 | 4 | 2 |
| 497 | 9311500 | 187 | 1077 | 15 | 6 | 1 |
| 498 | 9311501 | 197 | 865 | 16 | 3 | 1 |
| 499 | 9311502 | 187 | 938 | 22 | 7 | 2 |
| 500 | 9311503 | 180 | 870 | 18 | 1 | 3 |
| 501 | 9311504 | 259 | 1473 | 25 | 5 | 2 |
| 502 | 9311505 | 173 | 910 | 16 | 2 | 1 |
| 503 | 9311506 | 184 | 858 | 15 | 4 | 2 |
| 504 | 9311507 | 235 | 1247 | 32 | 3 | 0 |
| 505 | 9311508 | 179 | 977 | 19 | 3 | 2 |
| 506 | 9311509 | 191 | 975 | 15 | 7 | 2 |
| 507 | 9311510 | 187 | 881 | 18 | 3 | 2 |
| 508 | 9311511 | 208 | 977 | 15 | 3 | 1 |
| 509 | 9311512 | 213 | 975 | 24 | 3 | 2 |
| 510 | 9311513 | 189 | 667 | 5 | 2 | 2 |
| 511 | 9311514 | 178 | 663 | 8 | 3 | 1 |
| 512 | 9311515 | 195 | 1026 | 7 | 4 | 0 |
| 513 | 9311516 | 274 | 1787 | 38 | 3 | 2 |
| 514 | 9311517 | 185 | 849 | 8 | 1 | 1 |
| 515 | 9311518 | 182 | 929 | 14 | 0 | 1 |
| 516 | 9311519 | 171 | 834 | 15 | 3 | 3 |
| 517 | 9311520 | 267 | 1420 | 24 | 0 | 2 |
| 518 | 9311521 | 214 | 1385 | 12 | 5 | 1 |
| 519 | 9311522 | 178 | 908 | 16 | 3 | 1 |
| 520 | 9311523 | 200 | 960 | 15 | 3 | 3 |
| 521 | 9311524 | 187 | 823 | 18 | 3 | 2 |
| 522 | 9311525 | 210 | 1170 | 26 | 0 | 2 |
| 523 | 9311526 | 208 | 801 | 20 | 1 | 3 |
| 524 | 9311527 | 234 | 1065 | 14 | 2 | 2 |
| 525 | 9311528 | 211 | 1031 | 27 | 3 | 2 |
| 526 | 9311529 | 210 | 893 | 15 | 1 | 1 |
| 527 | 9311530 | 205 | 946 | 25 | 4 | 2 |
| 528 | 9311531 | 179 | 711 | 14 | 6 | 4 |
| 529 | 9311532 | 186 | 822 | 24 | 1 | 4 |
| 530 | 9311533 | 215 | 983 | 15 | 5 | 2 |
| 531 | 9311534 | 188 | 723 | 11 | 3 | 3 |
| 532 | 9311535 | 182 | 966 | 13 | 1 | 2 |
| 533 | 9311536 | 216 | 1006 | 29 | 1 | 2 |
| 534 | 9311537 | 212 | 921 | 25 | 5 | 0 |
| 535 | 9311538 | 178 | 788 | 5 | 1 | 0 |
| 536 | 9311539 | 175 | 736 | 10 | 4 | 2 |
| 537 | 9311540 | 190 | 890 | 20 | 0 | 2 |
| 538 | 9311541 | 199 | 984 | 14 | 2 | 2 |
| 539 | 9311542 | 249 | 1207 | 24 | 4 | 3 |
| 540 | 9311543 | 199 | 968 | 10 | 3 | 0 |
| 541 | 9311544 | 170 | 645 | 12 | 0 | 2 |
| 542 | 9311545 | 250 | 1231 | 22 | 1 | 2 |
| 543 | 9311546 | 179 | 834 | 23 | 5 | 2 |
| 544 | 9311547 | 238 | 1062 | 23 | 0 | 3 |
| 545 | 9311548 | 193 | 981 | 15 | 2 | 2 |
| 546 | 9311549 | 216 | 1202 | 24 | 4 | 3 |
| 547 | 9311550 | 198 | 961 | 17 | 4 | 1 |
| 548 | 9311551 | 269 | 824 | 14 | 3 | 2 |
| 549 | 9311552 | 173 | 687 | 12 | 0 | 2 |
| 550 | 9311553 | 197 | 1126 | 22 | 5 | 2 |
| 551 | 9311554 | 204 | 1091 | 17 | 4 | 1 |
| 552 | 9311555 | 198 | 969 | 15 | 4 | 1 |
| 553 | 9311556 | 204 | 1202 | 18 | 3 | 1 |
| 554 | 9311557 | 232 | 1112 | 10 | 9 | 1 |
| 555 | 9311558 | 171 | 877 | 20 | 5 | 3 |
| 556 | 9311559 | 187 | 934 | 21 | 3 | 2 |
| 557 | 9311560 | 176 | 914 | 19 | 3 | 2 |
| 558 | 9311561 | 207 | 1157 | 16 | 3 | 3 |
| 559 | 9311562 | 212 | 655 | 10 | 3 | 2 |
| 560 | 9311563 | 196 | 1003 | 18 | 2 | 2 |
| 561 | 9311564 | 177 | 641 | 11 | 3 | 2 |
| 562 | 9311565 | 198 | 869 | 17 | 6 | 3 |
| 563 | 9311566 | 195 | 912 | 12 | 2 | 4 |
| 564 | 9311567 | 251 | 931 | 13 | 2 | 3 |
| 565 | 9311568 | 216 | 924 | 12 | 5 | 3 |
| 566 | 9311569 | 195 | 989 | 17 | 2 | 2 |
| 567 | 9311570 | 174 | 783 | 11 | 1 | 1 |
| 568 | 9311571 | 192 | 1035 | 33 | 3 | 4 |
| 569 | 9311572 | 226 | 964 | 18 | 8 | 3 |
| 570 | 9311573 | 249 | 1103 | 23 | 0 | 3 |
| 571 | 9311574 | 210 | 995 | 24 | 2 | 1 |
| 572 | 9311575 | 207 | 1061 | 16 | 3 | 1 |
| 573 | 9311576 | 201 | 1088 | 15 | 1 | 2 |
| 574 | 9311577 | 186 | 1058 | 17 | 3 | 3 |
| 575 | 9311578 | 220 | 1133 | 15 | 5 | 2 |
| 576 | 9311579 | 200 | 1018 | 28 | 0 | 5 |
| 577 | 9311580 | 162 | 586 | 11 | 4 | 1 |
| 578 | 9311581 | 228 | 1155 | 25 | 3 | 3 |
| 579 | 9311582 | 187 | 733 | 18 | 4 | 2 |
| 580 | 9311583 | 197 | 857 | 20 | 3 | 3 |
| 581 | 9311584 | 201 | 1032 | 7 | 3 | 0 |
| 582 | 9311585 | 211 | 1111 | 27 | 5 | 3 |
| 583 | 9311586 | 199 | 845 | 18 | 0 | 3 |
| 584 | 9311587 | 192 | 863 | 17 | 2 | 2 |
| 585 | 9311588 | 190 | 975 | 19 | 1 | 2 |
| 586 | 9311589 | 195 | 929 | 16 | 4 | 2 |
| 587 | 9311590 | 212 | 833 | 15 | 4 | 2 |
| 588 | 9311591 | 242 | 1155 | 31 | 2 | 0 |
| 589 | 9311592 | 191 | 1051 | 18 | 3 | 2 |
| 590 | 9311593 | 211 | 1040 | 18 | 5 | 2 |
| 591 | 9311594 | 175 | 778 | 10 | 2 | 0 |
| 592 | 9311595 | 253 | 1506 | 25 | 3 | 1 |
| 593 | 9311596 | 183 | 884 | 12 | 2 | 2 |
| 594 | 9311597 | 202 | 1043 | 29 | 2 | 3 |
| 595 | 9311598 | 189 | 865 | 10 | 6 | 1 |
| 596 | 9311599 | 203 | 1059 | 24 | 4 | 1 |
| 597 | 9311600 | 189 | 762 | 5 | 1 | 0 |
| 598 | 9311601 | 213 | 1070 | 16 | 4 | 2 |
| 599 | 9311602 | 172 | 694 | 15 | 2 | 2 |
| 600 | 9311603 | 189 | 976 | 17 | 2 | 1 |
| 601 | 9311604 | 206 | 1140 | 22 | 4 | 3 |
| 602 | 9311605 | 218 | 1088 | 22 | 1 | 1 |
| 603 | 9311606 | 177 | 898 | 18 | 1 | 1 |
| 604 | 9311607 | 221 | 1401 | 19 | 4 | 3 |
| 605 | 9311608 | 240 | 1272 | 28 | 6 | 3 |
| 606 | 9311609 | 187 | 841 | 11 | 3 | 2 |
| 607 | 9311610 | 186 | 1093 | 28 | 0 | 3 |
| 608 | 9311611 | 198 | 797 | 11 | 5 | 3 |
| 609 | 9311612 | 166 | 800 | 12 | 4 | 2 |
| 610 | 9311613 | 235 | 1072 | 16 | 1 | 3 |
| 611 | 9311614 | 214 | 1101 | 17 | 1 | 2 |
| 612 | 9311615 | 209 | 951 | 18 | 1 | 4 |
| 613 | 9311616 | 206 | 1003 | 19 | 4 | 2 |
| 614 | 9311617 | 197 | 725 | 13 | 1 | 2 |
| 615 | 9311618 | 258 | 1393 | 19 | 5 | 4 |
| 616 | 9311619 | 218 | 978 | 12 | 6 | 1 |
| 617 | 9311620 | 162 | 773 | 15 | 8 | 2 |
| 618 | 9311621 | 303 | 1660 | 27 | 7 | 3 |
| 619 | 9311622 | 213 | 1133 | 19 | 8 | 3 |
| 620 | 9311623 | 167 | 750 | 7 | 4 | 3 |
| 621 | 9311624 | 185 | 544 | 10 | 1 | 4 |
| 622 | 9311625 | 179 | 974 | 16 | 5 | 2 |
| 623 | 9311626 | 205 | 1012 | 23 | 5 | 2 |
| 624 | 9311627 | 205 | 984 | 28 | 4 | 2 |
| 625 | 9311628 | 167 | 644 | 17 | 1 | 3 |
| 626 | 9311629 | 191 | 996 | 8 | 5 | 1 |
| 627 | 9311630 | 228 | 1147 | 24 | 2 | 3 |
| 628 | 9311631 | 211 | 965 | 14 | 6 | 3 |
| 629 | 9311632 | 184 | 886 | 9 | 0 | 2 |
| 630 | 9311633 | 206 | 1038 | 26 | 5 | 2 |
| 631 | 9311634 | 209 | 1121 | 24 | 4 | 1 |
| 632 | 9311635 | 193 | 1133 | 16 | 6 | 1 |
| 633 | 9311636 | 197 | 836 | 24 | 0 | 3 |
| 634 | 9311637 | 233 | 1072 | 23 | 0 | 2 |
| 635 | 9311638 | 186 | 798 | 21 | 4 | 2 |
| 636 | 9311639 | 186 | 864 | 12 | 2 | 2 |
| 637 | 9311640 | 240 | 1317 | 23 | 5 | 1 |
| 638 | 9311641 | 193 | 718 | 19 | 2 | 3 |
| 639 | 9311642 | 231 | 1074 | 24 | 6 | 2 |
| 640 | 9311643 | 195 | 914 | 16 | 3 | 1 |
| 641 | 9311644 | 215 | 1251 | 22 | 6 | 1 |
| 642 | 9311645 | 152 | 550 | 13 | 2 | 4 |
| 643 | 9311646 | 174 | 646 | 9 | 5 | 4 |
| 644 | 9311647 | 206 | 904 | 20 | 2 | 3 |
| 645 | 9311648 | 200 | 798 | 26 | 3 | 4 |
| 646 | 9311649 | 217 | 1203 | 21 | 5 | 4 |
| 647 | 9311650 | 157 | 571 | 13 | 3 | 1 |
| 648 | 9311651 | 238 | 1448 | 31 | 4 | 2 |
| 649 | 9311652 | 190 | 883 | 19 | 3 | 3 |
| 650 | 9311653 | 165 | 705 | 13 | 4 | 1 |
| 651 | 9311654 | 208 | 935 | 19 | 2 | 2 |
| 652 | 9311655 | 174 | 663 | 12 | 3 | 2 |
| 653 | 9311656 | 216 | 928 | 18 | 2 | 3 |
| 654 | 9311657 | 202 | 1060 | 19 | 5 | 3 |
| 655 | 9311658 | 139 | 514 | 10 | 2 | 1 |
| 656 | 9311659 | 197 | 923 | 16 | 2 | 3 |
| 657 | 9311660 | 198 | 1025 | 21 | 3 | 2 |
| 658 | 9311661 | 181 | 618 | 17 | 2 | 4 |
| 659 | 9311662 | 183 | 797 | 16 | 10 | 4 |
| 660 | 9311663 | 193 | 1104 | 21 | 5 | 3 |
| 661 | 9311664 | 218 | 1021 | 12 | 2 | 3 |
| 662 | 9311665 | 187 | 842 | 17 | 3 | 3 |
| 663 | 9311666 | 181 | 1033 | 18 | 2 | 2 |
| 664 | 9311667 | 156 | 686 | 14 | 2 | 2 |
| 665 | 9311668 | 217 | 1260 | 23 | 0 | 3 |
| 666 | 9311669 | 210 | 997 | 12 | 1 | 3 |
| 667 | 9311670 | 185 | 798 | 17 | 0 | 2 |
| 668 | 9311671 | 217 | 1150 | 28 | 4 | 3 |
| 669 | 9311672 | 183 | 866 | 15 | 2 | 2 |
| 670 | 9311673 | 224 | 1279 | 18 | 4 | 1 |
| 671 | 9311674 | 152 | 595 | 8 | 2 | 0 |
| 672 | 9311675 | 243 | 1146 | 17 | 2 | 1 |
| 673 | 9311676 | 204 | 1100 | 23 | 2 | 1 |
| 674 | 9311677 | 175 | 736 | 16 | 3 | 2 |
| 675 | 9311678 | 191 | 911 | 23 | 4 | 2 |
| 676 | 9311679 | 190 | 863 | 11 | 8 | 1 |
| 677 | 9311680 | 238 | 1522 | 36 | 0 | 2 |
| 678 | 9311681 | 190 | 861 | 20 | 2 | 1 |
| 679 | 9311682 | 213 | 1284 | 16 | 3 | 0 |
| 680 | 9311683 | 228 | 1111 | 18 | 3 | 1 |
| 681 | 9311684 | 183 | 847 | 12 | 4 | 0 |
| 682 | 9311685 | 195 | 781 | 11 | 5 | 1 |
| 683 | 9311686 | 167 | 870 | 9 | 0 | 0 |
| 684 | 9311687 | 184 | 863 | 26 | 3 | 1 |
| 685 | 9311688 | 233 | 1060 | 17 | 3 | 2 |
| 686 | 9311689 | 214 | 1062 | 11 | 0 | 3 |
| 687 | 9311690 | 193 | 983 | 14 | 2 | 1 |
| 688 | 9311691 | 189 | 981 | 23 | 2 | 2 |
| 689 | 9311692 | 240 | 1540 | 27 | 11 | 1 |
| 690 | 9311693 | 255 | 1534 | 33 | 3 | 2 |
| 691 | 9311694 | 196 | 1048 | 13 | 2 | 4 |
| 692 | 9311695 | 203 | 984 | 15 | 4 | 2 |
| 693 | 9311696 | 327 | 2265 | 51 | 3 | 2 |
| 694 | 9311697 | 193 | 943 | 27 | 3 | 3 |
| 695 | 9311698 | 196 | 850 | 11 | 1 | 1 |
| 696 | 9311699 | 206 | 934 | 17 | 1 | 5 |
| 697 | 9311700 | 196 | 786 | 16 | 2 | 2 |
| 698 | 9311701 | 193 | 924 | 15 | 1 | 2 |
| 699 | 9311702 | 208 | 1153 | 21 | 3 | 4 |
| 700 | 9311703 | 202 | 1006 | 8 | 8 | 2 |
| 701 | 9311704 | 216 | 1040 | 21 | 4 | 3 |
| 702 | 9311705 | 197 | 847 | 14 | 5 | 1 |
| 703 | 9311706 | 187 | 798 | 19 | 1 | 1 |
| 704 | 9311707 | 196 | 936 | 10 | 4 | 1 |
| 705 | 9311708 | 218 | 1236 | 25 | 1 | 4 |
| 706 | 9311709 | 213 | 1111 | 14 | 9 | 1 |
| 707 | 9311710 | 217 | 1231 | 22 | 1 | 2 |
| 708 | 9311711 | 200 | 862 | 23 | 0 | 2 |
| 709 | 9311712 | 172 | 773 | 17 | 7 | 0 |
| 710 | 9311713 | 189 | 854 | 21 | 4 | 1 |
| 711 | 9311714 | 200 | 792 | 19 | 4 | 2 |
| 712 | 9311715 | 181 | 547 | 11 | 3 | 1 |
| 713 | 9311716 | 244 | 1156 | 21 | 3 | 2 |
| 714 | 9311717 | 173 | 689 | 11 | 1 | 1 |
| 715 | 9311718 | 167 | 671 | 7 | 1 | 2 |
| 716 | 9311719 | 242 | 1118 | 21 | 5 | 2 |
| 717 | 9311720 | 210 | 742 | 24 | 6 | 1 |
| 718 | 9311721 | 185 | 915 | 15 | 4 | 1 |
| 719 | 9311722 | 258 | 1574 | 32 | 5 | 2 |
| 720 | 9311723 | 160 | 752 | 16 | 4 | 2 |
| 721 | 9311724 | 184 | 793 | 21 | 1 | 3 |
| 722 | 9311725 | 188 | 785 | 11 | 0 | 3 |
| 723 | 9311726 | 216 | 1046 | 21 | 7 | 4 |
| 724 | 9311727 | 181 | 730 | 22 | 6 | 3 |
| 725 | 9311728 | 205 | 913 | 20 | 8 | 4 |
| 726 | 9311729 | 177 | 742 | 13 | 5 | 2 |
| 727 | 9311730 | 189 | 767 | 17 | 3 | 2 |
| 728 | 9311731 | 173 | 782 | 14 | 2 | 3 |
| 729 | 9311732 | 195 | 897 | 15 | 7 | 2 |
| 730 | 9311733 | 185 | 774 | 10 | 2 | 1 |
| 731 | 9311734 | 211 | 1103 | 19 | 5 | 2 |
| 732 | 9311735 | 205 | 870 | 15 | 2 | 1 |
| 733 | 9311736 | 191 | 1062 | 20 | 4 | 3 |
| 734 | 9311737 | 194 | 835 | 15 | 6 | 4 |
| 735 | 9311738 | 239 | 889 | 27 | 1 | 3 |
| 736 | 9311739 | 183 | 658 | 11 | 2 | 2 |
| 737 | 9311740 | 207 | 782 | 16 | 8 | 0 |
| 738 | 9311741 | 251 | 1441 | 35 | 4 | 1 |
| 739 | 9311742 | 218 | 1155 | 23 | 2 | 2 |
| 740 | 9311743 | 224 | 1032 | 11 | 4 | 3 |
| 741 | 9311744 | 181 | 750 | 17 | 0 | 2 |
| 742 | 9311745 | 219 | 1065 | 19 | 3 | 0 |
| 743 | 9311746 | 243 | 862 | 24 | 6 | 3 |
| 744 | 9311747 | 243 | 1219 | 23 | 2 | 4 |
| 745 | 9311748 | 199 | 1123 | 17 | 1 | 3 |
| 746 | 9311749 | 222 | 898 | 38 | 2 | 2 |
| 747 | 9311750 | 178 | 825 | 15 | 1 | 1 |
| 748 | 9311751 | 183 | 874 | 20 | 2 | 2 |
| 749 | 9311752 | 229 | 1163 | 24 | 1 | 2 |
| 750 | 9311753 | 172 | 872 | 14 | 5 | 1 |
| 751 | 9311754 | 194 | 683 | 19 | 1 | 4 |
| 752 | 9311755 | 197 | 749 | 13 | 9 | 0 |
| 753 | 9311756 | 182 | 864 | 15 | 2 | 1 |
| 754 | 9311757 | 208 | 1047 | 20 | 0 | 2 |
| 755 | 9311758 | 246 | 1187 | 27 | 2 | 3 |
| 756 | 9311759 | 186 | 902 | 17 | 3 | 2 |
| 757 | 9311760 | 200 | 1078 | 26 | 3 | 5 |
| 758 | 9311761 | 232 | 1006 | 28 | 0 | 3 |
| 759 | 9311762 | 210 | 890 | 18 | 2 | 3 |
| 760 | 9311763 | 172 | 772 | 10 | 7 | 1 |
| 761 | 9311764 | 240 | 1027 | 23 | 4 | 2 |
| 762 | 9311765 | 211 | 849 | 19 | 3 | 2 |
| 763 | 9311766 | 193 | 887 | 16 | 2 | 2 |
| 764 | 9311767 | 164 | 894 | 16 | 3 | 1 |
| 765 | 9311768 | 181 | 885 | 14 | 4 | 1 |
| 766 | 9311769 | 186 | 856 | 20 | 0 | 1 |
| 767 | 9311770 | 199 | 1007 | 13 | 11 | 3 |
| 768 | 9311771 | 213 | 1456 | 27 | 3 | 1 |
| 769 | 9311772 | 190 | 928 | 15 | 8 | 1 |
| 770 | 9311773 | 200 | 1092 | 19 | 2 | 1 |
| 771 | 9311774 | 178 | 757 | 16 | 4 | 1 |
| 772 | 9311775 | 239 | 1276 | 22 | 2 | 1 |
| 773 | 9311776 | 213 | 1047 | 14 | 1 | 2 |
| 774 | 9311777 | 240 | 1434 | 32 | 2 | 2 |
| 775 | 9311778 | 177 | 745 | 11 | 5 | 1 |
| 776 | 9311779 | 199 | 918 | 22 | 2 | 2 |
| 777 | 9311780 | 194 | 936 | 17 | 3 | 2 |
| 778 | 9311781 | 177 | 905 | 17 | 3 | 2 |
| 779 | 9311782 | 208 | 1007 | 23 | 1 | 1 |
| 780 | 9311783 | 193 | 874 | 10 | 3 | 2 |
| 781 | 9311784 | 164 | 755 | 11 | 5 | 0 |
| 782 | 9311785 | 188 | 829 | 14 | 6 | 2 |
| 783 | 9311786 | 224 | 1145 | 25 | 4 | 2 |
| 784 | 9311787 | 247 | 1111 | 20 | 2 | 1 |
| 785 | 9311788 | 187 | 991 | 24 | 2 | 3 |
| 786 | 9311789 | 250 | 1205 | 27 | 6 | 3 |
| 787 | 9311790 | 192 | 820 | 22 | 1 | 2 |
| 788 | 9311791 | 265 | 1257 | 28 | 2 | 2 |
| 789 | 9311792 | 199 | 939 | 14 | 1 | 2 |
| 790 | 9311793 | 223 | 1194 | 19 | 6 | 3 |
| 791 | 9311794 | 303 | 1316 | 33 | 3 | 3 |
| 792 | 9311795 | 204 | 1115 | 15 | 6 | 2 |
| 793 | 9311796 | 203 | 894 | 23 | 7 | 2 |
| 794 | 9311797 | 230 | 1019 | 19 | 2 | 3 |
| 795 | 9311798 | 200 | 989 | 22 | 3 | 3 |
| 796 | 9311799 | 264 | 1703 | 29 | 5 | 2 |
| 797 | 9311800 | 211 | 922 | 9 | 2 | 1 |
| 798 | 9311801 | 196 | 763 | 20 | 3 | 2 |
| 799 | 9311802 | 192 | 894 | 8 | 4 | 1 |
| 800 | 9311803 | 204 | 860 | 17 | 1 | 1 |
| 801 | 9311804 | 178 | 779 | 16 | 5 | 2 |
| 802 | 9311805 | 185 | 791 | 15 | 1 | 1 |
| 803 | 9311806 | 162 | 608 | 15 | 1 | 3 |
| 804 | 9311807 | 210 | 979 | 24 | 1 | 2 |
| 805 | 9311808 | 251 | 1339 | 19 | 7 | 1 |
| 806 | 9311809 | 265 | 1257 | 22 | 6 | 2 |
| 807 | 9311810 | 166 | 651 | 10 | 3 | 3 |
| 808 | 9311811 | 214 | 1025 | 16 | 1 | 3 |
| 809 | 9311812 | 231 | 1278 | 15 | 1 | 1 |
| 810 | 9311813 | 199 | 915 | 15 | 2 | 1 |
| 811 | 9311814 | 211 | 967 | 26 | 2 | 2 |
| 812 | 9311815 | 179 | 948 | 18 | 2 | 4 |
| 813 | 9311816 | 188 | 812 | 12 | 4 | 3 |
| 814 | 9311817 | 196 | 1069 | 15 | 4 | 1 |
| 815 | 9311818 | 216 | 915 | 9 | 2 | 3 |
| 816 | 9311819 | 177 | 815 | 9 | 1 | 2 |
| 817 | 9311820 | 270 | 1215 | 32 | 7 | 4 |
| 818 | 9311821 | 185 | 904 | 18 | 3 | 3 |
| 819 | 9311822 | 271 | 1378 | 21 | 6 | 2 |
| 820 | 9311823 | 223 | 1216 | 17 | 7 | 3 |
| 821 | 9311824 | 173 | 486 | 10 | 1 | 2 |
| 822 | 9311825 | 163 | 912 | 14 | 2 | 1 |
| 823 | 9311826 | 220 | 958 | 17 | 5 | 4 |
| 824 | 9311827 | 222 | 1127 | 24 | 4 | 4 |
| 825 | 9311828 | 210 | 910 | 15 | 1 | 2 |
| 826 | 9311829 | 182 | 861 | 19 | 2 | 2 |
| 827 | 9311830 | 193 | 1025 | 18 | 2 | 2 |
| 828 | 9311831 | 244 | 1451 | 18 | 4 | 4 |
| 829 | 9311832 | 214 | 881 | 12 | 3 | 1 |
| 830 | 9311833 | 195 | 649 | 13 | 1 | 2 |
| 831 | 9311834 | 181 | 789 | 19 | 1 | 2 |
| 832 | 9311835 | 213 | 989 | 15 | 2 | 4 |
| 833 | 9311836 | 230 | 1259 | 19 | 4 | 2 |
| 834 | 9311837 | 168 | 587 | 14 | 0 | 3 |
| 835 | 9311838 | 196 | 1260 | 26 | 3 | 2 |
| 836 | 9311839 | 226 | 1125 | 31 | 3 | 3 |
| 837 | 9311840 | 178 | 821 | 15 | 2 | 4 |
| 838 | 9311841 | 204 | 1007 | 16 | 3 | 3 |
| 839 | 9311842 | 139 | 481 | 10 | 3 | 1 |
| 840 | 9311843 | 271 | 1125 | 26 | 3 | 2 |
| 841 | 9311844 | 191 | 788 | 31 | 3 | 3 |
| 842 | 9311845 | 188 | 908 | 18 | 2 | 2 |
| 843 | 9311846 | 208 | 823 | 21 | 1 | 2 |
| 844 | 9311847 | 174 | 839 | 25 | 1 | 1 |
| 845 | 9311848 | 186 | 697 | 17 | 5 | 1 |
| 846 | 9311849 | 219 | 1027 | 24 | 0 | 2 |
| 847 | 9311850 | 201 | 919 | 10 | 4 | 0 |
| 848 | 9311851 | 181 | 763 | 17 | 2 | 1 |
| 849 | 9311852 | 220 | 1176 | 27 | 4 | 2 |
| 850 | 9311853 | 193 | 622 | 12 | 4 | 0 |
| 851 | 9311854 | 222 | 1321 | 36 | 0 | 3 |
| 852 | 9311855 | 209 | 962 | 21 | 7 | 2 |
| 853 | 9311856 | 184 | 886 | 16 | 1 | 1 |
| 854 | 9311857 | 181 | 977 | 15 | 3 | 1 |
| 855 | 9311858 | 181 | 958 | 16 | 1 | 1 |
| 856 | 9311859 | 196 | 803 | 18 | 1 | 3 |
| 857 | 9311860 | 181 | 1012 | 11 | 0 | 3 |
| 858 | 9311861 | 200 | 1108 | 12 | 5 | 1 |
| 859 | 9311862 | 227 | 1432 | 12 | 3 | 1 |
| 860 | 9311863 | 206 | 893 | 22 | 2 | 2 |
| 861 | 9311864 | 183 | 849 | 13 | 1 | 1 |
| 862 | 9311865 | 203 | 1130 | 19 | 0 | 1 |
| 863 | 9311866 | 204 | 1167 | 21 | 2 | 0 |
| 864 | 9311867 | 169 | 731 | 15 | 4 | 0 |
| 865 | 9311868 | 179 | 835 | 19 | 4 | 1 |
| 866 | 9311869 | 153 | 619 | 3 | 2 | 0 |
| 867 | 9311870 | 206 | 963 | 24 | 2 | 2 |
| 868 | 9311871 | 185 | 834 | 15 | 4 | 2 |
| 869 | 9311872 | 198 | 1202 | 20 | 3 | 3 |
| 870 | 9311873 | 194 | 1007 | 10 | 4 | 0 |
| 871 | 9311874 | 186 | 825 | 12 | 3 | 2 |
| 872 | 9311875 | 187 | 722 | 19 | 0 | 5 |
| 873 | 9311876 | 234 | 1138 | 21 | 1 | 2 |
| 874 | 9311877 | 164 | 604 | 6 | 2 | 2 |
| 875 | 9311878 | 229 | 1404 | 22 | 5 | 3 |
| 876 | 9311879 | 169 | 717 | 11 | 6 | 2 |
| 877 | 9311880 | 239 | 865 | 26 | 1 | 4 |
| 878 | 9311881 | 206 | 798 | 14 | 1 | 3 |
| 879 | 9311882 | 213 | 820 | 14 | 5 | 4 |
| 880 | 9311883 | 196 | 1004 | 22 | 3 | 4 |
| 881 | 9311884 | 227 | 1213 | 34 | 3 | 3 |
| 882 | 9311885 | 238 | 1279 | 29 | 4 | 3 |
| 883 | 9311886 | 170 | 434 | 8 | 0 | 3 |
| 884 | 9311887 | 185 | 1042 | 17 | 5 | 2 |
| 885 | 9311888 | 185 | 850 | 15 | 1 | 1 |
| 886 | 9311889 | 162 | 583 | 14 | 6 | 3 |
| 887 | 9311890 | 222 | 690 | 10 | 2 | 4 |
| 888 | 9311891 | 210 | 932 | 22 | 2 | 2 |
| 889 | 9311892 | 253 | 943 | 20 | 4 | 1 |
| 890 | 9311893 | 176 | 812 | 14 | 3 | 1 |
| 891 | 9311894 | 184 | 946 | 14 | 1 | 2 |
| 892 | 9311895 | 168 | 756 | 16 | 4 | 1 |
| 893 | 9311896 | 176 | 687 | 15 | 4 | 4 |
| 894 | 9311897 | 266 | 1433 | 27 | 6 | 3 |
| 895 | 9311898 | 198 | 847 | 15 | 9 | 3 |
| 896 | 9311899 | 232 | 1120 | 13 | 2 | 1 |
| 897 | 9311900 | 209 | 1096 | 15 | 6 | 1 |
| 898 | 9311901 | 172 | 736 | 14 | 6 | 2 |
| 899 | 9311902 | 201 | 883 | 15 | 1 | 3 |
| 900 | 9311903 | 191 | 834 | 16 | 0 | 0 |
| 901 | 9311904 | 183 | 946 | 15 | 7 | 2 |
| 902 | 9311905 | 200 | 790 | 25 | 2 | 3 |
| 903 | 9311906 | 157 | 713 | 10 | 8 | 2 |
| 904 | 9311907 | 198 | 973 | 22 | 6 | 3 |
| 905 | 9311908 | 199 | 899 | 19 | 3 | 2 |
| 906 | 9311909 | 201 | 937 | 17 | 5 | 2 |
| 907 | 9311910 | 204 | 1024 | 15 | 0 | 1 |
| 908 | 9311911 | 192 | 1012 | 12 | 6 | 1 |
| 909 | 9311912 | 178 | 863 | 18 | 0 | 1 |
| 910 | 9311913 | 229 | 1162 | 24 | 5 | 4 |
| 911 | 9311914 | 193 | 836 | 19 | 0 | 2 |
| 912 | 9311915 | 182 | 768 | 21 | 3 | 3 |
| 913 | 9311916 | 223 | 1055 | 16 | 4 | 3 |
| 914 | 9311917 | 183 | 811 | 5 | 4 | 1 |
| 915 | 9311918 | 209 | 959 | 32 | 2 | 3 |
| 916 | 9311919 | 214 | 1128 | 21 | 4 | 1 |
| 917 | 9311920 | 177 | 920 | 19 | 0 | 2 |
| 918 | 9311921 | 186 | 736 | 18 | 3 | 3 |
| 919 | 9311922 | 202 | 1008 | 14 | 3 | 4 |
| 920 | 9311923 | 222 | 1115 | 22 | 2 | 2 |
| 921 | 9311924 | 209 | 984 | 18 | 1 | 4 |
| 922 | 9311925 | 241 | 1266 | 29 | 2 | 2 |
| 923 | 9311926 | 263 | 1407 | 32 | 1 | 3 |
| 924 | 9311927 | 178 | 698 | 16 | 2 | 2 |
| 925 | 9311928 | 187 | 1070 | 11 | 3 | 2 |
| 926 | 9311929 | 192 | 661 | 19 | 2 | 4 |
| 927 | 9311930 | 168 | 711 | 14 | 5 | 2 |
| 928 | 9311931 | 202 | 961 | 18 | 1 | 3 |
| 929 | 9311932 | 229 | 992 | 14 | 0 | 3 |
| 930 | 9311933 | 180 | 820 | 21 | 2 | 3 |
| 931 | 9311934 | 207 | 1199 | 18 | 2 | 2 |
| 932 | 9311935 | 167 | 750 | 16 | 2 | 3 |
| 933 | 9311936 | 214 | 1107 | 28 | 1 | 3 |
| 934 | 9311937 | 201 | 670 | 24 | 2 | 4 |
| 935 | 9311938 | 189 | 663 | 17 | 2 | 1 |
| 936 | 9311939 | 235 | 1038 | 21 | 5 | 1 |
| 937 | 9311940 | 263 | 1613 | 31 | 3 | 2 |
| 938 | 9311941 | 202 | 986 | 13 | 1 | 1 |
| 939 | 9311942 | 190 | 1031 | 20 | 3 | 3 |
| 940 | 9311943 | 216 | 880 | 19 | 1 | 1 |
| 941 | 9311944 | 171 | 844 | 11 | 2 | 1 |
| 942 | 9311945 | 159 | 575 | 8 | 2 | 0 |
| 943 | 9311946 | 225 | 1296 | 37 | 4 | 2 |
| 944 | 9311947 | 206 | 1095 | 10 | 5 | 2 |
| 945 | 9311948 | 207 | 955 | 21 | 5 | 1 |
| 946 | 9311949 | 182 | 796 | 12 | 4 | 2 |
| 947 | 9311950 | 204 | 802 | 18 | 9 | 1 |
| 948 | 9311951 | 202 | 866 | 9 | 6 | 0 |
| 949 | 9311952 | 233 | 1401 | 26 | 4 | 0 |
| 950 | 9311953 | 183 | 675 | 17 | 1 | 1 |
| 951 | 9311954 | 187 | 915 | 12 | 3 | 3 |
| 952 | 9311955 | 289 | 1497 | 37 | 5 | 3 |
| 953 | 9311956 | 192 | 703 | 13 | 10 | 2 |
| 954 | 9311957 | 206 | 1162 | 21 | 3 | 2 |
| 955 | 9311958 | 179 | 966 | 26 | 3 | 3 |
| 956 | 9311959 | 173 | 720 | 9 | 2 | 1 |
| 957 | 9311960 | 255 | 1449 | 26 | 2 | 1 |
| 958 | 9311961 | 250 | 1143 | 25 | 1 | 2 |
| 959 | 9311962 | 187 | 1065 | 19 | 4 | 3 |
| 960 | 9311963 | 273 | 1235 | 29 | 4 | 3 |
| 961 | 9311964 | 170 | 963 | 16 | 0 | 3 |
| 962 | 9311965 | 162 | 838 | 11 | 1 | 4 |
| 963 | 9311966 | 194 | 955 | 15 | 2 | 3 |
| 964 | 9311967 | 217 | 720 | 22 | 3 | 3 |
| 965 | 9311968 | 164 | 775 | 21 | 1 | 2 |
| 966 | 9311969 | 216 | 1009 | 23 | 0 | 1 |
| 967 | 9311970 | 226 | 1122 | 19 | 3 | 3 |
| 968 | 9311971 | 206 | 753 | 24 | 3 | 4 |
| 969 | 9311972 | 172 | 641 | 8 | 8 | 1 |
| 970 | 9311973 | 186 | 814 | 14 | 2 | 1 |
| 971 | 9311974 | 185 | 968 | 16 | 1 | 2 |
| 972 | 9311975 | 238 | 1245 | 24 | 6 | 1 |
| 973 | 9311976 | 190 | 735 | 12 | 1 | 1 |
| 974 | 9311977 | 181 | 767 | 14 | 3 | 2 |
| 975 | 9311978 | 193 | 1002 | 18 | 3 | 2 |
| 976 | 9311979 | 177 | 911 | 13 | 1 | 2 |
| 977 | 9311980 | 183 | 803 | 11 | 5 | 3 |
| 978 | 9311981 | 216 | 936 | 19 | 3 | 2 |
| 979 | 9311982 | 199 | 1054 | 28 | 4 | 2 |
| 980 | 9311983 | 167 | 458 | 7 | 1 | 3 |
| 981 | 9311984 | 181 | 761 | 10 | 3 | 2 |
| 982 | 9311985 | 240 | 1151 | 35 | 3 | 3 |
| 983 | 9311986 | 194 | 776 | 17 | 2 | 2 |
| 984 | 9311987 | 189 | 989 | 17 | 4 | 2 |
| 985 | 9311988 | 184 | 731 | 15 | 2 | 2 |
| 986 | 9311989 | 189 | 1067 | 9 | 2 | 2 |
| 987 | 9311990 | 202 | 912 | 21 | 3 | 3 |
| 988 | 9311991 | 264 | 1295 | 28 | 7 | 1 |
| 989 | 9311992 | 156 | 622 | 8 | 1 | 1 |
| 990 | 9311993 | 194 | 871 | 19 | 3 | 3 |
| 991 | 9311994 | 202 | 940 | 17 | 7 | 2 |
| 992 | 9311995 | 203 | 1002 | 24 | 0 | 3 |
| 993 | 9311996 | 241 | 1024 | 17 | 1 | 3 |
| 994 | 9311997 | 162 | 709 | 11 | 3 | 3 |
| 995 | 9311998 | 211 | 939 | 15 | 0 | 4 |
| 996 | 9311999 | 221 | 1270 | 15 | 6 | 3 |
| 997 | 9312000 | 207 | 1136 | 15 | 4 | 2 |
| 998 | 9312001 | 145 | 660 | 9 | 0 | 3 |
| 999 | 9312002 | 195 | 920 | 22 | 0 | 2 |
| 1000 | 9312003 | 182 | 761 | 17 | 5 | 1 |
| 1001 | 9312004 | 210 | 864 | 26 | 0 | 2 |
| 1002 | 9312005 | 248 | 1281 | 10 | 6 | 2 |
| 1003 | 9312006 | 224 | 1021 | 27 | 2 | 5 |
| 1004 | 9312007 | 205 | 786 | 10 | 0 | 3 |
| 1005 | 9312008 | 162 | 698 | 9 | 6 | 2 |
| 1006 | 9312009 | 192 | 821 | 14 | 3 | 2 |
| 1007 | 9312010 | 236 | 1153 | 18 | 4 | 2 |
| 1008 | 9312011 | 234 | 1151 | 20 | 5 | 1 |
| 1009 | 9312012 | 207 | 1271 | 34 | 5 | 1 |
| 1010 | 9312013 | 238 | 1244 | 34 | 4 | 1 |
| 1011 | 9312014 | 231 | 821 | 23 | 2 | 3 |
| 1012 | 9312015 | 193 | 923 | 23 | 6 | 2 |
| 1013 | 9312016 | 265 | 1290 | 30 | 3 | 3 |
| 1014 | 9312017 | 145 | 571 | 12 | 0 | 2 |
| 1015 | 9312018 | 191 | 820 | 16 | 2 | 2 |
| 1016 | 9312019 | 216 | 1074 | 19 | 4 | 3 |
| 1017 | 9312020 | 220 | 1447 | 26 | 2 | 3 |
| 1018 | 9312021 | 198 | 1054 | 22 | 2 | 2 |
| 1019 | 9312022 | 199 | 1093 | 20 | 4 | 1 |
| 1020 | 9312023 | 163 | 511 | 12 | 7 | 2 |
| 1021 | 9312024 | 217 | 1144 | 24 | 6 | 3 |
| 1022 | 9312025 | 215 | 974 | 15 | 2 | 1 |
| 1023 | 9312026 | 184 | 880 | 23 | 1 | 1 |
| 1024 | 9312027 | 171 | 883 | 20 | 5 | 2 |
| 1025 | 9312028 | 192 | 900 | 21 | 4 | 1 |
| 1026 | 9312029 | 187 | 1004 | 18 | 4 | 1 |
| 1027 | 9312030 | 183 | 903 | 15 | 4 | 1 |
| 1028 | 9312031 | 233 | 1255 | 23 | 1 | 1 |
| 1029 | 9312032 | 198 | 853 | 24 | 3 | 1 |
| 1030 | 9312033 | 195 | 797 | 8 | 3 | 2 |
| 1031 | 9312034 | 218 | 992 | 27 | 4 | 2 |
| 1032 | 9312035 | 197 | 1032 | 19 | 3 | 3 |
| 1033 | 9312036 | 199 | 961 | 13 | 3 | 2 |
| 1034 | 9312037 | 240 | 1145 | 24 | 3 | 3 |
| 1035 | 9312038 | 240 | 1458 | 19 | 4 | 1 |
| 1036 | 9312039 | 203 | 1014 | 21 | 3 | 2 |
| 1037 | 9312040 | 173 | 785 | 11 | 3 | 1 |
| 1038 | 9312041 | 198 | 1066 | 23 | 5 | 3 |
| 1039 | 9312042 | 218 | 1456 | 23 | 2 | 2 |
| 1040 | 9312043 | 175 | 656 | 15 | 4 | 2 |
| 1041 | 9312044 | 210 | 1210 | 14 | 4 | 1 |
| 1042 | 9312045 | 183 | 981 | 16 | 0 | 3 |
| 1043 | 9312046 | 182 | 910 | 16 | 0 | 3 |
| 1044 | 9312047 | 228 | 1473 | 36 | 0 | 1 |
| 1045 | 9312048 | 235 | 1315 | 36 | 2 | 2 |
| 1046 | 9312049 | 198 | 1094 | 24 | 0 | 1 |
| 1047 | 9312050 | 192 | 983 | 16 | 4 | 3 |
| 1048 | 9312051 | 194 | 709 | 17 | 1 | 1 |
| 1049 | 9312052 | 143 | 461 | 10 | 1 | 2 |
| 1050 | 9312053 | 278 | 1641 | 27 | 2 | 2 |
| 1051 | 9312054 | 201 | 869 | 14 | 2 | 3 |
| 1052 | 9312055 | 187 | 784 | 25 | 4 | 2 |
| 1053 | 9312056 | 204 | 854 | 19 | 3 | 5 |
| 1054 | 9312057 | 183 | 815 | 20 | 2 | 2 |
| 1055 | 9312058 | 193 | 902 | 18 | 0 | 3 |
| 1056 | 9312059 | 172 | 740 | 14 | 5 | 0 |
| 1057 | 9312060 | 183 | 904 | 12 | 2 | 2 |
| 1058 | 9312061 | 157 | 421 | 11 | 3 | 2 |
| 1059 | 9312062 | 202 | 914 | 16 | 1 | 1 |
| 1060 | 9312063 | 175 | 729 | 12 | 1 | 2 |
| 1061 | 9312064 | 232 | 1178 | 27 | 4 | 3 |
| 1062 | 9312065 | 171 | 778 | 8 | 5 | 1 |
| 1063 | 9312066 | 173 | 707 | 14 | 4 | 2 |
| 1064 | 9312067 | 215 | 951 | 25 | 2 | 3 |
| 1065 | 9312068 | 191 | 1160 | 23 | 3 | 2 |
| 1066 | 9312069 | 204 | 918 | 15 | 3 | 2 |
| 1067 | 9312070 | 195 | 937 | 16 | 1 | 1 |
| 1068 | 9312071 | 192 | 832 | 11 | 3 | 1 |
| 1069 | 9312072 | 163 | 727 | 22 | 2 | 3 |
| 1070 | 9312073 | 191 | 846 | 14 | 1 | 3 |
| 1071 | 9312074 | 195 | 795 | 22 | 1 | 2 |
| 1072 | 9312075 | 189 | 764 | 17 | 3 | 1 |
| 1073 | 9312076 | 193 | 943 | 22 | 7 | 2 |
| 1074 | 9312077 | 193 | 1059 | 13 | 3 | 3 |
| 1075 | 9312078 | 175 | 846 | 21 | 0 | 2 |
| 1076 | 9312079 | 186 | 752 | 13 | 2 | 2 |
| 1077 | 9312080 | 202 | 939 | 15 | 6 | 4 |
| 1078 | 9312081 | 180 | 584 | 8 | 2 | 3 |
| 1079 | 9312082 | 219 | 902 | 14 | 2 | 3 |
| 1080 | 9312083 | 221 | 1207 | 25 | 2 | 2 |
| 1081 | 9312084 | 189 | 919 | 20 | 4 | 1 |
| 1082 | 9312085 | 234 | 1303 | 17 | 0 | 3 |
| 1083 | 9312086 | 209 | 1111 | 28 | 3 | 3 |
| 1084 | 9312087 | 192 | 770 | 15 | 0 | 3 |
| 1085 | 9312088 | 166 | 795 | 15 | 0 | 3 |
| 1086 | 9312089 | 192 | 848 | 21 | 4 | 5 |
| 1087 | 9312090 | 240 | 1434 | 34 | 6 | 4 |
| 1088 | 9312091 | 222 | 1065 | 21 | 0 | 3 |
| 1089 | 9312092 | 189 | 944 | 21 | 1 | 1 |
| 1090 | 9312093 | 207 | 1104 | 24 | 3 | 4 |
| 1091 | 9312094 | 204 | 927 | 17 | 3 | 2 |
| 1092 | 9312095 | 215 | 1050 | 19 | 0 | 2 |
| 1093 | 9312096 | 184 | 834 | 19 | 5 | 2 |
| 1094 | 9312097 | 216 | 1281 | 20 | 4 | 4 |
| 1095 | 9312098 | 189 | 895 | 10 | 2 | 4 |
| 1096 | 9312099 | 151 | 590 | 11 | 3 | 1 |
| 1097 | 9312100 | 142 | 609 | 11 | 0 | 1 |
| 1098 | 9312101 | 207 | 861 | 25 | 1 | 1 |
| 1099 | 9312102 | 192 | 533 | 15 | 2 | 5 |
| 1100 | 9312103 | 167 | 692 | 10 | 2 | 1 |
| 1101 | 9312104 | 174 | 867 | 17 | 5 | 3 |
| 1102 | 9312105 | 171 | 802 | 20 | 1 | 4 |
| 1103 | 9312106 | 247 | 944 | 22 | 3 | 0 |
| 1104 | 9312107 | 201 | 1099 | 28 | 0 | 2 |
| 1105 | 9312108 | 173 | 851 | 16 | 6 | 1 |
| 1106 | 9312109 | 198 | 871 | 17 | 2 | 4 |
| 1107 | 9312110 | 208 | 1064 | 23 | 1 | 2 |
| 1108 | 9312111 | 191 | 830 | 16 | 0 | 3 |
| 1109 | 9312112 | 246 | 1512 | 19 | 2 | 2 |
| 1110 | 9312113 | 238 | 1091 | 27 | 0 | 4 |
| 1111 | 9312114 | 287 | 1447 | 26 | 4 | 3 |
| 1112 | 9312115 | 174 | 741 | 11 | 0 | 1 |
| 1113 | 9312116 | 169 | 647 | 20 | 1 | 3 |
| 1114 | 9312117 | 168 | 669 | 11 | 4 | 1 |
| 1115 | 9312118 | 197 | 992 | 14 | 4 | 1 |
| 1116 | 9312119 | 195 | 886 | 16 | 10 | 0 |
| 1117 | 9312120 | 189 | 932 | 15 | 6 | 2 |
| 1118 | 9312121 | 242 | 880 | 19 | 9 | 1 |
| 1119 | 9312122 | 186 | 858 | 12 | 6 | 1 |
| 1120 | 9312123 | 228 | 1198 | 17 | 1 | 2 |
| 1121 | 9312124 | 211 | 929 | 25 | 3 | 3 |
| 1122 | 9312125 | 231 | 1379 | 26 | 4 | 2 |
| 1123 | 9312126 | 225 | 1080 | 23 | 0 | 2 |
| 1124 | 9312127 | 185 | 901 | 18 | 6 | 2 |
| 1125 | 9312128 | 235 | 1309 | 15 | 5 | 1 |
| 1126 | 9312129 | 194 | 1022 | 19 | 5 | 0 |
| 1127 | 9312130 | 180 | 1057 | 9 | 2 | 2 |
| 1128 | 9312131 | 198 | 945 | 12 | 4 | 3 |
| 1129 | 9312132 | 191 | 1053 | 25 | 7 | 3 |
| 1130 | 9312133 | 182 | 932 | 12 | 4 | 0 |
| 1131 | 9312134 | 248 | 1233 | 17 | 3 | 0 |
| 1132 | 9312135 | 187 | 1027 | 14 | 3 | 3 |
| 1133 | 9312136 | 189 | 1025 | 14 | 1 | 1 |
| 1134 | 9312137 | 238 | 1308 | 21 | 3 | 2 |
| 1135 | 9312138 | 224 | 1303 | 31 | 0 | 3 |
| 1136 | 9312139 | 189 | 840 | 17 | 1 | 2 |
| 1137 | 9312140 | 233 | 1159 | 23 | 2 | 2 |
| 1138 | 9312141 | 246 | 1083 | 26 | 3 | 3 |
| 1139 | 9312142 | 214 | 838 | 18 | 4 | 4 |
| 1140 | 9312143 | 223 | 800 | 11 | 1 | 3 |
| 1141 | 9312144 | 190 | 965 | 25 | 6 | 3 |
| 1142 | 9312145 | 232 | 1135 | 26 | 5 | 3 |
| 1143 | 9312146 | 211 | 833 | 16 | 3 | 2 |
| 1144 | 9312147 | 197 | 790 | 18 | 3 | 3 |
| 1145 | 9312148 | 194 | 858 | 10 | 8 | 1 |
| 1146 | 9312149 | 224 | 838 | 20 | 2 | 2 |
| 1147 | 9312150 | 187 | 1142 | 19 | 3 | 1 |
| 1148 | 9312151 | 193 | 1010 | 8 | 6 | 2 |
| 1149 | 9312152 | 183 | 825 | 20 | 0 | 3 |
| 1150 | 9312153 | 234 | 1144 | 24 | 2 | 1 |
| 1151 | 9312154 | 177 | 781 | 17 | 6 | 1 |
| 1152 | 9312155 | 196 | 747 | 24 | 2 | 3 |
| 1153 | 9312156 | 201 | 1065 | 21 | 6 | 3 |
| 1154 | 9312157 | 217 | 863 | 14 | 3 | 1 |
| 1155 | 9312158 | 173 | 618 | 16 | 2 | 1 |
| 1156 | 9312159 | 204 | 1088 | 16 | 3 | 4 |
| 1157 | 9312160 | 183 | 986 | 12 | 2 | 2 |
| 1158 | 9312161 | 233 | 1280 | 22 | 2 | 3 |
| 1159 | 9312162 | 242 | 1232 | 25 | 0 | 1 |
| 1160 | 9312163 | 203 | 919 | 17 | 2 | 2 |
| 1161 | 9312164 | 212 | 917 | 24 | 4 | 2 |
| 1162 | 9312165 | 188 | 948 | 16 | 3 | 1 |
| 1163 | 9312166 | 214 | 1006 | 34 | 0 | 4 |
| 1164 | 9312167 | 212 | 1225 | 25 | 2 | 4 |
| 1165 | 9312168 | 177 | 808 | 11 | 2 | 1 |
| 1166 | 9312169 | 205 | 1010 | 22 | 7 | 2 |
| 1167 | 9312170 | 197 | 983 | 13 | 0 | 0 |
| 1168 | 9312171 | 160 | 611 | 20 | 10 | 3 |
| 1169 | 9312172 | 251 | 1332 | 19 | 8 | 2 |
| 1170 | 9312173 | 223 | 1032 | 18 | 5 | 3 |
| 1171 | 9312174 | 192 | 984 | 26 | 8 | 3 |
| 1172 | 9312175 | 207 | 951 | 16 | 5 | 4 |
| 1173 | 9312176 | 170 | 733 | 13 | 4 | 1 |
| 1174 | 9312177 | 202 | 781 | 12 | 4 | 3 |
| 1175 | 9312178 | 205 | 1088 | 15 | 4 | 2 |
| 1176 | 9312179 | 253 | 1252 | 21 | 2 | 3 |
| 1177 | 9312180 | 275 | 1482 | 21 | 3 | 1 |
| 1178 | 9312181 | 192 | 897 | 13 | 2 | 2 |
| 1179 | 9312182 | 202 | 970 | 18 | 0 | 3 |
| 1180 | 9312183 | 182 | 723 | 13 | 1 | 3 |
| 1181 | 9312184 | 220 | 1045 | 22 | 2 | 1 |
| 1182 | 9312185 | 173 | 794 | 17 | 8 | 3 |
| 1183 | 9312186 | 168 | 631 | 9 | 3 | 2 |
| 1184 | 9312187 | 205 | 974 | 23 | 2 | 2 |
| 1185 | 9312188 | 212 | 1114 | 25 | 0 | 2 |
| 1186 | 9312189 | 238 | 1296 | 30 | 4 | 2 |
| 1187 | 9312190 | 158 | 713 | 23 | 0 | 1 |
| 1188 | 9312191 | 232 | 1317 | 30 | 2 | 3 |
| 1189 | 9312192 | 212 | 854 | 15 | 0 | 2 |
| 1190 | 9312193 | 159 | 514 | 10 | 2 | 2 |
| 1191 | 9312194 | 220 | 1000 | 19 | 0 | 2 |
| 1192 | 9312195 | 210 | 1061 | 28 | 3 | 2 |
| 1193 | 9312196 | 222 | 1174 | 28 | 2 | 3 |
| 1194 | 9312197 | 217 | 866 | 19 | 4 | 4 |
| 1195 | 9312198 | 201 | 1127 | 19 | 1 | 2 |
| 1196 | 9312199 | 194 | 778 | 19 | 2 | 2 |
| 1197 | 9312200 | 184 | 1030 | 17 | 1 | 1 |
| 1198 | 9312201 | 194 | 804 | 14 | 0 | 3 |
| 1199 | 9312202 | 185 | 707 | 20 | 1 | 2 |
| 1200 | 9312203 | 232 | 993 | 24 | 5 | 2 |
| 1201 | 9312204 | 248 | 1270 | 22 | 4 | 1 |
| 1202 | 9312205 | 196 | 934 | 19 | 0 | 1 |
| 1203 | 9312206 | 157 | 538 | 9 | 0 | 2 |
| 1204 | 9312207 | 187 | 856 | 18 | 5 | 1 |
| 1205 | 9312208 | 155 | 628 | 13 | 3 | 1 |
| 1206 | 9312209 | 168 | 671 | 12 | 2 | 0 |
| 1207 | 9312210 | 212 | 957 | 25 | 6 | 2 |
| 1208 | 9312211 | 223 | 1431 | 26 | 1 | 1 |
| 1209 | 9312212 | 200 | 1080 | 16 | 5 | 2 |
| 1210 | 9312213 | 204 | 1092 | 17 | 5 | 1 |
| 1211 | 9312214 | 203 | 1217 | 23 | 4 | 0 |
| 1212 | 9312215 | 226 | 1481 | 29 | 2 | 3 |
| 1213 | 9312216 | 169 | 706 | 16 | 2 | 0 |
| 1214 | 9312217 | 199 | 948 | 23 | 4 | 3 |
| 1215 | 9312218 | 222 | 1372 | 22 | 3 | 1 |
| 1216 | 9312219 | 200 | 1087 | 13 | 3 | 1 |
| 1217 | 9312220 | 229 | 1296 | 24 | 2 | 3 |
| 1218 | 9312221 | 190 | 1327 | 15 | 1 | 1 |
| 1219 | 9312222 | 206 | 1097 | 28 | 3 | 2 |
| 1220 | 9312223 | 213 | 1073 | 22 | 4 | 2 |
| 1221 | 9312224 | 175 | 887 | 14 | 2 | 1 |
| 1222 | 9312225 | 185 | 872 | 18 | 1 | 2 |
| 1223 | 9312226 | 279 | 998 | 16 | 4 | 3 |
| 1224 | 9312227 | 227 | 1175 | 27 | 2 | 1 |
| 1225 | 9312228 | 213 | 1101 | 28 | 5 | 2 |
| 1226 | 9312229 | 202 | 797 | 14 | 1 | 2 |
| 1227 | 9312230 | 193 | 912 | 16 | 0 | 2 |
| 1228 | 9312231 | 221 | 1178 | 20 | 0 | 3 |
| 1229 | 9312232 | 178 | 720 | 13 | 0 | 4 |
| 1230 | 9312233 | 175 | 678 | 12 | 4 | 3 |
| 1231 | 9312234 | 263 | 1126 | 24 | 2 | 4 |
| 1232 | 9312235 | 205 | 1051 | 23 | 4 | 2 |
| 1233 | 9312236 | 189 | 709 | 12 | 8 | 1 |
| 1234 | 9312237 | 204 | 997 | 12 | 3 | 2 |
| 1235 | 9312238 | 207 | 910 | 31 | 3 | 4 |
| 1236 | 9312239 | 224 | 1077 | 9 | 5 | 1 |
| 1237 | 9312240 | 187 | 942 | 13 | 4 | 2 |
| 1238 | 9312241 | 193 | 692 | 9 | 2 | 4 |
| 1239 | 9312242 | 207 | 1086 | 22 | 8 | 1 |
| 1240 | 9312243 | 201 | 672 | 12 | 3 | 1 |
| 1241 | 9312244 | 138 | 435 | 9 | 0 | 1 |
| 1242 | 9312245 | 207 | 1024 | 12 | 3 | 3 |
| 1243 | 9312246 | 227 | 1200 | 17 | 4 | 2 |
| 1244 | 9312247 | 215 | 926 | 24 | 4 | 3 |
| 1245 | 9312248 | 180 | 681 | 12 | 2 | 1 |
| 1246 | 9312249 | 224 | 1233 | 31 | 2 | 3 |
| 1247 | 9312250 | 180 | 810 | 17 | 6 | 2 |
| 1248 | 9312251 | 214 | 1127 | 20 | 4 | 4 |
| 1249 | 9312252 | 183 | 744 | 10 | 2 | 1 |
| 1250 | 9312253 | 192 | 889 | 18 | 2 | 2 |
| 1251 | 9312254 | 185 | 689 | 13 | 7 | 1 |
| 1252 | 9312255 | 173 | 889 | 16 | 2 | 5 |
| 1253 | 9312256 | 189 | 727 | 18 | 5 | 4 |
| 1254 | 9312257 | 185 | 731 | 18 | 4 | 4 |
| 1255 | 9312258 | 185 | 772 | 13 | 8 | 4 |
| 1256 | 9312259 | 195 | 1063 | 14 | 3 | 2 |
| 1257 | 9312260 | 203 | 912 | 23 | 5 | 2 |
| 1258 | 9312261 | 139 | 566 | 17 | 1 | 1 |
| 1259 | 9312262 | 204 | 767 | 18 | 4 | 3 |
| 1260 | 9312263 | 242 | 1227 | 23 | 1 | 3 |
| 1261 | 9312264 | 209 | 672 | 11 | 0 | 1 |
| 1262 | 9312265 | 185 | 724 | 18 | 1 | 3 |
| 1263 | 9312266 | 213 | 804 | 15 | 1 | 4 |
| 1264 | 9312267 | 219 | 1118 | 15 | 1 | 2 |
| 1265 | 9312268 | 202 | 866 | 18 | 2 | 2 |
| 1266 | 9312269 | 186 | 828 | 12 | 2 | 3 |
| 1267 | 9312270 | 217 | 1057 | 17 | 6 | 2 |
| 1268 | 9312271 | 202 | 868 | 13 | 2 | 2 |
| 1269 | 9312272 | 204 | 1039 | 20 | 2 | 3 |
| 1270 | 9312273 | 192 | 726 | 24 | 3 | 3 |
| 1271 | 9312274 | 191 | 817 | 10 | 1 | 1 |
| 1272 | 9312275 | 219 | 1231 | 20 | 5 | 1 |
| 1273 | 9312276 | 205 | 988 | 17 | 3 | 2 |
| 1274 | 9312277 | 164 | 759 | 18 | 3 | 1 |
| 1275 | 9312278 | 190 | 978 | 12 | 3 | 1 |
| 1276 | 9312279 | 178 | 752 | 24 | 3 | 1 |
| 1277 | 9312280 | 250 | 1510 | 39 | 3 | 3 |
| 1278 | 9312281 | 205 | 1019 | 22 | 1 | 2 |
| 1279 | 9312282 | 210 | 903 | 20 | 3 | 3 |
| 1280 | 9312283 | 226 | 975 | 17 | 1 | 2 |
| 1281 | 9312284 | 210 | 649 | 18 | 1 | 3 |
| 1282 | 9312285 | 197 | 753 | 17 | 2 | 3 |
| 1283 | 9312286 | 195 | 894 | 18 | 0 | 2 |
| 1284 | 9312287 | 262 | 1232 | 24 | 4 | 3 |
| 1285 | 9312288 | 194 | 929 | 20 | 1 | 3 |
| 1286 | 9312289 | 212 | 984 | 16 | 2 | 1 |
| 1287 | 9312290 | 263 | 1652 | 34 | 1 | 3 |
| 1288 | 9312291 | 214 | 1118 | 21 | 3 | 2 |
| 1289 | 9312292 | 193 | 1028 | 21 | 3 | 2 |
| 1290 | 9312293 | 203 | 1071 | 27 | 0 | 2 |
| 1291 | 9312294 | 195 | 889 | 20 | 6 | 3 |
| 1292 | 9312295 | 236 | 887 | 13 | 4 | 3 |
| 1293 | 9312296 | 155 | 618 | 10 | 2 | 1 |
| 1294 | 9312297 | 204 | 1051 | 15 | 4 | 1 |
| 1295 | 9312298 | 191 | 1059 | 24 | 2 | 1 |
| 1296 | 9312299 | 194 | 973 | 21 | 2 | 3 |
| 1297 | 9312300 | 193 | 917 | 23 | 1 | 2 |
| 1298 | 9312301 | 213 | 1171 | 24 | 2 | 3 |
| 1299 | 9312302 | 200 | 786 | 11 | 3 | 2 |
| 1300 | 9312303 | 206 | 1319 | 10 | 9 | 1 |
| 1301 | 9312304 | 201 | 941 | 13 | 1 | 2 |
| 1302 | 9312305 | 166 | 785 | 13 | 5 | 3 |
| 1303 | 9312306 | 192 | 871 | 9 | 1 | 3 |
| 1304 | 9312307 | 265 | 1608 | 39 | 0 | 2 |
| 1305 | 9312308 | 245 | 1626 | 30 | 0 | 2 |
| 1306 | 9312309 | 160 | 573 | 6 | 6 | 2 |
| 1307 | 9312310 | 183 | 969 | 16 | 1 | 3 |
| 1308 | 9312311 | 289 | 1525 | 30 | 3 | 4 |
| 1309 | 9312312 | 175 | 797 | 11 | 2 | 2 |
| 1310 | 9312313 | 195 | 827 | 15 | 3 | 1 |
| 1311 | 9312314 | 174 | 886 | 22 | 7 | 3 |
| 1312 | 9312315 | 184 | 604 | 10 | 3 | 2 |
| 1313 | 9312316 | 237 | 1112 | 16 | 2 | 2 |
| 1314 | 9312317 | 202 | 947 | 20 | 2 | 3 |
| 1315 | 9312318 | 191 | 788 | 17 | 1 | 4 |
| 1316 | 9312319 | 194 | 892 | 22 | 3 | 4 |
| 1317 | 9312320 | 214 | 874 | 15 | 1 | 2 |
| 1318 | 9312321 | 178 | 878 | 20 | 1 | 3 |
| 1319 | 9312322 | 188 | 1012 | 14 | 4 | 1 |
| 1320 | 9312323 | 213 | 958 | 16 | 0 | 3 |
| 1321 | 9312324 | 193 | 812 | 20 | 6 | 2 |
| 1322 | 9312325 | 207 | 912 | 11 | 3 | 0 |
| 1323 | 9312326 | 229 | 1147 | 28 | 1 | 2 |
| 1324 | 9312327 | 181 | 662 | 15 | 0 | 2 |
| 1325 | 9312328 | 204 | 839 | 20 | 3 | 3 |
| 1326 | 9312329 | 267 | 1380 | 41 | 4 | 5 |
| 1327 | 9312330 | 199 | 596 | 12 | 3 | 3 |
| 1328 | 9312331 | 188 | 943 | 17 | 1 | 1 |
| 1329 | 9312332 | 196 | 948 | 18 | 10 | 3 |
| 1330 | 9312333 | 190 | 972 | 15 | 1 | 1 |
| 1331 | 9312334 | 200 | 850 | 12 | 3 | 4 |
| 1332 | 9312335 | 195 | 948 | 19 | 3 | 1 |
| 1333 | 9312336 | 209 | 1123 | 12 | 4 | 1 |
| 1334 | 9312337 | 178 | 801 | 11 | 1 | 3 |
| 1335 | 9312338 | 179 | 857 | 14 | 6 | 1 |
| 1336 | 9312339 | 197 | 859 | 12 | 2 | 3 |
| 1337 | 9312340 | 256 | 1865 | 23 | 3 | 2 |
| 1338 | 9312341 | 220 | 1113 | 24 | 3 | 1 |
| 1339 | 9312342 | 177 | 660 | 14 | 5 | 4 |
| 1340 | 9312343 | 206 | 777 | 17 | 0 | 3 |
| 1341 | 9312344 | 177 | 619 | 15 | 6 | 2 |
| 1342 | 9312345 | 171 | 720 | 6 | 1 | 1 |
| 1343 | 9312346 | 284 | 1378 | 28 | 5 | 3 |
| 1344 | 9312347 | 204 | 852 | 20 | 4 | 6 |
| 1345 | 9312348 | 209 | 1044 | 26 | 2 | 2 |
| 1346 | 9312349 | 196 | 1053 | 15 | 2 | 1 |
| 1347 | 9312350 | 179 | 979 | 17 | 2 | 3 |
| 1348 | 9312351 | 172 | 629 | 10 | 1 | 3 |
| 1349 | 9312352 | 183 | 984 | 18 | 2 | 1 |
| 1350 | 9312353 | 307 | 1043 | 22 | 3 | 5 |
| 1351 | 9312354 | 200 | 847 | 7 | 3 | 2 |
| 1352 | 9312355 | 186 | 768 | 11 | 2 | 2 |
| 1353 | 9312356 | 231 | 934 | 17 | 4 | 2 |
| 1354 | 9312357 | 220 | 1264 | 26 | 1 | 1 |
| 1355 | 9312358 | 202 | 877 | 18 | 0 | 3 |
| 1356 | 9312359 | 186 | 722 | 20 | 2 | 3 |
| 1357 | 9312360 | 208 | 1094 | 26 | 0 | 3 |
| 1358 | 9312361 | 195 | 834 | 16 | 2 | 3 |
| 1359 | 9312362 | 217 | 716 | 10 | 5 | 3 |
| 1360 | 9312363 | 211 | 1152 | 24 | 0 | 4 |
| 1361 | 9312364 | 193 | 1096 | 18 | 2 | 2 |
| 1362 | 9312365 | 224 | 1134 | 28 | 3 | 3 |
| 1363 | 9312366 | 294 | 1579 | 47 | 3 | 2 |
| 1364 | 9312367 | 200 | 1180 | 20 | 5 | 2 |
| 1365 | 9312368 | 244 | 1122 | 35 | 4 | 5 |
| 1366 | 9312369 | 241 | 1295 | 34 | 8 | 2 |
| 1367 | 9312370 | 242 | 1492 | 32 | 1 | 0 |
| 1368 | 9312371 | 224 | 999 | 26 | 0 | 3 |
| 1369 | 9312372 | 172 | 756 | 12 | 1 | 2 |
| 1370 | 9312373 | 181 | 761 | 13 | 3 | 0 |
| 1371 | 9312374 | 194 | 961 | 15 | 1 | 0 |
| 1372 | 9312375 | 228 | 1008 | 18 | 2 | 2 |
| 1373 | 9312376 | 240 | 1550 | 32 | 4 | 4 |
| 1374 | 9312377 | 220 | 998 | 19 | 0 | 2 |
| 1375 | 9312378 | 275 | 1438 | 29 | 3 | 3 |
| 1376 | 9312379 | 192 | 786 | 20 | 2 | 3 |
| 1377 | 9312380 | 189 | 557 | 8 | 2 | 1 |
| 1378 | 9312381 | 193 | 838 | 16 | 2 | 1 |
| 1379 | 9312382 | 217 | 971 | 10 | 3 | 1 |
| 1380 | 9312383 | 218 | 961 | 15 | 5 | 1 |
| 1381 | 9312384 | 193 | 863 | 13 | 6 | 1 |
| 1382 | 9312385 | 235 | 1441 | 23 | 7 | 0 |
| 1383 | 9312386 | 198 | 1007 | 26 | 1 | 3 |
| 1384 | 9312387 | 230 | 1131 | 16 | 3 | 2 |
| 1385 | 9312388 | 173 | 994 | 21 | 5 | 2 |
| 1386 | 9312389 | 236 | 1174 | 28 | 0 | 3 |
| 1387 | 9312390 | 208 | 1099 | 18 | 5 | 1 |
| 1388 | 9312391 | 215 | 1207 | 21 | 4 | 2 |
| 1389 | 9312392 | 175 | 845 | 25 | 0 | 2 |
| 1390 | 9312393 | 223 | 969 | 28 | 2 | 2 |
| 1391 | 9312394 | 172 | 936 | 11 | 2 | 0 |
| 1392 | 9312395 | 194 | 715 | 11 | 4 | 0 |
| 1393 | 9312396 | 188 | 949 | 23 | 5 | 1 |
| 1394 | 9312397 | 158 | 724 | 25 | 3 | 3 |
| 1395 | 9312398 | 215 | 1080 | 13 | 6 | 1 |
| 1396 | 9312399 | 213 | 1143 | 10 | 2 | 3 |
| 1397 | 9312400 | 222 | 1150 | 17 | 1 | 3 |
| 1398 | 9312401 | 210 | 1221 | 21 | 2 | 3 |
| 1399 | 9312402 | 180 | 985 | 10 | 4 | 2 |
| 1400 | 9312403 | 208 | 880 | 23 | 0 | 3 |
| 1401 | 9312404 | 292 | 1172 | 25 | 0 | 4 |
| 1402 | 9312405 | 201 | 734 | 12 | 1 | 3 |
| 1403 | 9312406 | 176 | 825 | 12 | 3 | 2 |
| 1404 | 9312407 | 212 | 1024 | 13 | 0 | 2 |
| 1405 | 9312408 | 179 | 607 | 12 | 3 | 2 |
| 1406 | 9312409 | 213 | 914 | 17 | 0 | 3 |
| 1407 | 9312410 | 190 | 822 | 12 | 3 | 2 |
| 1408 | 9312411 | 189 | 847 | 14 | 6 | 2 |
| 1409 | 9312412 | 220 | 938 | 17 | 0 | 2 |
| 1410 | 9312413 | 160 | 701 | 9 | 0 | 0 |
| 1411 | 9312414 | 217 | 978 | 22 | 5 | 2 |
| 1412 | 9312415 | 206 | 1251 | 26 | 3 | 3 |
| 1413 | 9312416 | 191 | 1012 | 7 | 2 | 1 |
| 1414 | 9312417 | 200 | 718 | 11 | 1 | 2 |
| 1415 | 9312418 | 217 | 877 | 17 | 5 | 5 |
| 1416 | 9312419 | 182 | 800 | 16 | 1 | 1 |
| 1417 | 9312420 | 204 | 928 | 12 | 5 | 0 |
| 1418 | 9312421 | 189 | 986 | 19 | 3 | 2 |
| 1419 | 9312422 | 128 | 544 | 6 | 2 | 0 |
| 1420 | 9312423 | 205 | 1089 | 24 | 6 | 1 |
| 1421 | 9312424 | 212 | 1042 | 34 | 4 | 2 |
| 1422 | 9312425 | 174 | 424 | 10 | 6 | 2 |
| 1423 | 9312426 | 196 | 1001 | 17 | 1 | 2 |
| 1424 | 9312427 | 228 | 1110 | 20 | 3 | 3 |
| 1425 | 9312428 | 202 | 809 | 21 | 6 | 1 |
| 1426 | 9312429 | 183 | 686 | 18 | 5 | 2 |
| 1427 | 9312430 | 203 | 1008 | 19 | 2 | 1 |
| 1428 | 9312431 | 195 | 1164 | 14 | 1 | 3 |
| 1429 | 9312432 | 195 | 604 | 11 | 2 | 2 |
| 1430 | 9312433 | 186 | 827 | 12 | 4 | 2 |
| 1431 | 9312434 | 213 | 1048 | 12 | 1 | 4 |
| 1432 | 9312435 | 186 | 840 | 19 | 0 | 3 |
| 1433 | 9312436 | 183 | 939 | 17 | 0 | 3 |
| 1434 | 9312437 | 233 | 1138 | 26 | 4 | 2 |
| 1435 | 9312438 | 197 | 815 | 16 | 2 | 2 |
| 1436 | 9312439 | 206 | 916 | 22 | 2 | 2 |
| 1437 | 9312440 | 207 | 1135 | 17 | 0 | 0 |
| 1438 | 9312441 | 227 | 960 | 17 | 7 | 1 |
| 1439 | 9312442 | 195 | 1009 | 12 | 3 | 2 |
| 1440 | 9312443 | 213 | 957 | 23 | 2 | 1 |
| 1441 | 9312444 | 180 | 811 | 17 | 3 | 1 |
| 1442 | 9312445 | 203 | 1204 | 21 | 1 | 3 |
| 1443 | 9312446 | 207 | 855 | 18 | 2 | 2 |
| 1444 | 9312447 | 191 | 897 | 16 | 2 | 3 |
| 1445 | 9312448 | 202 | 1055 | 17 | 1 | 2 |
| 1446 | 9312449 | 176 | 698 | 9 | 1 | 3 |
| 1447 | 9312450 | 208 | 602 | 12 | 3 | 1 |
| 1448 | 9312451 | 199 | 799 | 24 | 1 | 5 |
| 1449 | 9312452 | 192 | 840 | 14 | 5 | 2 |
| 1450 | 9312453 | 183 | 913 | 18 | 5 | 2 |
| 1451 | 9312454 | 182 | 934 | 28 | 2 | 3 |
| 1452 | 9312455 | 194 | 844 | 22 | 4 | 1 |
| 1453 | 9312456 | 199 | 983 | 18 | 2 | 2 |
| 1454 | 9312457 | 246 | 1141 | 36 | 2 | 2 |
| 1455 | 9312458 | 169 | 449 | 12 | 2 | 3 |
| 1456 | 9312459 | 208 | 1040 | 15 | 1 | 1 |
| 1457 | 9312460 | 217 | 922 | 13 | 2 | 3 |
| 1458 | 9312461 | 183 | 1069 | 18 | 1 | 1 |
| 1459 | 9312462 | 204 | 840 | 26 | 6 | 3 |
| 1460 | 9312463 | 172 | 730 | 15 | 2 | 1 |
| 1461 | 9312464 | 176 | 713 | 16 | 2 | 1 |
| 1462 | 9312465 | 218 | 977 | 19 | 2 | 3 |
| 1463 | 9312466 | 183 | 853 | 18 | 2 | 3 |
| 1464 | 9312467 | 243 | 1414 | 31 | 8 | 2 |
| 1465 | 9312468 | 187 | 917 | 18 | 1 | 2 |
| 1466 | 9312469 | 184 | 892 | 22 | 5 | 3 |
| 1467 | 9312470 | 265 | 1157 | 31 | 3 | 2 |
| 1468 | 9312471 | 224 | 1117 | 22 | 1 | 1 |
| 1469 | 9312472 | 181 | 985 | 13 | 2 | 0 |
| 1470 | 9312473 | 189 | 814 | 16 | 6 | 1 |
| 1471 | 9312474 | 182 | 891 | 15 | 4 | 1 |
| 1472 | 9312475 | 186 | 1012 | 14 | 3 | 1 |
| 1473 | 9312476 | 186 | 887 | 17 | 1 | 2 |
| 1474 | 9312477 | 178 | 698 | 11 | 3 | 1 |
| 1475 | 9312478 | 181 | 780 | 14 | 6 | 2 |
| 1476 | 9312479 | 203 | 1172 | 16 | 4 | 2 |
| 1477 | 9312480 | 202 | 926 | 17 | 5 | 0 |
| 1478 | 9312481 | 184 | 858 | 7 | 6 | 1 |
| 1479 | 9312482 | 211 | 1226 | 14 | 7 | 2 |
| 1480 | 9312483 | 207 | 1003 | 10 | 6 | 1 |
| 1481 | 9312484 | 234 | 1195 | 22 | 4 | 4 |
| 1482 | 9312485 | 161 | 706 | 7 | 2 | 1 |
| 1483 | 9312486 | 225 | 1243 | 14 | 8 | 1 |
| 1484 | 9312487 | 216 | 921 | 15 | 2 | 3 |
| 1485 | 9312488 | 204 | 1049 | 25 | 2 | 1 |
| 1486 | 9312489 | 206 | 841 | 19 | 4 | 3 |
| 1487 | 9312490 | 209 | 1389 | 25 | 5 | 1 |
| 1488 | 9312491 | 209 | 1025 | 12 | 4 | 3 |
| 1489 | 9312492 | 208 | 1121 | 27 | 7 | 1 |
| 1490 | 9312493 | 191 | 658 | 18 | 1 | 5 |
| 1491 | 9312494 | 225 | 884 | 17 | 5 | 2 |
| 1492 | 9312495 | 168 | 800 | 27 | 2 | 2 |
| 1493 | 9312496 | 183 | 873 | 6 | 3 | 1 |
| 1494 | 9312497 | 219 | 941 | 21 | 2 | 3 |
| 1495 | 9312498 | 243 | 1297 | 25 | 1 | 3 |
| 1496 | 9312499 | 174 | 740 | 14 | 2 | 2 |
| 1497 | 9312500 | 196 | 500 | 12 | 2 | 3 |
| 1498 | 9312501 | 199 | 818 | 19 | 9 | 3 |
| 1499 | 9312502 | 174 | 599 | 12 | 4 | 2 |
| 1500 | 9312503 | 178 | 884 | 12 | 2 | 3 |
| 1501 | 9312504 | 209 | 988 | 17 | 5 | 2 |
| 1502 | 9312505 | 208 | 968 | 21 | 4 | 2 |
| 1503 | 9312506 | 180 | 796 | 16 | 0 | 1 |
| 1504 | 9312507 | 166 | 630 | 19 | 3 | 2 |
| 1505 | 9312508 | 223 | 1241 | 18 | 1 | 3 |
| 1506 | 9312509 | 226 | 1126 | 31 | 4 | 3 |
| 1507 | 9312510 | 196 | 705 | 9 | 8 | 2 |
| 1508 | 9312511 | 199 | 957 | 20 | 4 | 4 |
| 1509 | 9312512 | 175 | 795 | 12 | 6 | 1 |
| 1510 | 9312513 | 171 | 839 | 23 | 2 | 1 |
| 1511 | 9312514 | 225 | 1014 | 22 | 0 | 3 |
| 1512 | 9312515 | 207 | 788 | 27 | 5 | 1 |
| 1513 | 9312516 | 191 | 760 | 24 | 1 | 4 |
| 1514 | 9312517 | 190 | 864 | 10 | 3 | 2 |
| 1515 | 9312518 | 217 | 972 | 17 | 5 | 2 |
| 1516 | 9312519 | 212 | 1033 | 22 | 2 | 3 |
| 1517 | 9312520 | 197 | 757 | 25 | 5 | 3 |
| 1518 | 9312521 | 218 | 969 | 13 | 6 | 3 |
| 1519 | 9312522 | 179 | 821 | 13 | 5 | 1 |
| 1520 | 9312523 | 179 | 850 | 17 | 1 | 3 |
| 1521 | 9312524 | 183 | 788 | 19 | 2 | 3 |
| 1522 | 9312525 | 209 | 979 | 20 | 1 | 5 |
| 1523 | 9312526 | 173 | 910 | 11 | 4 | 1 |
| 1524 | 9312527 | 198 | 999 | 17 | 3 | 2 |
| 1525 | 9312528 | 183 | 759 | 17 | 1 | 4 |
| 1526 | 9312529 | 199 | 907 | 13 | 5 | 2 |
| 1527 | 9312530 | 179 | 756 | 17 | 1 | 3 |
| 1528 | 9312531 | 191 | 572 | 19 | 2 | 2 |
| 1529 | 9312532 | 185 | 827 | 15 | 5 | 3 |
| 1530 | 9312533 | 213 | 1140 | 26 | 2 | 2 |
| 1531 | 9312534 | 204 | 940 | 6 | 8 | 2 |
| 1532 | 9312535 | 252 | 904 | 19 | 3 | 5 |
| 1533 | 9312536 | 206 | 1100 | 7 | 5 | 3 |
| 1534 | 9312537 | 204 | 940 | 11 | 4 | 2 |
| 1535 | 9312538 | 211 | 962 | 27 | 2 | 2 |
| 1536 | 9312539 | 257 | 1097 | 26 | 4 | 3 |
| 1537 | 9312540 | 253 | 1192 | 30 | 1 | 3 |
| 1538 | 9312541 | 210 | 901 | 21 | 4 | 2 |
| 1539 | 9312542 | 206 | 890 | 20 | 4 | 4 |
| 1540 | 9312543 | 210 | 1030 | 32 | 2 | 2 |
| 1541 | 9312544 | 202 | 768 | 31 | 3 | 3 |
| 1542 | 9312545 | 196 | 792 | 9 | 4 | 4 |
| 1543 | 9312546 | 179 | 1179 | 20 | 2 | 3 |
| 1544 | 9312547 | 196 | 734 | 15 | 2 | 3 |
| 1545 | 9312548 | 194 | 864 | 14 | 1 | 3 |
| 1546 | 9312549 | 209 | 1140 | 15 | 4 | 1 |
| 1547 | 9312550 | 181 | 745 | 18 | 3 | 2 |
| 1548 | 9312551 | 178 | 864 | 17 | 6 | 3 |
| 1549 | 9312552 | 182 | 644 | 15 | 1 | 2 |
| 1550 | 9312553 | 228 | 927 | 27 | 2 | 2 |
| 1551 | 9312554 | 221 | 1123 | 24 | 2 | 3 |
| 1552 | 9312555 | 178 | 925 | 17 | 7 | 1 |
| 1553 | 9312556 | 178 | 917 | 8 | 5 | 1 |
| 1554 | 9312557 | 186 | 684 | 13 | 5 | 2 |
| 1555 | 9312558 | 229 | 1186 | 18 | 2 | 2 |
| 1556 | 9312559 | 201 | 805 | 17 | 2 | 2 |
| 1557 | 9312560 | 186 | 712 | 14 | 2 | 1 |
| 1558 | 9312561 | 189 | 763 | 13 | 5 | 1 |
| 1559 | 9312562 | 179 | 778 | 14 | 3 | 0 |
| 1560 | 9312563 | 203 | 1083 | 12 | 7 | 1 |
| 1561 | 9312564 | 162 | 638 | 15 | 0 | 2 |
| 1562 | 9312565 | 197 | 791 | 8 | 2 | 0 |
| 1563 | 9312566 | 259 | 1648 | 15 | 12 | 2 |
| 1564 | 9312567 | 176 | 802 | 18 | 4 | 2 |
| 1565 | 9312568 | 181 | 1009 | 9 | 3 | 2 |
| 1566 | 9312569 | 186 | 854 | 17 | 3 | 3 |
| 1567 | 9312570 | 161 | 828 | 11 | 3 | 1 |
| 1568 | 9312571 | 174 | 774 | 10 | 3 | 1 |
| 1569 | 9312572 | 207 | 1104 | 18 | 4 | 3 |
| 1570 | 9312573 | 175 | 718 | 6 | 3 | 1 |
| 1571 | 9312574 | 266 | 1583 | 20 | 3 | 1 |
| 1572 | 9312575 | 176 | 821 | 12 | 3 | 2 |
| 1573 | 9312576 | 214 | 1038 | 18 | 3 | 3 |
| 1574 | 9312577 | 250 | 1110 | 39 | 3 | 3 |
| 1575 | 9312578 | 178 | 840 | 24 | 4 | 1 |
| 1576 | 9312579 | 230 | 841 | 16 | 3 | 3 |
| 1577 | 9312580 | 242 | 1226 | 32 | 2 | 2 |
| 1578 | 9312581 | 186 | 968 | 12 | 1 | 2 |
| 1579 | 9312582 | 249 | 1193 | 25 | 7 | 1 |
| 1580 | 9312583 | 200 | 1044 | 26 | 2 | 4 |
| 1581 | 9312584 | 192 | 708 | 11 | 2 | 3 |
| 1582 | 9312585 | 228 | 1279 | 19 | 2 | 1 |
| 1583 | 9312586 | 211 | 1050 | 26 | 2 | 4 |
| 1584 | 9312587 | 204 | 940 | 20 | 4 | 3 |
| 1585 | 9312588 | 214 | 965 | 18 | 0 | 3 |
| 1586 | 9312589 | 193 | 913 | 16 | 4 | 2 |
| 1587 | 9312590 | 220 | 1223 | 20 | 3 | 2 |
| 1588 | 9312591 | 194 | 1043 | 22 | 1 | 0 |
| 1589 | 9312592 | 232 | 1142 | 20 | 1 | 4 |
| 1590 | 9312593 | 234 | 913 | 16 | 2 | 2 |
| 1591 | 9312594 | 260 | 1572 | 28 | 3 | 2 |
| 1592 | 9312595 | 174 | 625 | 17 | 5 | 1 |
| 1593 | 9312596 | 180 | 823 | 10 | 2 | 2 |
| 1594 | 9312597 | 190 | 914 | 12 | 2 | 1 |
| 1595 | 9312598 | 141 | 471 | 10 | 1 | 2 |
| 1596 | 9312599 | 233 | 1230 | 14 | 5 | 4 |
| 1597 | 9312600 | 201 | 992 | 15 | 5 | 2 |
| 1598 | 9312601 | 196 | 868 | 17 | 4 | 2 |
| 1599 | 9312602 | 151 | 488 | 13 | 0 | 1 |
| 1600 | 9312603 | 178 | 844 | 13 | 3 | 3 |
| 1601 | 9312604 | 190 | 1060 | 25 | 2 | 4 |
| 1602 | 9312605 | 182 | 773 | 13 | 2 | 1 |
| 1603 | 9312606 | 179 | 982 | 15 | 4 | 1 |
| 1604 | 9312607 | 212 | 829 | 14 | 6 | 3 |
| 1605 | 9312608 | 184 | 759 | 18 | 2 | 3 |
| 1606 | 9312609 | 200 | 761 | 15 | 0 | 3 |
| 1607 | 9312610 | 203 | 890 | 17 | 2 | 2 |
| 1608 | 9312611 | 175 | 816 | 11 | 2 | 1 |
| 1609 | 9312612 | 200 | 777 | 15 | 1 | 2 |
| 1610 | 9312613 | 188 | 743 | 10 | 2 | 2 |
| 1611 | 9312614 | 178 | 709 | 9 | 0 | 1 |
| 1612 | 9312615 | 226 | 1096 | 23 | 5 | 4 |
| 1613 | 9312616 | 185 | 843 | 15 | 7 | 3 |
| 1614 | 9312617 | 197 | 894 | 16 | 2 | 2 |
| 1615 | 9312618 | 280 | 1394 | 30 | 1 | 2 |
| 1616 | 9312619 | 170 | 730 | 18 | 2 | 2 |
| 1617 | 9312620 | 184 | 847 | 15 | 0 | 2 |
| 1618 | 9312621 | 230 | 932 | 26 | 0 | 3 |
| 1619 | 9312622 | 246 | 1332 | 12 | 2 | 2 |
| 1620 | 9312623 | 185 | 924 | 18 | 2 | 2 |
| 1621 | 9312624 | 189 | 735 | 11 | 4 | 3 |
| 1622 | 9312625 | 199 | 755 | 12 | 9 | 1 |
| 1623 | 9312626 | 193 | 624 | 6 | 0 | 2 |
| 1624 | 9312627 | 184 | 927 | 24 | 2 | 3 |
| 1625 | 9312628 | 175 | 574 | 11 | 1 | 2 |
| 1626 | 9312629 | 193 | 851 | 20 | 3 | 2 |
| 1627 | 9312630 | 202 | 854 | 21 | 1 | 3 |
| 1628 | 9312631 | 211 | 848 | 19 | 1 | 2 |
| 1629 | 9312632 | 177 | 854 | 18 | 2 | 3 |
| 1630 | 9312633 | 249 | 1297 | 22 | 4 | 0 |
| 1631 | 9312634 | 195 | 857 | 20 | 0 | 1 |
| 1632 | 9312635 | 177 | 650 | 15 | 3 | 1 |
| 1633 | 9312636 | 159 | 574 | 7 | 1 | 1 |
| 1634 | 9312637 | 235 | 1252 | 35 | 0 | 3 |
| 1635 | 9312638 | 189 | 1071 | 32 | 4 | 2 |
| 1636 | 9312639 | 226 | 1012 | 18 | 2 | 1 |
| 1637 | 9312640 | 210 | 766 | 15 | 6 | 4 |
| 1638 | 9312641 | 197 | 913 | 9 | 3 | 2 |
| 1639 | 9312642 | 207 | 1081 | 17 | 3 | 1 |
| 1640 | 9312643 | 208 | 916 | 17 | 3 | 1 |
| 1641 | 9312644 | 268 | 1269 | 40 | 4 | 2 |
| 1642 | 9312645 | 225 | 1353 | 25 | 1 | 1 |
| 1643 | 9312646 | 190 | 848 | 20 | 1 | 1 |
| 1644 | 9312647 | 185 | 994 | 30 | 3 | 4 |
| 1645 | 9312648 | 183 | 838 | 18 | 3 | 1 |
| 1646 | 9312649 | 165 | 801 | 17 | 1 | 1 |
| 1647 | 9312650 | 186 | 779 | 13 | 5 | 3 |
| 1648 | 9312651 | 243 | 1096 | 18 | 3 | 1 |
| 1649 | 9312652 | 181 | 716 | 17 | 1 | 1 |
| 1650 | 9312653 | 216 | 1284 | 17 | 1 | 1 |
| 1651 | 9312654 | 186 | 923 | 17 | 7 | 2 |
| 1652 | 9312655 | 221 | 1171 | 28 | 3 | 2 |
| 1653 | 9312656 | 204 | 1025 | 10 | 3 | 1 |
| 1654 | 9312657 | 189 | 970 | 10 | 1 | 2 |
| 1655 | 9312658 | 226 | 1148 | 22 | 0 | 3 |
| 1656 | 9312659 | 163 | 785 | 16 | 5 | 0 |
| 1657 | 9312660 | 164 | 787 | 5 | 3 | 3 |
| 1658 | 9312661 | 173 | 819 | 15 | 4 | 0 |
| 1659 | 9312662 | 204 | 1105 | 30 | 5 | 2 |
| 1660 | 9312663 | 205 | 876 | 22 | 8 | 0 |
| 1661 | 9312664 | 194 | 967 | 20 | 3 | 2 |
| 1662 | 9312665 | 186 | 1043 | 15 | 7 | 1 |
| 1663 | 9312666 | 286 | 1645 | 33 | 4 | 2 |
| 1664 | 9312667 | 227 | 924 | 9 | 4 | 2 |
| 1665 | 9312668 | 268 | 1349 | 26 | 7 | 4 |
| 1666 | 9312669 | 197 | 823 | 8 | 0 | 2 |
| 1667 | 9312670 | 231 | 989 | 29 | 3 | 2 |
| 1668 | 9312671 | 205 | 912 | 12 | 1 | 2 |
| 1669 | 9312672 | 259 | 1651 | 26 | 3 | 3 |
| 1670 | 9312673 | 208 | 1068 | 15 | 2 | 2 |
| 1671 | 9312674 | 184 | 607 | 17 | 0 | 3 |
| 1672 | 9312675 | 220 | 1021 | 25 | 0 | 1 |
| 1673 | 9312676 | 251 | 1200 | 20 | 1 | 3 |
| 1674 | 9312677 | 208 | 885 | 15 | 1 | 3 |
| 1675 | 9312678 | 191 | 1071 | 18 | 4 | 1 |
| 1676 | 9312679 | 179 | 742 | 9 | 2 | 2 |
| 1677 | 9312680 | 235 | 731 | 12 | 5 | 4 |
| 1678 | 9312681 | 261 | 1330 | 29 | 3 | 3 |
| 1679 | 9312682 | 218 | 1060 | 22 | 2 | 3 |
| 1680 | 9312683 | 163 | 703 | 23 | 3 | 4 |
| 1681 | 9312684 | 206 | 644 | 19 | 3 | 3 |
| 1682 | 9312685 | 201 | 1271 | 15 | 4 | 3 |
| 1683 | 9312686 | 201 | 900 | 9 | 3 | 2 |
| 1684 | 9312687 | 207 | 1121 | 21 | 7 | 2 |
| 1685 | 9312688 | 146 | 386 | 10 | 2 | 2 |
| 1686 | 9312689 | 183 | 908 | 18 | 3 | 2 |
| 1687 | 9312690 | 186 | 835 | 18 | 1 | 3 |
| 1688 | 9312691 | 187 | 896 | 13 | 6 | 1 |
| 1689 | 9312692 | 215 | 1146 | 24 | 7 | 1 |
| 1690 | 9312693 | 184 | 616 | 15 | 2 | 2 |
| 1691 | 9312694 | 182 | 909 | 18 | 4 | 1 |
| 1692 | 9312695 | 239 | 1227 | 19 | 11 | 0 |
| 1693 | 9312696 | 224 | 1096 | 13 | 5 | 3 |
| 1694 | 9312697 | 233 | 991 | 17 | 5 | 2 |
| 1695 | 9312698 | 187 | 862 | 17 | 4 | 2 |
| 1696 | 9312699 | 194 | 781 | 19 | 1 | 5 |
| 1697 | 9312700 | 189 | 772 | 21 | 3 | 4 |
| 1698 | 9312701 | 240 | 1246 | 23 | 2 | 2 |
| 1699 | 9312702 | 195 | 868 | 18 | 0 | 2 |
| 1700 | 9312703 | 223 | 1344 | 28 | 1 | 2 |
| 1701 | 9312704 | 208 | 1100 | 23 | 2 | 2 |
| 1702 | 9312705 | 174 | 778 | 17 | 0 | 2 |
| 1703 | 9312706 | 198 | 890 | 18 | 3 | 2 |
| 1704 | 9312707 | 175 | 640 | 12 | 3 | 3 |
| 1705 | 9312708 | 249 | 1307 | 19 | 3 | 1 |
| 1706 | 9312709 | 260 | 1354 | 22 | 3 | 3 |
| 1707 | 9312710 | 203 | 908 | 11 | 2 | 2 |
| 1708 | 9312711 | 253 | 1161 | 22 | 2 | 2 |
| 1709 | 9312712 | 177 | 747 | 16 | 1 | 3 |
| 1710 | 9312713 | 196 | 937 | 23 | 1 | 4 |
| 1711 | 9312714 | 204 | 861 | 13 | 2 | 2 |
| 1712 | 9312715 | 203 | 932 | 29 | 2 | 4 |
| 1713 | 9312716 | 236 | 1109 | 33 | 4 | 2 |
| 1714 | 9312717 | 218 | 1376 | 17 | 2 | 2 |
| 1715 | 9312718 | 206 | 898 | 21 | 2 | 5 |
| 1716 | 9312719 | 201 | 965 | 18 | 4 | 1 |
| 1717 | 9312720 | 199 | 1126 | 22 | 0 | 2 |
| 1718 | 9312721 | 188 | 858 | 15 | 1 | 4 |
| 1719 | 9312722 | 227 | 1212 | 31 | 4 | 1 |
| 1720 | 9312723 | 224 | 775 | 20 | 0 | 3 |
| 1721 | 9312724 | 257 | 1096 | 26 | 0 | 2 |
| 1722 | 9312725 | 159 | 591 | 20 | 1 | 3 |
| 1723 | 9312726 | 164 | 760 | 10 | 3 | 2 |
| 1724 | 9312727 | 205 | 991 | 25 | 0 | 2 |
| 1725 | 9312728 | 245 | 1466 | 23 | 3 | 2 |
| 1726 | 9312729 | 176 | 911 | 14 | 3 | 1 |
| 1727 | 9312730 | 198 | 714 | 14 | 3 | 2 |
| 1728 | 9312731 | 128 | 446 | 11 | 1 | 1 |
| 1729 | 9312732 | 267 | 1418 | 24 | 4 | 3 |
| 1730 | 9312733 | 169 | 795 | 12 | 3 | 1 |
| 1731 | 9312734 | 180 | 959 | 12 | 11 | 2 |
| 1732 | 9312735 | 206 | 1138 | 26 | 1 | 0 |
| 1733 | 9312736 | 253 | 1420 | 34 | 5 | 3 |
| 1734 | 9312737 | 178 | 883 | 17 | 0 | 1 |
| 1735 | 9312738 | 191 | 906 | 20 | 0 | 2 |
| 1736 | 9312739 | 202 | 1095 | 10 | 3 | 1 |
| 1737 | 9312740 | 211 | 1148 | 16 | 2 | 3 |
| 1738 | 9312741 | 155 | 712 | 13 | 2 | 1 |
| 1739 | 9312742 | 189 | 757 | 5 | 1 | 0 |
| 1740 | 9312743 | 236 | 1278 | 15 | 1 | 1 |
| 1741 | 9312744 | 182 | 976 | 12 | 5 | 1 |
| 1742 | 9312745 | 238 | 1401 | 28 | 4 | 2 |
| 1743 | 9312746 | 183 | 930 | 16 | 6 | 1 |
| 1744 | 9312747 | 277 | 1632 | 36 | 6 | 2 |
| 1745 | 9312748 | 213 | 1002 | 10 | 1 | 2 |
| 1746 | 9312749 | 179 | 928 | 17 | 4 | 4 |
| 1747 | 9312750 | 224 | 1292 | 19 | 6 | 2 |
| 1748 | 9312751 | 184 | 960 | 7 | 3 | 2 |
| 1749 | 9312752 | 175 | 992 | 16 | 0 | 3 |
| 1750 | 9312753 | 215 | 1129 | 18 | 1 | 1 |
| 1751 | 9312754 | 214 | 1040 | 21 | 2 | 1 |
| 1752 | 9312755 | 215 | 944 | 17 | 1 | 2 |
| 1753 | 9312756 | 214 | 1069 | 34 | 2 | 3 |
| 1754 | 9312757 | 224 | 753 | 22 | 4 | 3 |
| 1755 | 9312758 | 213 | 665 | 14 | 1 | 4 |
| 1756 | 9312759 | 185 | 833 | 8 | 1 | 3 |
| 1757 | 9312760 | 199 | 943 | 13 | 2 | 3 |
| 1758 | 9312761 | 181 | 477 | 14 | 0 | 4 |
| 1759 | 9312762 | 184 | 887 | 21 | 2 | 3 |
| 1760 | 9312763 | 211 | 1009 | 24 | 2 | 1 |
| 1761 | 9312764 | 216 | 1228 | 22 | 5 | 3 |
| 1762 | 9312765 | 174 | 761 | 12 | 0 | 2 |
| 1763 | 9312766 | 171 | 780 | 17 | 4 | 1 |
| 1764 | 9312767 | 174 | 715 | 10 | 2 | 1 |
| 1765 | 9312768 | 140 | 370 | 10 | 1 | 1 |
| 1766 | 9312769 | 182 | 734 | 9 | 4 | 3 |
| 1767 | 9312770 | 189 | 985 | 24 | 5 | 2 |
| 1768 | 9312771 | 165 | 904 | 22 | 7 | 3 |
| 1769 | 9312772 | 210 | 993 | 17 | 2 | 1 |
| 1770 | 9312773 | 171 | 612 | 13 | 2 | 3 |
| 1771 | 9312774 | 188 | 1003 | 16 | 6 | 1 |
| 1772 | 9312775 | 173 | 772 | 11 | 1 | 2 |
| 1773 | 9312776 | 196 | 746 | 15 | 1 | 2 |
| 1774 | 9312777 | 165 | 760 | 9 | 5 | 0 |
| 1775 | 9312778 | 158 | 648 | 5 | 5 | 0 |
| 1776 | 9312779 | 269 | 1663 | 23 | 6 | 2 |
| 1777 | 9312780 | 227 | 1041 | 27 | 1 | 4 |
| 1778 | 9312781 | 161 | 675 | 20 | 2 | 4 |
| 1779 | 9312782 | 239 | 1244 | 20 | 3 | 1 |
| 1780 | 9312783 | 196 | 983 | 22 | 3 | 2 |
| 1781 | 9312784 | 185 | 878 | 19 | 1 | 3 |
| 1782 | 9312785 | 186 | 874 | 21 | 1 | 1 |
| 1783 | 9312786 | 196 | 898 | 25 | 2 | 3 |
| 1784 | 9312787 | 191 | 992 | 13 | 2 | 2 |
| 1785 | 9312788 | 188 | 783 | 20 | 3 | 2 |
| 1786 | 9312789 | 226 | 1096 | 19 | 0 | 3 |
| 1787 | 9312790 | 252 | 988 | 21 | 2 | 3 |
| 1788 | 9312791 | 148 | 769 | 7 | 4 | 2 |
| 1789 | 9312792 | 202 | 961 | 14 | 0 | 1 |
| 1790 | 9312793 | 193 | 716 | 11 | 4 | 1 |
| 1791 | 9312794 | 230 | 950 | 19 | 3 | 3 |
| 1792 | 9312795 | 235 | 1210 | 27 | 2 | 2 |
| 1793 | 9312796 | 207 | 810 | 23 | 6 | 3 |
| 1794 | 9312797 | 187 | 850 | 18 | 4 | 2 |
| 1795 | 9312798 | 203 | 1015 | 12 | 0 | 3 |
| 1796 | 9312799 | 203 | 955 | 11 | 0 | 3 |
| 1797 | 9312800 | 179 | 774 | 13 | 4 | 2 |
| 1798 | 9312801 | 195 | 825 | 19 | 2 | 2 |
| 1799 | 9312802 | 187 | 938 | 18 | 5 | 0 |
| 1800 | 9312803 | 211 | 1090 | 36 | 6 | 5 |
| 1801 | 9312804 | 171 | 789 | 13 | 3 | 1 |
| 1802 | 9312805 | 191 | 921 | 20 | 3 | 2 |
| 1803 | 9312806 | 180 | 584 | 14 | 3 | 3 |
| 1804 | 9312807 | 169 | 690 | 14 | 7 | 2 |
| 1805 | 9312808 | 181 | 635 | 21 | 1 | 5 |
| 1806 | 9312809 | 190 | 920 | 14 | 4 | 1 |
| 1807 | 9312810 | 178 | 642 | 15 | 2 | 4 |
| 1808 | 9312811 | 204 | 842 | 28 | 1 | 5 |
| 1809 | 9312812 | 194 | 843 | 17 | 5 | 3 |
| 1810 | 9312813 | 204 | 990 | 19 | 1 | 2 |
| 1811 | 9312814 | 181 | 757 | 13 | 0 | 2 |
| 1812 | 9312815 | 197 | 990 | 17 | 3 | 1 |
| 1813 | 9312816 | 210 | 1102 | 22 | 1 | 3 |
| 1814 | 9312817 | 185 | 764 | 17 | 3 | 2 |
| 1815 | 9312818 | 205 | 1112 | 27 | 6 | 2 |
| 1816 | 9312819 | 227 | 995 | 16 | 0 | 2 |
| 1817 | 9312820 | 195 | 1084 | 18 | 3 | 2 |
| 1818 | 9312821 | 183 | 699 | 11 | 3 | 2 |
| 1819 | 9312822 | 169 | 802 | 14 | 1 | 2 |
| 1820 | 9312823 | 189 | 929 | 26 | 3 | 2 |
| 1821 | 9312824 | 183 | 872 | 14 | 4 | 1 |
| 1822 | 9312825 | 210 | 892 | 24 | 2 | 2 |
| 1823 | 9312826 | 172 | 470 | 15 | 0 | 1 |
| 1824 | 9312827 | 188 | 926 | 18 | 2 | 1 |
| 1825 | 9312828 | 209 | 986 | 22 | 2 | 1 |
| 1826 | 9312829 | 195 | 1128 | 28 | 5 | 0 |
| 1827 | 9312830 | 191 | 957 | 10 | 1 | 1 |
| 1828 | 9312831 | 218 | 1194 | 24 | 2 | 2 |
| 1829 | 9312832 | 200 | 1051 | 16 | 5 | 0 |
| 1830 | 9312833 | 209 | 1186 | 25 | 2 | 3 |
| 1831 | 9312834 | 207 | 985 | 17 | 1 | 1 |
| 1832 | 9312835 | 186 | 1057 | 18 | 6 | 3 |
| 1833 | 9312836 | 226 | 1272 | 35 | 2 | 2 |
| 1834 | 9312837 | 212 | 1152 | 21 | 5 | 2 |
| 1835 | 9312838 | 192 | 987 | 19 | 4 | 2 |
| 1836 | 9312839 | 183 | 928 | 7 | 10 | 4 |
| 1837 | 9312840 | 172 | 949 | 16 | 1 | 1 |
| 1838 | 9312841 | 185 | 1050 | 18 | 6 | 1 |
| 1839 | 9312842 | 191 | 959 | 21 | 2 | 2 |
| 1840 | 9312843 | 223 | 946 | 17 | 4 | 4 |
| 1841 | 9312844 | 219 | 1079 | 20 | 3 | 2 |
| 1842 | 9312845 | 261 | 1416 | 28 | 4 | 4 |
| 1843 | 9312846 | 173 | 768 | 16 | 0 | 3 |
| 1844 | 9312847 | 189 | 893 | 13 | 4 | 4 |
| 1845 | 9312848 | 197 | 894 | 15 | 4 | 3 |
| 1846 | 9312849 | 226 | 1128 | 24 | 0 | 3 |
| 1847 | 9312850 | 213 | 1001 | 13 | 2 | 1 |
| 1848 | 9312851 | 198 | 894 | 19 | 5 | 2 |
| 1849 | 9312852 | 218 | 1115 | 27 | 4 | 4 |
| 1850 | 9312853 | 207 | 789 | 14 | 10 | 3 |
| 1851 | 9312854 | 146 | 602 | 10 | 3 | 1 |
| 1852 | 9312855 | 220 | 948 | 17 | 4 | 3 |
| 1853 | 9312856 | 182 | 626 | 15 | 3 | 1 |
| 1854 | 9312857 | 201 | 919 | 20 | 1 | 1 |
| 1855 | 9312858 | 241 | 881 | 26 | 2 | 2 |
| 1856 | 9312859 | 186 | 859 | 13 | 6 | 2 |
| 1857 | 9312860 | 175 | 771 | 12 | 4 | 2 |
| 1858 | 9312861 | 157 | 751 | 15 | 3 | 1 |
| 1859 | 9312862 | 230 | 1278 | 28 | 6 | 2 |
| 1860 | 9312863 | 209 | 1159 | 29 | 4 | 3 |
| 1861 | 9312864 | 188 | 962 | 19 | 1 | 2 |
| 1862 | 9312865 | 192 | 898 | 13 | 2 | 3 |
| 1863 | 9312866 | 222 | 677 | 16 | 4 | 2 |
| 1864 | 9312867 | 189 | 821 | 12 | 1 | 2 |
| 1865 | 9312868 | 181 | 777 | 16 | 5 | 2 |
| 1866 | 9312869 | 181 | 781 | 10 | 1 | 1 |
| 1867 | 9312870 | 186 | 819 | 13 | 5 | 1 |
| 1868 | 9312871 | 189 | 724 | 11 | 2 | 2 |
| 1869 | 9312872 | 222 | 956 | 14 | 4 | 2 |
| 1870 | 9312873 | 214 | 864 | 20 | 4 | 3 |
| 1871 | 9312874 | 187 | 717 | 21 | 0 | 3 |
| 1872 | 9312875 | 191 | 880 | 10 | 1 | 1 |
| 1873 | 9312876 | 221 | 1001 | 23 | 2 | 3 |
| 1874 | 9312877 | 184 | 1050 | 9 | 0 | 3 |
| 1875 | 9312878 | 171 | 551 | 14 | 3 | 1 |
| 1876 | 9312879 | 201 | 983 | 12 | 2 | 2 |
| 1877 | 9312880 | 261 | 1323 | 24 | 4 | 4 |
| 1878 | 9312881 | 248 | 1047 | 30 | 3 | 2 |
| 1879 | 9312882 | 229 | 1224 | 25 | 2 | 3 |
| 1880 | 9312883 | 241 | 1149 | 17 | 2 | 4 |
| 1881 | 9312884 | 212 | 932 | 11 | 1 | 3 |
| 1882 | 9312885 | 195 | 972 | 8 | 6 | 3 |
| 1883 | 9312886 | 187 | 713 | 12 | 3 | 3 |
| 1884 | 9312887 | 224 | 1172 | 16 | 4 | 1 |
| 1885 | 9312888 | 174 | 776 | 13 | 3 | 3 |
| 1886 | 9312889 | 224 | 1097 | 16 | 2 | 2 |
| 1887 | 9312890 | 245 | 1416 | 37 | 3 | 3 |
| 1888 | 9312891 | 196 | 910 | 20 | 2 | 3 |
| 1889 | 9312892 | 191 | 730 | 17 | 5 | 3 |
| 1890 | 9312893 | 291 | 1330 | 20 | 6 | 2 |
| 1891 | 9312894 | 193 | 789 | 19 | 2 | 3 |
| 1892 | 9312895 | 213 | 801 | 17 | 2 | 2 |
| 1893 | 9312896 | 219 | 1001 | 26 | 2 | 4 |
| 1894 | 9312897 | 207 | 1007 | 17 | 1 | 4 |
| 1895 | 9312898 | 196 | 858 | 21 | 0 | 5 |
| 1896 | 9312899 | 191 | 991 | 14 | 3 | 2 |
| 1897 | 9312900 | 250 | 1185 | 26 | 4 | 3 |
| 1898 | 9312901 | 205 | 1121 | 21 | 5 | 2 |
| 1899 | 9312902 | 217 | 1020 | 29 | 2 | 4 |
| 1900 | 9312903 | 186 | 713 | 16 | 4 | 2 |
| 1901 | 9312904 | 207 | 830 | 20 | 3 | 1 |
| 1902 | 9312905 | 206 | 1096 | 22 | 1 | 2 |
| 1903 | 9312906 | 228 | 932 | 25 | 1 | 3 |
| 1904 | 9312907 | 165 | 698 | 19 | 1 | 2 |
| 1905 | 9312908 | 206 | 957 | 21 | 4 | 1 |
| 1906 | 9312909 | 186 | 948 | 13 | 3 | 1 |
| 1907 | 9312910 | 167 | 798 | 13 | 2 | 0 |
| 1908 | 9312911 | 228 | 1289 | 24 | 4 | 1 |
| 1909 | 9312912 | 162 | 610 | 8 | 3 | 1 |
| 1910 | 9312913 | 211 | 1278 | 25 | 2 | 2 |
| 1911 | 9312914 | 189 | 1224 | 22 | 1 | 2 |
| 1912 | 9312915 | 188 | 797 | 14 | 3 | 2 |
| 1913 | 9312916 | 217 | 1269 | 29 | 3 | 2 |
| 1914 | 9312917 | 178 | 684 | 10 | 2 | 1 |
| 1915 | 9312918 | 240 | 1381 | 27 | 6 | 2 |
| 1916 | 9312919 | 192 | 1016 | 20 | 6 | 3 |
| 1917 | 9312920 | 182 | 737 | 14 | 6 | 3 |
| 1918 | 9312921 | 167 | 688 | 13 | 1 | 1 |
| 1919 | 9312922 | 291 | 1703 | 29 | 13 | 2 |
| 1920 | 9312923 | 178 | 871 | 13 | 3 | 2 |
| 1921 | 9312924 | 281 | 1682 | 23 | 4 | 1 |
| 1922 | 9312925 | 197 | 1006 | 13 | 9 | 1 |
| 1923 | 9312926 | 223 | 1361 | 30 | 3 | 1 |
| 1924 | 9312927 | 248 | 1341 | 30 | 3 | 1 |
| 1925 | 9312928 | 210 | 919 | 18 | 8 | 2 |
| 1926 | 9312929 | 221 | 1238 | 24 | 4 | 1 |
| 1927 | 9312930 | 182 | 916 | 18 | 6 | 2 |
| 1928 | 9312931 | 226 | 1011 | 29 | 3 | 2 |
| 1929 | 9312932 | 182 | 763 | 17 | 2 | 3 |
| 1930 | 9312933 | 202 | 1089 | 20 | 3 | 3 |
| 1931 | 9312934 | 197 | 1038 | 16 | 7 | 3 |
| 1932 | 9312935 | 222 | 957 | 21 | 2 | 4 |
| 1933 | 9312936 | 205 | 1027 | 21 | 1 | 2 |
| 1934 | 9312937 | 292 | 1778 | 18 | 2 | 2 |
| 1935 | 9312938 | 220 | 1228 | 23 | 3 | 1 |
| 1936 | 9312939 | 176 | 522 | 14 | 1 | 1 |
| 1937 | 9312940 | 210 | 1124 | 11 | 8 | 2 |
| 1938 | 9312941 | 214 | 1108 | 17 | 4 | 2 |
| 1939 | 9312942 | 187 | 797 | 14 | 3 | 3 |
| 1940 | 9312943 | 180 | 810 | 13 | 1 | 2 |
| 1941 | 9312944 | 239 | 1247 | 19 | 10 | 3 |
| 1942 | 9312945 | 156 | 561 | 11 | 1 | 1 |
| 1943 | 9312946 | 245 | 1080 | 22 | 2 | 2 |
| 1944 | 9312947 | 192 | 802 | 17 | 4 | 3 |
| 1945 | 9312948 | 202 | 846 | 17 | 8 | 3 |
| 1946 | 9312949 | 202 | 773 | 13 | 1 | 4 |
| 1947 | 9312950 | 196 | 935 | 16 | 2 | 2 |
| 1948 | 9312951 | 185 | 890 | 15 | 4 | 2 |
| 1949 | 9312952 | 180 | 868 | 14 | 5 | 2 |
| 1950 | 9312953 | 228 | 1095 | 21 | 2 | 3 |
| 1951 | 9312954 | 236 | 1002 | 21 | 2 | 3 |
| 1952 | 9312955 | 210 | 862 | 27 | 2 | 2 |
| 1953 | 9312956 | 200 | 1014 | 16 | 3 | 2 |
| 1954 | 9312957 | 238 | 1235 | 18 | 6 | 0 |
| 1955 | 9312958 | 190 | 733 | 20 | 2 | 4 |
| 1956 | 9312959 | 241 | 1039 | 31 | 1 | 5 |
| 1957 | 9312960 | 210 | 1085 | 29 | 2 | 3 |
| 1958 | 9312961 | 213 | 1113 | 17 | 0 | 1 |
| 1959 | 9312962 | 204 | 900 | 23 | 0 | 0 |
| 1960 | 9312963 | 183 | 761 | 15 | 4 | 2 |
| 1961 | 9312964 | 209 | 890 | 29 | 3 | 5 |
| 1962 | 9312965 | 223 | 982 | 24 | 1 | 3 |
| 1963 | 9312966 | 169 | 715 | 21 | 3 | 1 |
| 1964 | 9312967 | 179 | 802 | 14 | 2 | 4 |
| 1965 | 9312968 | 211 | 980 | 21 | 3 | 3 |
| 1966 | 9312969 | 225 | 781 | 23 | 5 | 4 |
| 1967 | 9312970 | 188 | 854 | 24 | 2 | 1 |
| 1968 | 9312971 | 170 | 694 | 10 | 2 | 3 |
| 1969 | 9312972 | 296 | 1491 | 34 | 5 | 2 |
| 1970 | 9312973 | 178 | 823 | 12 | 2 | 2 |
| 1971 | 9312974 | 194 | 826 | 6 | 0 | 3 |
| 1972 | 9312975 | 205 | 1017 | 25 | 2 | 5 |
| 1973 | 9312976 | 226 | 1054 | 19 | 3 | 3 |
| 1974 | 9312977 | 185 | 923 | 12 | 3 | 3 |
| 1975 | 9312978 | 181 | 670 | 11 | 4 | 2 |
| 1976 | 9312979 | 253 | 1188 | 18 | 4 | 2 |
| 1977 | 9312980 | 198 | 931 | 23 | 0 | 2 |
| 1978 | 9312981 | 234 | 1081 | 23 | 3 | 1 |
| 1979 | 9312982 | 180 | 752 | 11 | 1 | 3 |
| 1980 | 9312983 | 221 | 1323 | 31 | 0 | 3 |
| 1981 | 9312984 | 175 | 728 | 13 | 0 | 3 |
| 1982 | 9312985 | 234 | 1231 | 21 | 0 | 3 |
| 1983 | 9312986 | 192 | 932 | 22 | 1 | 2 |
| 1984 | 9312987 | 215 | 904 | 15 | 1 | 2 |
| 1985 | 9312988 | 145 | 527 | 12 | 0 | 1 |
| 1986 | 9312989 | 170 | 778 | 12 | 6 | 2 |
| 1987 | 9312990 | 191 | 764 | 15 | 3 | 2 |
| 1988 | 9312991 | 226 | 1003 | 23 | 2 | 2 |
| 1989 | 9312992 | 183 | 850 | 15 | 2 | 3 |
| 1990 | 9312993 | 200 | 828 | 19 | 2 | 3 |
| 1991 | 9312994 | 245 | 1071 | 21 | 1 | 2 |
| 1992 | 9312995 | 208 | 1331 | 23 | 4 | 3 |
| 1993 | 9312996 | 208 | 1098 | 21 | 0 | 3 |
| 1994 | 9312997 | 197 | 875 | 13 | 3 | 1 |
| 1995 | 9312998 | 214 | 923 | 14 | 3 | 2 |
| 1996 | 9312999 | 217 | 1029 | 18 | 5 | 4 |
| 1997 | 9313000 | 180 | 851 | 13 | 6 | 1 |
| 1998 | 9313001 | 202 | 1005 | 16 | 2 | 1 |
| 1999 | 9313002 | 212 | 1069 | 17 | 2 | 2 |
| 2000 | 9313003 | 228 | 1347 | 18 | 4 | 2 |
| 2001 | 9313004 | 221 | 1318 | 14 | 4 | 1 |
| 2002 | 9313005 | 230 | 1206 | 24 | 3 | 3 |
| 2003 | 9313006 | 246 | 1133 | 22 | 1 | 3 |
| 2004 | 9313007 | 195 | 885 | 13 | 3 | 1 |
| 2005 | 9313008 | 223 | 1135 | 31 | 3 | 2 |
| 2006 | 9313009 | 201 | 914 | 15 | 3 | 2 |
| 2007 | 9313010 | 192 | 901 | 17 | 3 | 1 |
| 2008 | 9313011 | 244 | 1434 | 25 | 5 | 1 |
| 2009 | 9313012 | 199 | 1006 | 16 | 5 | 3 |
| 2010 | 9313013 | 168 | 714 | 10 | 6 | 0 |
| 2011 | 9313014 | 199 | 1256 | 19 | 1 | 1 |
| 2012 | 9313015 | 181 | 690 | 18 | 2 | 3 |
| 2013 | 9313016 | 218 | 930 | 14 | 3 | 2 |
| 2014 | 9313017 | 196 | 1144 | 23 | 1 | 1 |
| 2015 | 9313018 | 200 | 1061 | 17 | 6 | 2 |
| 2016 | 9313019 | 243 | 1371 | 22 | 2 | 5 |
| 2017 | 9313020 | 203 | 945 | 12 | 2 | 3 |
| 2018 | 9313021 | 188 | 974 | 15 | 3 | 3 |
| 2019 | 9313022 | 226 | 879 | 15 | 5 | 3 |
| 2020 | 9313023 | 228 | 948 | 17 | 0 | 2 |
| 2021 | 9313024 | 188 | 934 | 15 | 5 | 2 |
| 2022 | 9313025 | 205 | 1185 | 19 | 5 | 2 |
| 2023 | 9313026 | 235 | 1116 | 25 | 2 | 4 |
| 2024 | 9313027 | 180 | 702 | 17 | 0 | 2 |
| 2025 | 9313028 | 180 | 868 | 19 | 2 | 1 |
| 2026 | 9313029 | 218 | 990 | 28 | 2 | 2 |
| 2027 | 9313030 | 192 | 688 | 20 | 3 | 4 |
| 2028 | 9313031 | 195 | 897 | 19 | 6 | 3 |
| 2029 | 9313032 | 172 | 686 | 9 | 6 | 2 |
| 2030 | 9313033 | 192 | 742 | 9 | 1 | 3 |
| 2031 | 9313034 | 177 | 782 | 9 | 2 | 2 |
| 2032 | 9313035 | 171 | 746 | 15 | 1 | 2 |
| 2033 | 9313036 | 172 | 816 | 15 | 3 | 2 |
| 2034 | 9313037 | 227 | 1086 | 25 | 1 | 1 |
| 2035 | 9313038 | 201 | 833 | 20 | 5 | 1 |
| 2036 | 9313039 | 196 | 1050 | 14 | 2 | 1 |
| 2037 | 9313040 | 196 | 1009 | 13 | 1 | 3 |
| 2038 | 9313041 | 186 | 905 | 19 | 0 | 0 |
| 2039 | 9313042 | 236 | 1080 | 17 | 2 | 2 |
| 2040 | 9313043 | 197 | 881 | 19 | 3 | 2 |
| 2041 | 9313044 | 220 | 948 | 27 | 3 | 3 |
| 2042 | 9313045 | 258 | 1489 | 20 | 5 | 2 |
| 2043 | 9313046 | 168 | 612 | 6 | 0 | 1 |
| 2044 | 9313047 | 199 | 1025 | 21 | 6 | 2 |
| 2045 | 9313048 | 219 | 1160 | 21 | 5 | 2 |
| 2046 | 9313049 | 169 | 776 | 11 | 3 | 3 |
| 2047 | 9313050 | 189 | 1072 | 9 | 2 | 2 |
| 2048 | 9313051 | 182 | 774 | 10 | 2 | 4 |
| 2049 | 9313052 | 203 | 1022 | 17 | 3 | 3 |
| 2050 | 9313053 | 217 | 1045 | 17 | 0 | 3 |
| 2051 | 9313054 | 197 | 754 | 15 | 1 | 2 |
| 2052 | 9313055 | 237 | 1091 | 23 | 5 | 3 |
| 2053 | 9313056 | 220 | 1014 | 22 | 8 | 2 |
| 2054 | 9313057 | 166 | 685 | 17 | 3 | 3 |
| 2055 | 9313058 | 196 | 898 | 23 | 3 | 3 |
| 2056 | 9313059 | 175 | 805 | 14 | 3 | 1 |
| 2057 | 9313060 | 222 | 1206 | 25 | 3 | 2 |
| 2058 | 9313061 | 195 | 947 | 15 | 4 | 3 |
| 2059 | 9313062 | 179 | 680 | 22 | 4 | 4 |
| 2060 | 9313063 | 214 | 1081 | 22 | 7 | 2 |
| 2061 | 9313064 | 206 | 839 | 12 | 2 | 4 |
| 2062 | 9313065 | 221 | 1047 | 15 | 1 | 3 |
| 2063 | 9313066 | 188 | 730 | 18 | 2 | 2 |
| 2064 | 9313067 | 231 | 1003 | 22 | 3 | 3 |
| 2065 | 9313068 | 201 | 927 | 15 | 3 | 2 |
| 2066 | 9313069 | 186 | 856 | 12 | 2 | 3 |
| 2067 | 9313070 | 186 | 618 | 14 | 0 | 4 |
| 2068 | 9313071 | 181 | 636 | 10 | 0 | 2 |
| 2069 | 9313072 | 172 | 766 | 12 | 0 | 2 |
| 2070 | 9313073 | 211 | 897 | 28 | 6 | 3 |
| 2071 | 9313074 | 200 | 923 | 21 | 3 | 3 |
| 2072 | 9313075 | 204 | 629 | 18 | 0 | 3 |
| 2073 | 9313076 | 141 | 546 | 4 | 0 | 0 |
| 2074 | 9313077 | 191 | 983 | 11 | 2 | 2 |
| 2075 | 9313078 | 233 | 1232 | 24 | 3 | 3 |
| 2076 | 9313079 | 194 | 913 | 24 | 2 | 2 |
| 2077 | 9313080 | 205 | 876 | 20 | 4 | 1 |
| 2078 | 9313081 | 195 | 936 | 19 | 6 | 1 |
| 2079 | 9313082 | 198 | 946 | 21 | 3 | 1 |
| 2080 | 9313083 | 229 | 1294 | 27 | 3 | 3 |
| 2081 | 9313084 | 203 | 980 | 31 | 1 | 2 |
| 2082 | 9313085 | 182 | 693 | 11 | 2 | 1 |
| 2083 | 9313086 | 227 | 1461 | 25 | 3 | 2 |
| 2084 | 9313087 | 203 | 1105 | 26 | 5 | 4 |
| 2085 | 9313088 | 197 | 874 | 21 | 3 | 2 |
| 2086 | 9313089 | 183 | 817 | 18 | 5 | 2 |
| 2087 | 9313090 | 211 | 984 | 19 | 4 | 1 |
| 2088 | 9313091 | 215 | 1120 | 12 | 3 | 2 |
| 2089 | 9313092 | 222 | 1210 | 17 | 2 | 1 |
| 2090 | 9313093 | 192 | 957 | 10 | 2 | 3 |
| 2091 | 9313094 | 215 | 1179 | 16 | 4 | 2 |
| 2092 | 9313095 | 204 | 1145 | 21 | 0 | 2 |
| 2093 | 9313096 | 182 | 957 | 9 | 0 | 1 |
| 2094 | 9313097 | 178 | 588 | 9 | 2 | 2 |
| 2095 | 9313098 | 186 | 840 | 14 | 2 | 2 |
| 2096 | 9313099 | 224 | 1129 | 22 | 5 | 1 |
| 2097 | 9313100 | 200 | 1003 | 17 | 4 | 2 |
| 2098 | 9313101 | 195 | 973 | 21 | 5 | 2 |
| 2099 | 9313102 | 215 | 1030 | 14 | 5 | 2 |
| 2100 | 9313103 | 223 | 1319 | 26 | 5 | 1 |
| 2101 | 9313104 | 262 | 1649 | 32 | 3 | 1 |
| 2102 | 9313105 | 262 | 1734 | 24 | 0 | 2 |
| 2103 | 9313106 | 202 | 789 | 16 | 3 | 2 |
| 2104 | 9313107 | 239 | 1054 | 28 | 4 | 4 |
| 2105 | 9313108 | 219 | 1237 | 25 | 0 | 1 |
| 2106 | 9313109 | 208 | 1156 | 21 | 4 | 1 |
| 2107 | 9313110 | 204 | 813 | 21 | 5 | 3 |
| 2108 | 9313111 | 267 | 1013 | 20 | 10 | 3 |
| 2109 | 9313112 | 207 | 1058 | 21 | 4 | 4 |
| 2110 | 9313113 | 178 | 660 | 17 | 3 | 2 |
| 2111 | 9313114 | 180 | 841 | 8 | 3 | 1 |

## Throughput

- Turns simulated: 427260 (first play of each game)
- Aggregate: 356.5 turns/s over 1198.4s wall
- Per game thread: 59.5 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
