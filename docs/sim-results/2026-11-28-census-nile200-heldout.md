# Simulation: census-nile200-heldout (2026-11-28)

2112 games, first seed 9411003, brain `scripted`, turn limit off, safety cap 1200, 8 threads, started 2026-11-28T19:27:39Z. Wall time 1829.4s.

Source checkout at run start: `0d54a50ebb189896772be9a15db1a278ed20db2e`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["/home/ubuntu/runs/census/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9411003","--threads","8","--label","census-nile200-heldout","--out-dir","/home/ubuntu/runs/census/out"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 251.4 / 244 / 135-500 |
| Win reason mix | VP hold 92.4%, Capitals 7.1%, Turn limit 0.4%, Draw 0.1% |
| Median end turn | 244 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 7.1% / 92.4% / 0.4% / 0.1% |
| Games reaching the World War era (any empire) | 2102 of 2112 (99.5%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 2870 / 783 / 1953 / 134 |
| Hold break rate | 27.3% of started; 28.6% of resolved (broken / (broken + completed)) |
| Hold wins | 1951 |
| First reach to win, turns (mean / median / min-max) | 13.6 / 9 / 9-250 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 283 |
| Wins by a team another team beat to its target | 145 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1951 | 246.7 / 241 / 135-475 |
| Capitals | 149 | 292.9 / 285 / 181-492 |
| Turn limit | 9 | 500.0 / 500 / 500-500 |
| Draw | 3 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 156 | 7.4% |
| India | 122 | 5.8% |
| Byzantium | 164 | 7.8% |
| Germany | 228 | 10.8% |
| Celts | 217 | 10.3% |
| Mongols | 91 | 4.3% |
| Sparta | 169 | 8.0% |
| Athens | 195 | 9.2% |
| Aztecs | 144 | 6.8% |
| Egypt | 571 | 27.1% |
| Rome | 52 | 2.5% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1951 | 92.4% |
| Conquest | 0 | 0.0% |
| Capitals | 149 | 7.1% |
| Turn limit | 9 | 0.4% |
| Draw | 3 | 0.1% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 156 | 10.2% |
| India | 1536 | 122 | 7.9% |
| Byzantium | 1536 | 164 | 10.7% |
| Germany | 1536 | 228 | 14.8% |
| Celts | 1536 | 217 | 14.1% |
| Mongols | 1536 | 91 | 5.9% |
| Sparta | 1536 | 169 | 11.0% |
| Athens | 1536 | 195 | 12.7% |
| Aztecs | 1536 | 144 | 9.4% |
| Egypt | 1536 | 571 | 37.2% |
| Rome | 1536 | 52 | 3.4% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2109 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 156 | 10.2% |
| India | Hard | 1536 | 122 | 7.9% |
| Byzantium | Hard | 1536 | 164 | 10.7% |
| Germany | Hard | 1536 | 228 | 14.8% |
| Celts | Hard | 1536 | 217 | 14.1% |
| Mongols | Hard | 1536 | 91 | 5.9% |
| Sparta | Hard | 1536 | 169 | 11.0% |
| Athens | Hard | 1536 | 195 | 12.7% |
| Aztecs | Hard | 1536 | 144 | 9.4% |
| Egypt | Hard | 1536 | 571 | 37.2% |
| Rome | Hard | 1536 | 52 | 3.4% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 131 | 8.5% | 134 | 166 | 218 | 294 | 469 |
| India | 1536 | 555 | 36.1% | 44 | 90 | 125 | 224 | 409 |
| Byzantium | 1536 | 769 | 50.1% | 69 | 88 | 120 | 172 | 326 |
| Germany | 1536 | 429 | 27.9% | 92 | 133 | 175 | 241 | 409 |
| Celts | 1536 | 991 | 64.5% | 31 | 191 | 210 | 210 | 259 |
| Mongols | 1536 | 128 | 8.3% | 89 | 180 | 216 | 294 | 329 |
| Sparta | 1536 | 197 | 12.8% | 133 | 177 | 228 | 297 | 389 |
| Athens | 1536 | 547 | 35.6% | 121 | 188 | 255 | 255 | 255 |
| Aztecs | 1536 | 478 | 31.1% | 144 | 205 | 225 | 240 | 329 |
| Egypt | 1536 | 606 | 39.5% | 119 | 175 | 214 | 284 | 435 |
| Rome | 1536 | 47 | 3.1% | 134 | 153 | 213 | 326 | 466 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 480 | 220 | 480 | 331 | 99 | 134 | 0 | - | - | 838 | 200 | 11.2 | 0.8 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 2 | 471 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 135 | 193 | 244 | 314 | 500 |
| Winning team VP | 1 | 10 | 10 | 13 | 19 |
| First Soldier completed (turn, per empire) | 6 | 8 | 12 | 54 | 308 |
| First Settler completed (turn, per empire) | 4 | 9 | 16 | 30 | 220 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 7 | 15 | 23 | 51 | 244 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16148 | 748 |
| First Settler completed | 14577 | 2319 |
| First city founded | 16896 | 0 |
| Second city founded | 15556 | 1340 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 5479 |
| 1 | 2647 |
| 2 | 1809 |
| 3 | 1279 |
| 4 | 963 |
| 5 | 818 |
| 6 | 621 |
| 7 | 491 |
| 8 | 360 |
| 9 | 288 |
| 10 | 1076 |
| 11 | 550 |
| 12 | 276 |
| 13 | 130 |
| 14 | 70 |
| 15 | 25 |
| 16 | 11 |
| 17 | 2 |
| 19 | 1 |

## End state

- Average game length: 251.4 turns
- Average cities per empire: 4.19
- Average techs per empire: 29.09
- Average eliminations per game: 3.25

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2109 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4492** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 9315 | 576 | 6.2% | 55.1% | 27.3% |
| Wide | 4224 | 1411 | 33.4% | 25.0% | 66.9% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 14 | 1 | 7.1% | 0.1% | 0.0% |
| Economic | 698 | 113 | 16.2% | 4.1% | 5.4% |
| Generalist | 2645 | 8 | 0.3% | 15.7% | 0.4% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 16.6% / 2.4% (1945) | n/a / n/a (0) | 42.4% / 6.0% (14) | 21.4% / 5.9% (589) | 85.8% / 1.6% (1756) |
| Wide | 80.9% / 2.4% (1945) | — | n/a / n/a (0) | 78.8% / 5.8% (13) | 57.4% / 3.1% (529) | 96.9% / 0.4% (1622) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 51.7% / 6.0% (14) | 15.4% / 5.8% (13) | n/a / n/a (0) | — | 0.0% / 0.0% (4) | 92.3% / 3.8% (13) |
| Economic | 72.7% / 5.9% (589) | 39.5% / 3.1% (529) | n/a / n/a (0) | 100.0% / 0.0% (4) | — | 95.0% / 1.6% (462) |
| Generalist | 12.6% / 1.6% (1756) | 2.7% / 0.4% (1622) | n/a / n/a (0) | 3.8% / 3.8% (13) | 3.5% / 1.6% (462) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 23 / 577 | 116 / 499 | 0 / 0 | 0 / 1 | 17 / 138 | 0 / 321 |
| India | 54 / 927 | 67 / 261 | 0 / 0 | 0 / 0 | 0 / 6 | 1 / 342 |
| Byzantium | 48 / 702 | 106 / 419 | 0 / 0 | 0 / 3 | 10 / 111 | 0 / 301 |
| Germany | 53 / 669 | 158 / 487 | 0 / 0 | 0 / 5 | 15 / 49 | 2 / 326 |
| Celts | 36 / 618 | 171 / 533 | 0 / 0 | 0 / 0 | 10 / 92 | 0 / 293 |
| Mongols | 54 / 1158 | 34 / 101 | 0 / 0 | 0 / 0 | 3 / 8 | 0 / 269 |
| Sparta | 86 / 1272 | 71 / 207 | 0 / 0 | 1 / 2 | 10 / 34 | 1 / 21 |
| Athens | 28 / 611 | 146 / 503 | 0 / 0 | 0 / 1 | 18 / 90 | 3 / 331 |
| Aztecs | 39 / 763 | 94 / 381 | 0 / 0 | 0 / 1 | 10 / 84 | 1 / 307 |
| Egypt | 111 / 593 | 444 / 817 | 0 / 0 | 0 / 1 | 16 / 73 | 0 / 52 |
| Rome | 44 / 1425 | 4 / 16 | 0 / 0 | 0 / 0 | 4 / 13 | 0 / 82 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2109 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 32227/2112 | 15.259 | 2112/2112 (100.0%) |
| Peace offers | 210141/2112 | 99.499 | 2112/2112 (100.0%) |
| Peace agreements | 25215/2112 | 11.939 | 2112/2112 (100.0%) |
| Battles | 2271344/2112 | 1075.447 | 2112/2112 (100.0%) |
| City captures | 54231/2112 | 25.678 | 2112/2112 (100.0%) |
| Settler captures | 6847/2112 | 3.242 | 1952/2112 (92.4%) |
| Eliminations | 6856/2112 | 3.246 | 2095/2112 (99.2%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 12766/16896 | 12766/16896 | 6868/2109 |
| Faction goals | 7878/16896 | 7878/16896 | 3230/2109 |
| Era objectives | 28133/16896 | 28133/16896 | 9379/2109 |
| Capitals taken | 5298/16896 | 5298/16896 | 3299/2109 |
| Total VP | 54075/16896 | 54075/16896 | 22776/2109 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 191/1426 (13.4%) | 1 |
| Tied leaders (winner in set) | 435/686 (63.4%) | 2 |
| Any leader set | 626/2112 (29.6%) | 3 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15692/16896 | 5 | 20 | 28 | 33 | 230 | -2.4 (2109) |
| Medieval | 14844/16896 | 33 | 58 | 62 | 67 | 257 | -2.6 (2109) |
| Renaissance | 14660/16896 | 65 | 84 | 91 | 103 | 308 | -5.2 (2109) |
| Industrial | 13966/16896 | 87 | 111 | 122 | 144 | 311 | -8.7 (2109) |
| Machine Age | 12041/16896 | 112 | 140 | 154 | 182 | 330 | -11.8 (2109) |
| World War | 9334/16896 | 129 | 163 | 182 | 213 | 390 | -13.0 (2095) |
| Modern | 6443/16896 | 148 | 186 | 212 | 248 | 462 | -12.8 (1901) |
| Future | 3621/16896 | 170 | 208 | 240 | 271 | 448 | -10.0 (1385) |

Research idle turns (techs left, no research set): 16, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16825/16896 | 9 | 3173 BC | 6000 BC |
| Ancient | Bronze Working | 14923/16896 | 18 | 2242 BC | 3300 BC |
| Ancient | Masonry | 16893/16896 | 12 | 2863 BC | 3000 BC |
| Ancient | Currency | 15895/16896 | 27 | 1311 BC | 600 BC |
| Ancient | Writing | 16005/16896 | 24 | 1621 BC | 3200 BC |
| Classical | Mathematics | 15031/16896 | 44 | 301 BC | 300 BC |
| Classical | Engineering | 14912/16896 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15176/16896 | 38 | 601 BC | 1200 BC |
| Classical | Code of Laws | 14866/16896 | 59 | 450 AD | 1754 BC |
| Classical | Philosophy | 14847/16896 | 61 | 530 AD | 500 BC |
| Medieval | Feudalism | 14794/16896 | 76 | 980 AD | n/a |
| Medieval | Machinery | 14817/16896 | 70 | 800 AD | n/a |
| Medieval | Chivalry | 13411/16896 | 81 | 1130 AD | n/a |
| Medieval | Education | 14707/16896 | 87 | 1310 AD | 1088 AD |
| Medieval | Crop Rotation | 14672/16896 | 90 | 1400 AD | n/a |
| Renaissance | Gunpowder | 14573/16896 | 98 | 1480 AD | n/a |
| Renaissance | Metallurgy | 14380/16896 | 109 | 1590 AD | n/a |
| Renaissance | Military Engineering | 14431/16896 | 106 | 1560 AD | n/a |
| Renaissance | Banking | 14140/16896 | 119 | 1690 AD | 1397 AD |
| Renaissance | Printing Press | 14014/16896 | 120 | 1700 AD | 1440 AD |
| Industrial | Rifling | 12723/16896 | 144 | 1820 AD | n/a |
| Industrial | Military Science | 13232/16896 | 136 | 1790 AD | n/a |
| Industrial | Ballistics | 12938/16896 | 147 | 1831 AD | n/a |
| Industrial | Industrialization | 13597/16896 | 131 | 1772 AD | 1769 AD |
| Industrial | Railways | 12047/16896 | 154 | 1857 AD | 1825 AD |
| Machine Age | Replaceable Parts | 10729/16896 | 169 | 1890 AD | 1800 AD |
| Machine Age | Combustion | 11384/16896 | 163 | 1883 AD | 1876 AD |
| Machine Age | Steel | 10812/16896 | 167 | 1887 AD | 1856 AD |
| Machine Age | Flight | 9878/16896 | 177 | 1899 AD | 1903 AD |
| Machine Age | Electricity | 9413/16896 | 182 | 1904 AD | 1879 AD |
| World War | Mass Mobilisation | 7865/16896 | 197 | 1924 AD | n/a |
| World War | Rocketry | 7455/16896 | 201 | 1929 AD | 1926 AD |
| World War | Armoured Warfare | 7042/16896 | 206 | 1937 AD | 1916 AD |
| World War | Air Power | 6729/16896 | 210 | 1942 AD | n/a |
| World War | Electronics | 8647/16896 | 189 | 1912 AD | n/a |
| Modern | Mechanised Warfare | 4855/16896 | 225 | 1974 AD | n/a |
| Modern | Composite Armour | 4463/16896 | 229 | 1983 AD | n/a |
| Modern | Guided Missiles | 4205/16896 | 234 | 1995 AD | n/a |
| Modern | Jet Engines | 4025/16896 | 237 | 2002 AD | 1939 AD |
| Modern | Green Revolution | 5586/16896 | 219 | 1959 AD | n/a |
| Future | Autonomous Systems | 2573/16896 | 252 | 2028 AD | n/a |
| Future | Robotics | 2178/16896 | 256 | 2032 AD | n/a |
| Future | Fusion Power | 2061/16896 | 256 | 2032 AD | n/a |
| Future | Stealth Technology | 2908/16896 | 248 | 2022 AD | n/a |
| Future | Recursive AI | 1825/16896 | 256 | 2032 AD | n/a |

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
| 0 | 0.00 | 37.87 |
| 1 | 67.97 | 8.21 |
| 2 | 19.76 | 3.05 |
| 3 | 5.03 | 0.71 |
| 4 | 0.93 | 0.16 |
| 5 | 0.17 | 0.03 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 9411003 | 251 | 1192 | 31 | 4 | 3 |
| 1 | 9411004 | 293 | 1293 | 36 | 1 | 4 |
| 2 | 9411005 | 279 | 1470 | 30 | 3 | 2 |
| 3 | 9411006 | 221 | 938 | 26 | 6 | 3 |
| 4 | 9411007 | 273 | 984 | 39 | 4 | 5 |
| 5 | 9411008 | 268 | 999 | 21 | 1 | 4 |
| 6 | 9411009 | 269 | 1152 | 28 | 2 | 3 |
| 7 | 9411010 | 252 | 872 | 22 | 0 | 3 |
| 8 | 9411011 | 278 | 1382 | 29 | 6 | 5 |
| 9 | 9411012 | 206 | 778 | 16 | 4 | 1 |
| 10 | 9411013 | 207 | 754 | 32 | 6 | 2 |
| 11 | 9411014 | 227 | 686 | 21 | 7 | 3 |
| 12 | 9411015 | 285 | 1152 | 32 | 5 | 4 |
| 13 | 9411016 | 232 | 1014 | 24 | 2 | 3 |
| 14 | 9411017 | 282 | 1106 | 14 | 0 | 3 |
| 15 | 9411018 | 181 | 701 | 11 | 1 | 2 |
| 16 | 9411019 | 243 | 1133 | 38 | 4 | 6 |
| 17 | 9411020 | 440 | 1526 | 43 | 2 | 5 |
| 18 | 9411021 | 269 | 1369 | 27 | 3 | 3 |
| 19 | 9411022 | 340 | 1155 | 24 | 2 | 4 |
| 20 | 9411023 | 264 | 1252 | 23 | 3 | 2 |
| 21 | 9411024 | 200 | 801 | 15 | 0 | 4 |
| 22 | 9411025 | 261 | 1151 | 16 | 3 | 2 |
| 23 | 9411026 | 251 | 1079 | 18 | 7 | 5 |
| 24 | 9411027 | 263 | 799 | 21 | 3 | 3 |
| 25 | 9411028 | 455 | 1839 | 51 | 3 | 5 |
| 26 | 9411029 | 186 | 741 | 21 | 1 | 2 |
| 27 | 9411030 | 296 | 1449 | 27 | 2 | 4 |
| 28 | 9411031 | 207 | 866 | 24 | 2 | 4 |
| 29 | 9411032 | 344 | 1633 | 28 | 2 | 4 |
| 30 | 9411033 | 221 | 983 | 19 | 0 | 5 |
| 31 | 9411034 | 279 | 1231 | 30 | 3 | 4 |
| 32 | 9411035 | 247 | 1101 | 27 | 5 | 3 |
| 33 | 9411036 | 259 | 1258 | 27 | 0 | 4 |
| 34 | 9411037 | 267 | 1242 | 26 | 0 | 3 |
| 35 | 9411038 | 248 | 1038 | 20 | 4 | 3 |
| 36 | 9411039 | 254 | 930 | 18 | 4 | 3 |
| 37 | 9411040 | 333 | 995 | 30 | 4 | 4 |
| 38 | 9411041 | 279 | 983 | 22 | 1 | 3 |
| 39 | 9411042 | 237 | 1272 | 13 | 1 | 4 |
| 40 | 9411043 | 250 | 1073 | 33 | 6 | 4 |
| 41 | 9411044 | 247 | 1095 | 29 | 5 | 3 |
| 42 | 9411045 | 186 | 696 | 26 | 1 | 1 |
| 43 | 9411046 | 264 | 1114 | 28 | 0 | 3 |
| 44 | 9411047 | 177 | 661 | 19 | 1 | 4 |
| 45 | 9411048 | 311 | 1367 | 27 | 1 | 4 |
| 46 | 9411049 | 251 | 1257 | 32 | 3 | 4 |
| 47 | 9411050 | 282 | 1110 | 25 | 0 | 3 |
| 48 | 9411051 | 291 | 1279 | 41 | 6 | 4 |
| 49 | 9411052 | 216 | 913 | 19 | 0 | 2 |
| 50 | 9411053 | 188 | 888 | 28 | 0 | 2 |
| 51 | 9411054 | 210 | 1002 | 25 | 5 | 3 |
| 52 | 9411055 | 304 | 1108 | 42 | 1 | 3 |
| 53 | 9411056 | 204 | 687 | 19 | 1 | 3 |
| 54 | 9411057 | 179 | 680 | 18 | 1 | 4 |
| 55 | 9411058 | 263 | 1030 | 34 | 4 | 4 |
| 56 | 9411059 | 280 | 1515 | 35 | 5 | 3 |
| 57 | 9411060 | 176 | 570 | 11 | 2 | 2 |
| 58 | 9411061 | 368 | 1933 | 43 | 3 | 3 |
| 59 | 9411062 | 188 | 654 | 17 | 2 | 2 |
| 60 | 9411063 | 311 | 1286 | 37 | 2 | 1 |
| 61 | 9411064 | 296 | 1367 | 41 | 6 | 3 |
| 62 | 9411065 | 288 | 1381 | 35 | 6 | 3 |
| 63 | 9411066 | 182 | 642 | 19 | 5 | 3 |
| 64 | 9411067 | 194 | 997 | 24 | 4 | 2 |
| 65 | 9411068 | 232 | 1168 | 20 | 2 | 4 |
| 66 | 9411069 | 284 | 1487 | 38 | 4 | 4 |
| 67 | 9411070 | 282 | 1403 | 29 | 6 | 4 |
| 68 | 9411071 | 228 | 862 | 12 | 1 | 5 |
| 69 | 9411072 | 237 | 1032 | 29 | 2 | 4 |
| 70 | 9411073 | 250 | 1208 | 10 | 7 | 2 |
| 71 | 9411074 | 266 | 1032 | 24 | 7 | 2 |
| 72 | 9411075 | 295 | 1238 | 36 | 2 | 4 |
| 73 | 9411076 | 213 | 934 | 17 | 3 | 5 |
| 74 | 9411077 | 210 | 838 | 9 | 2 | 2 |
| 75 | 9411078 | 223 | 952 | 36 | 1 | 3 |
| 76 | 9411079 | 240 | 1254 | 18 | 1 | 3 |
| 77 | 9411080 | 244 | 1263 | 11 | 2 | 3 |
| 78 | 9411081 | 245 | 1329 | 44 | 1 | 4 |
| 79 | 9411082 | 256 | 1283 | 40 | 1 | 4 |
| 80 | 9411083 | 293 | 1277 | 19 | 4 | 5 |
| 81 | 9411084 | 230 | 965 | 18 | 7 | 2 |
| 82 | 9411085 | 217 | 998 | 6 | 4 | 5 |
| 83 | 9411086 | 235 | 946 | 28 | 2 | 4 |
| 84 | 9411087 | 242 | 952 | 20 | 2 | 2 |
| 85 | 9411088 | 246 | 690 | 35 | 1 | 5 |
| 86 | 9411089 | 255 | 1156 | 29 | 3 | 4 |
| 87 | 9411090 | 247 | 1233 | 23 | 1 | 3 |
| 88 | 9411091 | 231 | 880 | 27 | 4 | 3 |
| 89 | 9411092 | 314 | 1318 | 42 | 8 | 3 |
| 90 | 9411093 | 296 | 968 | 33 | 5 | 6 |
| 91 | 9411094 | 224 | 964 | 20 | 2 | 2 |
| 92 | 9411095 | 287 | 1032 | 38 | 3 | 5 |
| 93 | 9411096 | 245 | 1003 | 23 | 1 | 3 |
| 94 | 9411097 | 236 | 1127 | 13 | 9 | 1 |
| 95 | 9411098 | 261 | 1037 | 31 | 0 | 4 |
| 96 | 9411099 | 270 | 1097 | 32 | 3 | 5 |
| 97 | 9411100 | 241 | 743 | 29 | 3 | 3 |
| 98 | 9411101 | 309 | 1626 | 44 | 6 | 4 |
| 99 | 9411102 | 212 | 1048 | 27 | 7 | 2 |
| 100 | 9411103 | 202 | 777 | 22 | 3 | 4 |
| 101 | 9411104 | 220 | 972 | 16 | 5 | 2 |
| 102 | 9411105 | 248 | 990 | 23 | 8 | 6 |
| 103 | 9411106 | 252 | 1048 | 9 | 1 | 4 |
| 104 | 9411107 | 229 | 930 | 27 | 2 | 3 |
| 105 | 9411108 | 231 | 969 | 28 | 5 | 3 |
| 106 | 9411109 | 216 | 853 | 25 | 3 | 3 |
| 107 | 9411110 | 241 | 1105 | 23 | 4 | 5 |
| 108 | 9411111 | 235 | 1311 | 26 | 0 | 3 |
| 109 | 9411112 | 292 | 1171 | 26 | 1 | 4 |
| 110 | 9411113 | 500 | 2053 | 37 | 13 | 6 |
| 111 | 9411114 | 271 | 1085 | 31 | 1 | 4 |
| 112 | 9411115 | 165 | 677 | 15 | 0 | 2 |
| 113 | 9411116 | 318 | 1389 | 36 | 2 | 5 |
| 114 | 9411117 | 263 | 1086 | 36 | 3 | 2 |
| 115 | 9411118 | 281 | 965 | 24 | 2 | 5 |
| 116 | 9411119 | 255 | 1045 | 23 | 6 | 5 |
| 117 | 9411120 | 310 | 1076 | 26 | 3 | 4 |
| 118 | 9411121 | 266 | 880 | 26 | 3 | 3 |
| 119 | 9411122 | 210 | 828 | 21 | 3 | 2 |
| 120 | 9411123 | 194 | 759 | 29 | 3 | 1 |
| 121 | 9411124 | 291 | 1185 | 36 | 1 | 6 |
| 122 | 9411125 | 236 | 768 | 22 | 2 | 4 |
| 123 | 9411126 | 432 | 1501 | 39 | 2 | 5 |
| 124 | 9411127 | 230 | 1078 | 19 | 2 | 4 |
| 125 | 9411128 | 274 | 1110 | 32 | 1 | 5 |
| 126 | 9411129 | 277 | 1392 | 21 | 3 | 1 |
| 127 | 9411130 | 308 | 1499 | 33 | 6 | 5 |
| 128 | 9411131 | 250 | 1193 | 22 | 2 | 3 |
| 129 | 9411132 | 312 | 1573 | 31 | 1 | 2 |
| 130 | 9411133 | 275 | 981 | 25 | 5 | 3 |
| 131 | 9411134 | 186 | 825 | 20 | 1 | 4 |
| 132 | 9411135 | 267 | 738 | 24 | 2 | 5 |
| 133 | 9411136 | 331 | 1841 | 42 | 2 | 4 |
| 134 | 9411137 | 334 | 1390 | 35 | 3 | 4 |
| 135 | 9411138 | 205 | 1253 | 22 | 3 | 1 |
| 136 | 9411139 | 254 | 1009 | 21 | 1 | 4 |
| 137 | 9411140 | 192 | 721 | 20 | 7 | 2 |
| 138 | 9411141 | 240 | 939 | 30 | 5 | 3 |
| 139 | 9411142 | 256 | 1204 | 32 | 0 | 4 |
| 140 | 9411143 | 241 | 1181 | 24 | 1 | 5 |
| 141 | 9411144 | 243 | 1149 | 30 | 0 | 4 |
| 142 | 9411145 | 258 | 1073 | 32 | 3 | 2 |
| 143 | 9411146 | 252 | 989 | 21 | 2 | 4 |
| 144 | 9411147 | 270 | 1402 | 28 | 0 | 1 |
| 145 | 9411148 | 274 | 1327 | 30 | 10 | 3 |
| 146 | 9411149 | 197 | 643 | 22 | 4 | 4 |
| 147 | 9411150 | 224 | 687 | 26 | 2 | 5 |
| 148 | 9411151 | 243 | 1283 | 28 | 2 | 3 |
| 149 | 9411152 | 222 | 906 | 24 | 2 | 1 |
| 150 | 9411153 | 212 | 951 | 28 | 2 | 4 |
| 151 | 9411154 | 263 | 1000 | 32 | 6 | 4 |
| 152 | 9411155 | 294 | 1370 | 31 | 7 | 4 |
| 153 | 9411156 | 287 | 1414 | 35 | 4 | 3 |
| 154 | 9411157 | 246 | 1000 | 23 | 5 | 3 |
| 155 | 9411158 | 270 | 1577 | 34 | 5 | 4 |
| 156 | 9411159 | 229 | 1006 | 26 | 2 | 4 |
| 157 | 9411160 | 222 | 827 | 19 | 5 | 3 |
| 158 | 9411161 | 275 | 1118 | 33 | 5 | 1 |
| 159 | 9411162 | 288 | 1341 | 31 | 5 | 3 |
| 160 | 9411163 | 314 | 1598 | 32 | 2 | 5 |
| 161 | 9411164 | 228 | 965 | 16 | 4 | 0 |
| 162 | 9411165 | 244 | 1004 | 28 | 3 | 1 |
| 163 | 9411166 | 243 | 1312 | 23 | 4 | 3 |
| 164 | 9411167 | 276 | 992 | 31 | 11 | 4 |
| 165 | 9411168 | 248 | 1206 | 17 | 3 | 2 |
| 166 | 9411169 | 215 | 982 | 19 | 4 | 3 |
| 167 | 9411170 | 223 | 1010 | 30 | 5 | 5 |
| 168 | 9411171 | 268 | 1421 | 39 | 1 | 4 |
| 169 | 9411172 | 265 | 1024 | 28 | 6 | 4 |
| 170 | 9411173 | 195 | 705 | 19 | 2 | 2 |
| 171 | 9411174 | 306 | 1385 | 26 | 3 | 2 |
| 172 | 9411175 | 230 | 938 | 15 | 7 | 4 |
| 173 | 9411176 | 272 | 1199 | 26 | 3 | 6 |
| 174 | 9411177 | 337 | 1258 | 25 | 3 | 6 |
| 175 | 9411178 | 317 | 1418 | 25 | 2 | 3 |
| 176 | 9411179 | 222 | 1040 | 17 | 5 | 2 |
| 177 | 9411180 | 194 | 578 | 15 | 1 | 4 |
| 178 | 9411181 | 241 | 997 | 17 | 3 | 2 |
| 179 | 9411182 | 242 | 888 | 30 | 4 | 4 |
| 180 | 9411183 | 295 | 1099 | 26 | 5 | 4 |
| 181 | 9411184 | 194 | 676 | 9 | 1 | 1 |
| 182 | 9411185 | 273 | 1269 | 36 | 3 | 4 |
| 183 | 9411186 | 207 | 706 | 21 | 1 | 5 |
| 184 | 9411187 | 279 | 929 | 29 | 0 | 6 |
| 185 | 9411188 | 236 | 852 | 16 | 3 | 4 |
| 186 | 9411189 | 196 | 805 | 20 | 5 | 2 |
| 187 | 9411190 | 318 | 1444 | 27 | 4 | 3 |
| 188 | 9411191 | 252 | 982 | 30 | 4 | 5 |
| 189 | 9411192 | 318 | 1506 | 50 | 5 | 3 |
| 190 | 9411193 | 248 | 941 | 21 | 7 | 4 |
| 191 | 9411194 | 313 | 1471 | 32 | 2 | 5 |
| 192 | 9411195 | 246 | 1059 | 28 | 4 | 3 |
| 193 | 9411196 | 245 | 1101 | 24 | 7 | 4 |
| 194 | 9411197 | 221 | 1157 | 13 | 0 | 1 |
| 195 | 9411198 | 217 | 901 | 19 | 6 | 3 |
| 196 | 9411199 | 238 | 990 | 22 | 6 | 3 |
| 197 | 9411200 | 265 | 1150 | 17 | 6 | 1 |
| 198 | 9411201 | 278 | 1261 | 39 | 5 | 4 |
| 199 | 9411202 | 285 | 1408 | 28 | 5 | 2 |
| 200 | 9411203 | 252 | 1239 | 24 | 3 | 4 |
| 201 | 9411204 | 279 | 1250 | 25 | 2 | 3 |
| 202 | 9411205 | 325 | 1550 | 45 | 0 | 5 |
| 203 | 9411206 | 236 | 908 | 30 | 5 | 3 |
| 204 | 9411207 | 349 | 1474 | 22 | 7 | 3 |
| 205 | 9411208 | 213 | 872 | 20 | 3 | 4 |
| 206 | 9411209 | 291 | 1291 | 33 | 3 | 3 |
| 207 | 9411210 | 202 | 745 | 28 | 7 | 2 |
| 208 | 9411211 | 253 | 1356 | 26 | 3 | 2 |
| 209 | 9411212 | 205 | 780 | 15 | 2 | 3 |
| 210 | 9411213 | 383 | 1578 | 47 | 5 | 5 |
| 211 | 9411214 | 261 | 853 | 28 | 3 | 5 |
| 212 | 9411215 | 247 | 798 | 24 | 0 | 4 |
| 213 | 9411216 | 313 | 1141 | 32 | 0 | 5 |
| 214 | 9411217 | 282 | 1564 | 35 | 2 | 3 |
| 215 | 9411218 | 234 | 844 | 27 | 3 | 5 |
| 216 | 9411219 | 291 | 1434 | 38 | 2 | 4 |
| 217 | 9411220 | 225 | 1043 | 18 | 5 | 3 |
| 218 | 9411221 | 203 | 1020 | 23 | 5 | 1 |
| 219 | 9411222 | 210 | 813 | 23 | 1 | 4 |
| 220 | 9411223 | 327 | 1334 | 39 | 3 | 6 |
| 221 | 9411224 | 235 | 1059 | 35 | 3 | 5 |
| 222 | 9411225 | 189 | 576 | 18 | 1 | 3 |
| 223 | 9411226 | 202 | 773 | 9 | 1 | 3 |
| 224 | 9411227 | 214 | 805 | 17 | 2 | 3 |
| 225 | 9411228 | 213 | 795 | 21 | 3 | 4 |
| 226 | 9411229 | 238 | 939 | 24 | 1 | 2 |
| 227 | 9411230 | 241 | 1306 | 33 | 3 | 5 |
| 228 | 9411231 | 176 | 690 | 17 | 5 | 2 |
| 229 | 9411232 | 282 | 1361 | 35 | 1 | 4 |
| 230 | 9411233 | 257 | 1134 | 30 | 2 | 3 |
| 231 | 9411234 | 254 | 1198 | 36 | 6 | 3 |
| 232 | 9411235 | 276 | 1312 | 25 | 7 | 3 |
| 233 | 9411236 | 236 | 825 | 25 | 3 | 4 |
| 234 | 9411237 | 239 | 1117 | 29 | 0 | 2 |
| 235 | 9411238 | 220 | 1201 | 24 | 1 | 3 |
| 236 | 9411239 | 293 | 1355 | 40 | 7 | 3 |
| 237 | 9411240 | 227 | 1077 | 28 | 0 | 2 |
| 238 | 9411241 | 249 | 1043 | 31 | 2 | 3 |
| 239 | 9411242 | 352 | 2000 | 44 | 3 | 3 |
| 240 | 9411243 | 241 | 772 | 24 | 5 | 6 |
| 241 | 9411244 | 290 | 1626 | 28 | 7 | 5 |
| 242 | 9411245 | 500 | 2681 | 53 | 9 | 5 |
| 243 | 9411246 | 301 | 1569 | 34 | 4 | 3 |
| 244 | 9411247 | 263 | 1117 | 34 | 1 | 4 |
| 245 | 9411248 | 228 | 1068 | 28 | 2 | 4 |
| 246 | 9411249 | 240 | 1298 | 26 | 2 | 3 |
| 247 | 9411250 | 303 | 1403 | 17 | 3 | 3 |
| 248 | 9411251 | 226 | 1058 | 24 | 4 | 4 |
| 249 | 9411252 | 202 | 752 | 20 | 6 | 3 |
| 250 | 9411253 | 242 | 932 | 14 | 2 | 5 |
| 251 | 9411254 | 182 | 798 | 18 | 3 | 2 |
| 252 | 9411255 | 319 | 1630 | 19 | 4 | 4 |
| 253 | 9411256 | 182 | 783 | 12 | 4 | 4 |
| 254 | 9411257 | 277 | 989 | 26 | 12 | 2 |
| 255 | 9411258 | 231 | 914 | 25 | 3 | 4 |
| 256 | 9411259 | 226 | 1000 | 15 | 0 | 1 |
| 257 | 9411260 | 258 | 1010 | 22 | 5 | 2 |
| 258 | 9411261 | 236 | 959 | 25 | 4 | 5 |
| 259 | 9411262 | 209 | 767 | 23 | 2 | 3 |
| 260 | 9411263 | 223 | 1056 | 15 | 1 | 4 |
| 261 | 9411264 | 300 | 1153 | 27 | 6 | 4 |
| 262 | 9411265 | 231 | 788 | 23 | 4 | 3 |
| 263 | 9411266 | 206 | 940 | 22 | 3 | 4 |
| 264 | 9411267 | 233 | 1069 | 27 | 4 | 4 |
| 265 | 9411268 | 210 | 626 | 14 | 9 | 1 |
| 266 | 9411269 | 261 | 1042 | 28 | 6 | 4 |
| 267 | 9411270 | 225 | 860 | 22 | 2 | 4 |
| 268 | 9411271 | 185 | 866 | 24 | 7 | 0 |
| 269 | 9411272 | 290 | 1188 | 22 | 2 | 5 |
| 270 | 9411273 | 228 | 1015 | 16 | 10 | 4 |
| 271 | 9411274 | 207 | 845 | 25 | 2 | 4 |
| 272 | 9411275 | 391 | 1596 | 44 | 1 | 5 |
| 273 | 9411276 | 263 | 1171 | 29 | 4 | 3 |
| 274 | 9411277 | 192 | 663 | 14 | 1 | 2 |
| 275 | 9411278 | 203 | 808 | 16 | 4 | 2 |
| 276 | 9411279 | 323 | 1561 | 43 | 6 | 6 |
| 277 | 9411280 | 222 | 807 | 18 | 4 | 3 |
| 278 | 9411281 | 213 | 786 | 23 | 3 | 3 |
| 279 | 9411282 | 295 | 1255 | 26 | 1 | 3 |
| 280 | 9411283 | 209 | 811 | 27 | 2 | 4 |
| 281 | 9411284 | 207 | 662 | 17 | 6 | 3 |
| 282 | 9411285 | 277 | 951 | 20 | 2 | 4 |
| 283 | 9411286 | 220 | 867 | 30 | 4 | 4 |
| 284 | 9411287 | 258 | 1083 | 24 | 1 | 4 |
| 285 | 9411288 | 233 | 941 | 19 | 1 | 5 |
| 286 | 9411289 | 230 | 786 | 24 | 2 | 3 |
| 287 | 9411290 | 201 | 844 | 20 | 2 | 2 |
| 288 | 9411291 | 243 | 870 | 28 | 4 | 5 |
| 289 | 9411292 | 195 | 1001 | 21 | 0 | 2 |
| 290 | 9411293 | 293 | 1398 | 28 | 1 | 4 |
| 291 | 9411294 | 180 | 571 | 18 | 1 | 1 |
| 292 | 9411295 | 389 | 1532 | 47 | 3 | 3 |
| 293 | 9411296 | 203 | 842 | 19 | 2 | 2 |
| 294 | 9411297 | 233 | 1130 | 20 | 0 | 3 |
| 295 | 9411298 | 189 | 798 | 18 | 3 | 2 |
| 296 | 9411299 | 286 | 1201 | 41 | 1 | 2 |
| 297 | 9411300 | 288 | 1116 | 30 | 5 | 4 |
| 298 | 9411301 | 290 | 1127 | 27 | 2 | 4 |
| 299 | 9411302 | 220 | 891 | 18 | 0 | 2 |
| 300 | 9411303 | 302 | 1311 | 35 | 3 | 2 |
| 301 | 9411304 | 303 | 1363 | 31 | 1 | 3 |
| 302 | 9411305 | 266 | 1094 | 19 | 6 | 3 |
| 303 | 9411306 | 285 | 984 | 10 | 2 | 5 |
| 304 | 9411307 | 182 | 811 | 19 | 1 | 3 |
| 305 | 9411308 | 164 | 599 | 13 | 0 | 2 |
| 306 | 9411309 | 215 | 1007 | 18 | 2 | 5 |
| 307 | 9411310 | 171 | 775 | 14 | 2 | 1 |
| 308 | 9411311 | 288 | 1203 | 36 | 7 | 4 |
| 309 | 9411312 | 244 | 992 | 23 | 1 | 4 |
| 310 | 9411313 | 260 | 1179 | 35 | 2 | 4 |
| 311 | 9411314 | 238 | 1140 | 30 | 4 | 2 |
| 312 | 9411315 | 278 | 1214 | 37 | 1 | 3 |
| 313 | 9411316 | 195 | 670 | 26 | 1 | 5 |
| 314 | 9411317 | 249 | 958 | 32 | 2 | 3 |
| 315 | 9411318 | 157 | 541 | 12 | 0 | 1 |
| 316 | 9411319 | 231 | 1166 | 25 | 2 | 2 |
| 317 | 9411320 | 221 | 917 | 23 | 1 | 4 |
| 318 | 9411321 | 300 | 1268 | 33 | 5 | 3 |
| 319 | 9411322 | 239 | 1217 | 18 | 7 | 2 |
| 320 | 9411323 | 213 | 900 | 23 | 3 | 2 |
| 321 | 9411324 | 238 | 1277 | 25 | 1 | 2 |
| 322 | 9411325 | 203 | 985 | 17 | 5 | 3 |
| 323 | 9411326 | 310 | 1477 | 42 | 4 | 4 |
| 324 | 9411327 | 290 | 1326 | 35 | 7 | 3 |
| 325 | 9411328 | 285 | 1353 | 44 | 3 | 3 |
| 326 | 9411329 | 189 | 601 | 17 | 3 | 3 |
| 327 | 9411330 | 253 | 1130 | 25 | 4 | 3 |
| 328 | 9411331 | 228 | 975 | 34 | 4 | 4 |
| 329 | 9411332 | 252 | 1429 | 30 | 6 | 4 |
| 330 | 9411333 | 200 | 957 | 13 | 6 | 3 |
| 331 | 9411334 | 214 | 940 | 12 | 3 | 1 |
| 332 | 9411335 | 223 | 1241 | 31 | 1 | 3 |
| 333 | 9411336 | 263 | 1063 | 27 | 6 | 2 |
| 334 | 9411337 | 334 | 1581 | 27 | 2 | 2 |
| 335 | 9411338 | 200 | 802 | 22 | 5 | 2 |
| 336 | 9411339 | 224 | 971 | 23 | 6 | 3 |
| 337 | 9411340 | 262 | 1125 | 38 | 1 | 2 |
| 338 | 9411341 | 186 | 670 | 10 | 1 | 2 |
| 339 | 9411342 | 432 | 2367 | 51 | 3 | 2 |
| 340 | 9411343 | 243 | 1047 | 23 | 3 | 3 |
| 341 | 9411344 | 231 | 950 | 32 | 5 | 2 |
| 342 | 9411345 | 245 | 1290 | 13 | 5 | 4 |
| 343 | 9411346 | 223 | 867 | 24 | 3 | 3 |
| 344 | 9411347 | 207 | 769 | 24 | 1 | 4 |
| 345 | 9411348 | 226 | 917 | 19 | 5 | 4 |
| 346 | 9411349 | 330 | 1317 | 25 | 4 | 5 |
| 347 | 9411350 | 225 | 813 | 18 | 2 | 1 |
| 348 | 9411351 | 225 | 1011 | 35 | 4 | 4 |
| 349 | 9411352 | 204 | 711 | 18 | 4 | 1 |
| 350 | 9411353 | 255 | 1053 | 28 | 3 | 4 |
| 351 | 9411354 | 167 | 673 | 17 | 4 | 4 |
| 352 | 9411355 | 321 | 1391 | 35 | 2 | 6 |
| 353 | 9411356 | 189 | 602 | 12 | 4 | 3 |
| 354 | 9411357 | 267 | 1069 | 18 | 3 | 3 |
| 355 | 9411358 | 377 | 1717 | 37 | 2 | 3 |
| 356 | 9411359 | 179 | 524 | 16 | 3 | 4 |
| 357 | 9411360 | 251 | 907 | 27 | 1 | 4 |
| 358 | 9411361 | 281 | 1250 | 37 | 6 | 4 |
| 359 | 9411362 | 261 | 1043 | 32 | 5 | 4 |
| 360 | 9411363 | 246 | 1253 | 23 | 3 | 3 |
| 361 | 9411364 | 252 | 1224 | 25 | 7 | 0 |
| 362 | 9411365 | 264 | 1114 | 15 | 1 | 3 |
| 363 | 9411366 | 170 | 503 | 11 | 3 | 2 |
| 364 | 9411367 | 195 | 703 | 16 | 2 | 2 |
| 365 | 9411368 | 357 | 1276 | 39 | 1 | 3 |
| 366 | 9411369 | 264 | 1385 | 27 | 4 | 4 |
| 367 | 9411370 | 201 | 843 | 12 | 6 | 2 |
| 368 | 9411371 | 256 | 1266 | 26 | 2 | 2 |
| 369 | 9411372 | 236 | 911 | 31 | 5 | 4 |
| 370 | 9411373 | 252 | 1391 | 27 | 1 | 4 |
| 371 | 9411374 | 207 | 963 | 24 | 2 | 1 |
| 372 | 9411375 | 437 | 2006 | 58 | 6 | 5 |
| 373 | 9411376 | 239 | 935 | 25 | 6 | 2 |
| 374 | 9411377 | 186 | 867 | 18 | 4 | 2 |
| 375 | 9411378 | 310 | 1071 | 33 | 4 | 5 |
| 376 | 9411379 | 248 | 1025 | 21 | 6 | 3 |
| 377 | 9411380 | 213 | 607 | 12 | 2 | 4 |
| 378 | 9411381 | 256 | 903 | 24 | 4 | 4 |
| 379 | 9411382 | 359 | 1641 | 47 | 9 | 5 |
| 380 | 9411383 | 250 | 1362 | 29 | 3 | 2 |
| 381 | 9411384 | 249 | 1176 | 26 | 1 | 3 |
| 382 | 9411385 | 232 | 736 | 18 | 1 | 3 |
| 383 | 9411386 | 270 | 1327 | 36 | 6 | 3 |
| 384 | 9411387 | 255 | 1007 | 28 | 3 | 3 |
| 385 | 9411388 | 244 | 842 | 15 | 3 | 4 |
| 386 | 9411389 | 207 | 805 | 22 | 12 | 3 |
| 387 | 9411390 | 297 | 1279 | 16 | 3 | 5 |
| 388 | 9411391 | 283 | 856 | 29 | 1 | 5 |
| 389 | 9411392 | 244 | 918 | 22 | 2 | 4 |
| 390 | 9411393 | 269 | 958 | 23 | 1 | 4 |
| 391 | 9411394 | 304 | 1105 | 33 | 11 | 2 |
| 392 | 9411395 | 254 | 941 | 23 | 3 | 5 |
| 393 | 9411396 | 245 | 885 | 29 | 0 | 5 |
| 394 | 9411397 | 242 | 1023 | 22 | 2 | 5 |
| 395 | 9411398 | 243 | 1067 | 32 | 5 | 5 |
| 396 | 9411399 | 268 | 1161 | 24 | 0 | 3 |
| 397 | 9411400 | 223 | 863 | 21 | 4 | 3 |
| 398 | 9411401 | 195 | 880 | 26 | 4 | 2 |
| 399 | 9411402 | 262 | 1089 | 32 | 3 | 4 |
| 400 | 9411403 | 284 | 1249 | 48 | 1 | 5 |
| 401 | 9411404 | 269 | 1021 | 32 | 0 | 5 |
| 402 | 9411405 | 253 | 1249 | 28 | 4 | 4 |
| 403 | 9411406 | 233 | 1000 | 40 | 2 | 4 |
| 404 | 9411407 | 169 | 710 | 16 | 2 | 3 |
| 405 | 9411408 | 178 | 796 | 18 | 4 | 3 |
| 406 | 9411409 | 199 | 869 | 16 | 7 | 2 |
| 407 | 9411410 | 186 | 792 | 18 | 2 | 3 |
| 408 | 9411411 | 281 | 1535 | 35 | 9 | 3 |
| 409 | 9411412 | 217 | 1027 | 37 | 2 | 5 |
| 410 | 9411413 | 266 | 1028 | 18 | 3 | 1 |
| 411 | 9411414 | 243 | 1010 | 24 | 2 | 3 |
| 412 | 9411415 | 500 | 2309 | 60 | 2 | 4 |
| 413 | 9411416 | 232 | 974 | 24 | 3 | 3 |
| 414 | 9411417 | 256 | 1005 | 25 | 4 | 3 |
| 415 | 9411418 | 273 | 1184 | 33 | 9 | 4 |
| 416 | 9411419 | 264 | 1235 | 31 | 3 | 4 |
| 417 | 9411420 | 241 | 1117 | 39 | 5 | 3 |
| 418 | 9411421 | 189 | 900 | 22 | 1 | 1 |
| 419 | 9411422 | 198 | 1034 | 13 | 2 | 1 |
| 420 | 9411423 | 236 | 1195 | 17 | 5 | 2 |
| 421 | 9411424 | 260 | 1316 | 29 | 0 | 4 |
| 422 | 9411425 | 272 | 1062 | 16 | 5 | 4 |
| 423 | 9411426 | 332 | 1920 | 24 | 2 | 2 |
| 424 | 9411427 | 218 | 861 | 20 | 4 | 2 |
| 425 | 9411428 | 295 | 1352 | 36 | 2 | 3 |
| 426 | 9411429 | 305 | 1191 | 17 | 5 | 3 |
| 427 | 9411430 | 217 | 703 | 22 | 1 | 4 |
| 428 | 9411431 | 187 | 689 | 18 | 0 | 3 |
| 429 | 9411432 | 213 | 899 | 19 | 4 | 1 |
| 430 | 9411433 | 245 | 1282 | 32 | 5 | 2 |
| 431 | 9411434 | 253 | 1187 | 29 | 2 | 3 |
| 432 | 9411435 | 343 | 1501 | 40 | 2 | 3 |
| 433 | 9411436 | 212 | 1021 | 21 | 1 | 4 |
| 434 | 9411437 | 191 | 703 | 7 | 4 | 2 |
| 435 | 9411438 | 339 | 1260 | 27 | 2 | 4 |
| 436 | 9411439 | 239 | 1025 | 17 | 3 | 2 |
| 437 | 9411440 | 321 | 1377 | 46 | 2 | 5 |
| 438 | 9411441 | 277 | 986 | 24 | 1 | 4 |
| 439 | 9411442 | 215 | 762 | 31 | 5 | 3 |
| 440 | 9411443 | 239 | 650 | 11 | 15 | 5 |
| 441 | 9411444 | 280 | 904 | 22 | 6 | 3 |
| 442 | 9411445 | 217 | 1043 | 22 | 7 | 3 |
| 443 | 9411446 | 221 | 1122 | 24 | 8 | 3 |
| 444 | 9411447 | 277 | 1224 | 22 | 2 | 2 |
| 445 | 9411448 | 203 | 1008 | 22 | 3 | 3 |
| 446 | 9411449 | 293 | 1054 | 29 | 7 | 4 |
| 447 | 9411450 | 240 | 1151 | 17 | 7 | 4 |
| 448 | 9411451 | 500 | 1941 | 65 | 4 | 4 |
| 449 | 9411452 | 200 | 711 | 16 | 7 | 3 |
| 450 | 9411453 | 260 | 905 | 26 | 2 | 4 |
| 451 | 9411454 | 217 | 750 | 15 | 7 | 0 |
| 452 | 9411455 | 157 | 575 | 12 | 1 | 2 |
| 453 | 9411456 | 300 | 1377 | 21 | 4 | 5 |
| 454 | 9411457 | 263 | 1371 | 22 | 5 | 2 |
| 455 | 9411458 | 261 | 787 | 23 | 4 | 5 |
| 456 | 9411459 | 268 | 1556 | 30 | 4 | 4 |
| 457 | 9411460 | 193 | 660 | 18 | 1 | 3 |
| 458 | 9411461 | 208 | 914 | 26 | 0 | 4 |
| 459 | 9411462 | 240 | 1230 | 19 | 0 | 3 |
| 460 | 9411463 | 224 | 813 | 20 | 8 | 2 |
| 461 | 9411464 | 204 | 787 | 10 | 5 | 4 |
| 462 | 9411465 | 234 | 1002 | 31 | 5 | 2 |
| 463 | 9411466 | 282 | 995 | 26 | 2 | 3 |
| 464 | 9411467 | 233 | 759 | 19 | 4 | 3 |
| 465 | 9411468 | 211 | 1076 | 25 | 0 | 3 |
| 466 | 9411469 | 219 | 711 | 17 | 3 | 3 |
| 467 | 9411470 | 247 | 1100 | 23 | 2 | 6 |
| 468 | 9411471 | 351 | 1552 | 21 | 1 | 3 |
| 469 | 9411472 | 295 | 1272 | 29 | 3 | 5 |
| 470 | 9411473 | 218 | 725 | 29 | 1 | 3 |
| 471 | 9411474 | 299 | 1436 | 30 | 4 | 3 |
| 472 | 9411475 | 237 | 1157 | 15 | 7 | 3 |
| 473 | 9411476 | 210 | 833 | 34 | 2 | 3 |
| 474 | 9411477 | 263 | 992 | 25 | 3 | 4 |
| 475 | 9411478 | 309 | 1140 | 43 | 4 | 3 |
| 476 | 9411479 | 253 | 1033 | 29 | 3 | 1 |
| 477 | 9411480 | 191 | 853 | 20 | 1 | 3 |
| 478 | 9411481 | 314 | 1235 | 32 | 1 | 2 |
| 479 | 9411482 | 277 | 1136 | 31 | 7 | 5 |
| 480 | 9411483 | 171 | 803 | 18 | 2 | 2 |
| 481 | 9411484 | 374 | 1559 | 25 | 1 | 1 |
| 482 | 9411485 | 173 | 730 | 16 | 2 | 3 |
| 483 | 9411486 | 207 | 726 | 17 | 4 | 5 |
| 484 | 9411487 | 301 | 1053 | 32 | 1 | 4 |
| 485 | 9411488 | 335 | 1347 | 35 | 5 | 4 |
| 486 | 9411489 | 247 | 1148 | 25 | 2 | 3 |
| 487 | 9411490 | 301 | 1165 | 34 | 2 | 4 |
| 488 | 9411491 | 188 | 862 | 20 | 3 | 2 |
| 489 | 9411492 | 248 | 975 | 26 | 6 | 1 |
| 490 | 9411493 | 254 | 1003 | 23 | 2 | 1 |
| 491 | 9411494 | 261 | 1318 | 43 | 2 | 3 |
| 492 | 9411495 | 224 | 969 | 22 | 1 | 4 |
| 493 | 9411496 | 203 | 781 | 22 | 1 | 4 |
| 494 | 9411497 | 203 | 944 | 18 | 2 | 2 |
| 495 | 9411498 | 271 | 1120 | 23 | 2 | 3 |
| 496 | 9411499 | 231 | 874 | 32 | 0 | 4 |
| 497 | 9411500 | 235 | 1148 | 22 | 4 | 3 |
| 498 | 9411501 | 258 | 1082 | 28 | 7 | 2 |
| 499 | 9411502 | 214 | 745 | 22 | 2 | 3 |
| 500 | 9411503 | 247 | 1285 | 35 | 4 | 1 |
| 501 | 9411504 | 174 | 804 | 15 | 3 | 2 |
| 502 | 9411505 | 195 | 941 | 17 | 7 | 1 |
| 503 | 9411506 | 299 | 1326 | 38 | 2 | 2 |
| 504 | 9411507 | 243 | 1201 | 28 | 1 | 5 |
| 505 | 9411508 | 224 | 752 | 23 | 1 | 2 |
| 506 | 9411509 | 240 | 1354 | 25 | 4 | 1 |
| 507 | 9411510 | 266 | 1167 | 33 | 2 | 3 |
| 508 | 9411511 | 255 | 1337 | 25 | 1 | 4 |
| 509 | 9411512 | 155 | 697 | 13 | 0 | 2 |
| 510 | 9411513 | 214 | 964 | 17 | 5 | 4 |
| 511 | 9411514 | 201 | 904 | 21 | 7 | 3 |
| 512 | 9411515 | 252 | 1276 | 18 | 9 | 3 |
| 513 | 9411516 | 221 | 750 | 23 | 5 | 1 |
| 514 | 9411517 | 322 | 1530 | 44 | 4 | 5 |
| 515 | 9411518 | 268 | 1331 | 30 | 6 | 2 |
| 516 | 9411519 | 261 | 1192 | 26 | 6 | 3 |
| 517 | 9411520 | 179 | 1014 | 28 | 1 | 1 |
| 518 | 9411521 | 217 | 838 | 24 | 5 | 3 |
| 519 | 9411522 | 221 | 1248 | 12 | 6 | 2 |
| 520 | 9411523 | 305 | 1062 | 27 | 2 | 5 |
| 521 | 9411524 | 238 | 959 | 21 | 0 | 2 |
| 522 | 9411525 | 182 | 705 | 15 | 3 | 1 |
| 523 | 9411526 | 323 | 1343 | 30 | 5 | 4 |
| 524 | 9411527 | 301 | 1050 | 26 | 2 | 5 |
| 525 | 9411528 | 314 | 1337 | 24 | 4 | 5 |
| 526 | 9411529 | 352 | 1509 | 48 | 4 | 5 |
| 527 | 9411530 | 339 | 1548 | 42 | 1 | 3 |
| 528 | 9411531 | 203 | 608 | 12 | 4 | 3 |
| 529 | 9411532 | 301 | 1314 | 33 | 3 | 4 |
| 530 | 9411533 | 269 | 885 | 30 | 6 | 3 |
| 531 | 9411534 | 257 | 1163 | 14 | 3 | 4 |
| 532 | 9411535 | 350 | 1664 | 37 | 2 | 2 |
| 533 | 9411536 | 288 | 1219 | 40 | 4 | 3 |
| 534 | 9411537 | 264 | 1154 | 30 | 3 | 4 |
| 535 | 9411538 | 242 | 1031 | 24 | 6 | 3 |
| 536 | 9411539 | 330 | 1380 | 28 | 5 | 5 |
| 537 | 9411540 | 311 | 1576 | 45 | 7 | 4 |
| 538 | 9411541 | 251 | 924 | 37 | 11 | 6 |
| 539 | 9411542 | 232 | 922 | 27 | 6 | 2 |
| 540 | 9411543 | 237 | 835 | 17 | 3 | 1 |
| 541 | 9411544 | 315 | 1306 | 28 | 5 | 5 |
| 542 | 9411545 | 309 | 1286 | 30 | 4 | 4 |
| 543 | 9411546 | 351 | 1668 | 42 | 8 | 5 |
| 544 | 9411547 | 338 | 1578 | 39 | 1 | 5 |
| 545 | 9411548 | 367 | 1556 | 42 | 5 | 4 |
| 546 | 9411549 | 225 | 1059 | 31 | 5 | 4 |
| 547 | 9411550 | 233 | 1107 | 25 | 7 | 3 |
| 548 | 9411551 | 271 | 1002 | 27 | 1 | 4 |
| 549 | 9411552 | 236 | 965 | 24 | 1 | 4 |
| 550 | 9411553 | 163 | 687 | 18 | 5 | 2 |
| 551 | 9411554 | 182 | 824 | 22 | 9 | 2 |
| 552 | 9411555 | 262 | 1082 | 29 | 1 | 6 |
| 553 | 9411556 | 223 | 773 | 22 | 1 | 4 |
| 554 | 9411557 | 208 | 974 | 21 | 3 | 4 |
| 555 | 9411558 | 272 | 1210 | 29 | 5 | 4 |
| 556 | 9411559 | 241 | 1029 | 27 | 4 | 4 |
| 557 | 9411560 | 189 | 814 | 21 | 3 | 4 |
| 558 | 9411561 | 218 | 921 | 13 | 6 | 2 |
| 559 | 9411562 | 247 | 969 | 25 | 6 | 4 |
| 560 | 9411563 | 273 | 1343 | 29 | 4 | 3 |
| 561 | 9411564 | 259 | 1124 | 29 | 5 | 3 |
| 562 | 9411565 | 192 | 732 | 13 | 2 | 2 |
| 563 | 9411566 | 265 | 1078 | 29 | 0 | 5 |
| 564 | 9411567 | 289 | 1371 | 22 | 2 | 3 |
| 565 | 9411568 | 402 | 1288 | 44 | 4 | 6 |
| 566 | 9411569 | 206 | 778 | 19 | 1 | 3 |
| 567 | 9411570 | 204 | 945 | 11 | 0 | 4 |
| 568 | 9411571 | 347 | 1485 | 37 | 2 | 4 |
| 569 | 9411572 | 271 | 983 | 28 | 0 | 3 |
| 570 | 9411573 | 340 | 1284 | 37 | 1 | 5 |
| 571 | 9411574 | 271 | 1197 | 25 | 2 | 5 |
| 572 | 9411575 | 206 | 737 | 16 | 2 | 4 |
| 573 | 9411576 | 296 | 1488 | 30 | 3 | 3 |
| 574 | 9411577 | 269 | 1114 | 32 | 0 | 4 |
| 575 | 9411578 | 271 | 1425 | 23 | 4 | 2 |
| 576 | 9411579 | 159 | 607 | 5 | 2 | 2 |
| 577 | 9411580 | 219 | 1135 | 24 | 1 | 3 |
| 578 | 9411581 | 227 | 854 | 23 | 0 | 5 |
| 579 | 9411582 | 268 | 946 | 20 | 2 | 5 |
| 580 | 9411583 | 229 | 853 | 23 | 1 | 3 |
| 581 | 9411584 | 292 | 1026 | 35 | 1 | 5 |
| 582 | 9411585 | 218 | 777 | 22 | 4 | 4 |
| 583 | 9411586 | 306 | 1263 | 35 | 0 | 4 |
| 584 | 9411587 | 191 | 610 | 19 | 1 | 2 |
| 585 | 9411588 | 247 | 1287 | 34 | 3 | 5 |
| 586 | 9411589 | 199 | 1052 | 18 | 2 | 2 |
| 587 | 9411590 | 283 | 1347 | 30 | 4 | 4 |
| 588 | 9411591 | 214 | 1003 | 24 | 5 | 2 |
| 589 | 9411592 | 267 | 1074 | 35 | 4 | 3 |
| 590 | 9411593 | 244 | 1343 | 46 | 3 | 3 |
| 591 | 9411594 | 224 | 971 | 32 | 5 | 3 |
| 592 | 9411595 | 211 | 945 | 16 | 5 | 3 |
| 593 | 9411596 | 229 | 1008 | 18 | 5 | 3 |
| 594 | 9411597 | 160 | 519 | 9 | 3 | 2 |
| 595 | 9411598 | 232 | 1090 | 29 | 3 | 4 |
| 596 | 9411599 | 257 | 1140 | 15 | 7 | 4 |
| 597 | 9411600 | 228 | 916 | 21 | 3 | 4 |
| 598 | 9411601 | 256 | 1036 | 27 | 4 | 4 |
| 599 | 9411602 | 293 | 1545 | 35 | 4 | 2 |
| 600 | 9411603 | 240 | 1152 | 25 | 3 | 4 |
| 601 | 9411604 | 261 | 1037 | 39 | 3 | 4 |
| 602 | 9411605 | 231 | 1397 | 15 | 4 | 3 |
| 603 | 9411606 | 242 | 1215 | 31 | 1 | 3 |
| 604 | 9411607 | 228 | 1099 | 28 | 7 | 1 |
| 605 | 9411608 | 264 | 1389 | 20 | 8 | 2 |
| 606 | 9411609 | 251 | 1246 | 22 | 4 | 4 |
| 607 | 9411610 | 184 | 571 | 14 | 6 | 4 |
| 608 | 9411611 | 238 | 1227 | 29 | 3 | 4 |
| 609 | 9411612 | 295 | 1208 | 29 | 4 | 4 |
| 610 | 9411613 | 210 | 965 | 16 | 3 | 2 |
| 611 | 9411614 | 200 | 829 | 21 | 3 | 2 |
| 612 | 9411615 | 330 | 1295 | 40 | 9 | 4 |
| 613 | 9411616 | 297 | 1200 | 27 | 1 | 4 |
| 614 | 9411617 | 321 | 1334 | 35 | 1 | 4 |
| 615 | 9411618 | 210 | 845 | 14 | 3 | 2 |
| 616 | 9411619 | 254 | 820 | 24 | 3 | 4 |
| 617 | 9411620 | 248 | 1305 | 24 | 5 | 4 |
| 618 | 9411621 | 260 | 1048 | 18 | 7 | 4 |
| 619 | 9411622 | 251 | 939 | 31 | 2 | 4 |
| 620 | 9411623 | 256 | 1056 | 28 | 0 | 3 |
| 621 | 9411624 | 325 | 1294 | 33 | 7 | 4 |
| 622 | 9411625 | 223 | 855 | 19 | 2 | 0 |
| 623 | 9411626 | 297 | 1129 | 31 | 0 | 3 |
| 624 | 9411627 | 231 | 956 | 24 | 1 | 3 |
| 625 | 9411628 | 247 | 1195 | 14 | 3 | 3 |
| 626 | 9411629 | 224 | 1113 | 20 | 5 | 0 |
| 627 | 9411630 | 217 | 978 | 15 | 4 | 3 |
| 628 | 9411631 | 189 | 920 | 22 | 1 | 3 |
| 629 | 9411632 | 266 | 865 | 28 | 1 | 3 |
| 630 | 9411633 | 251 | 904 | 27 | 5 | 4 |
| 631 | 9411634 | 213 | 884 | 27 | 1 | 2 |
| 632 | 9411635 | 194 | 938 | 23 | 0 | 3 |
| 633 | 9411636 | 232 | 973 | 26 | 1 | 3 |
| 634 | 9411637 | 199 | 750 | 8 | 5 | 4 |
| 635 | 9411638 | 201 | 960 | 21 | 2 | 1 |
| 636 | 9411639 | 210 | 817 | 11 | 9 | 4 |
| 637 | 9411640 | 208 | 919 | 18 | 7 | 2 |
| 638 | 9411641 | 278 | 1197 | 19 | 8 | 4 |
| 639 | 9411642 | 252 | 1091 | 28 | 3 | 3 |
| 640 | 9411643 | 235 | 843 | 16 | 1 | 3 |
| 641 | 9411644 | 272 | 1234 | 27 | 2 | 4 |
| 642 | 9411645 | 216 | 837 | 19 | 1 | 1 |
| 643 | 9411646 | 230 | 934 | 15 | 11 | 3 |
| 644 | 9411647 | 266 | 1101 | 27 | 1 | 4 |
| 645 | 9411648 | 236 | 1020 | 13 | 2 | 4 |
| 646 | 9411649 | 273 | 988 | 28 | 4 | 4 |
| 647 | 9411650 | 243 | 1131 | 22 | 2 | 2 |
| 648 | 9411651 | 314 | 1651 | 36 | 4 | 1 |
| 649 | 9411652 | 201 | 649 | 8 | 5 | 3 |
| 650 | 9411653 | 258 | 1085 | 20 | 7 | 2 |
| 651 | 9411654 | 227 | 779 | 20 | 4 | 1 |
| 652 | 9411655 | 205 | 990 | 21 | 1 | 4 |
| 653 | 9411656 | 179 | 865 | 21 | 1 | 4 |
| 654 | 9411657 | 341 | 1607 | 36 | 1 | 4 |
| 655 | 9411658 | 255 | 981 | 31 | 1 | 3 |
| 656 | 9411659 | 324 | 1331 | 40 | 5 | 4 |
| 657 | 9411660 | 277 | 1244 | 27 | 3 | 4 |
| 658 | 9411661 | 270 | 954 | 32 | 2 | 3 |
| 659 | 9411662 | 181 | 844 | 20 | 2 | 3 |
| 660 | 9411663 | 425 | 2198 | 41 | 4 | 5 |
| 661 | 9411664 | 313 | 1294 | 37 | 1 | 5 |
| 662 | 9411665 | 272 | 1097 | 29 | 2 | 5 |
| 663 | 9411666 | 373 | 1753 | 36 | 5 | 4 |
| 664 | 9411667 | 279 | 1145 | 46 | 4 | 6 |
| 665 | 9411668 | 265 | 1294 | 45 | 6 | 3 |
| 666 | 9411669 | 233 | 1049 | 25 | 4 | 2 |
| 667 | 9411670 | 269 | 1139 | 29 | 2 | 3 |
| 668 | 9411671 | 373 | 1497 | 33 | 3 | 5 |
| 669 | 9411672 | 241 | 993 | 26 | 3 | 4 |
| 670 | 9411673 | 307 | 1096 | 31 | 2 | 3 |
| 671 | 9411674 | 184 | 719 | 15 | 2 | 3 |
| 672 | 9411675 | 428 | 1854 | 59 | 5 | 5 |
| 673 | 9411676 | 272 | 1171 | 35 | 1 | 4 |
| 674 | 9411677 | 295 | 1259 | 23 | 1 | 4 |
| 675 | 9411678 | 185 | 999 | 14 | 1 | 1 |
| 676 | 9411679 | 500 | 2721 | 66 | 6 | 4 |
| 677 | 9411680 | 326 | 1492 | 35 | 2 | 2 |
| 678 | 9411681 | 215 | 1125 | 15 | 4 | 2 |
| 679 | 9411682 | 230 | 782 | 30 | 1 | 4 |
| 680 | 9411683 | 187 | 777 | 13 | 2 | 2 |
| 681 | 9411684 | 267 | 1211 | 17 | 4 | 6 |
| 682 | 9411685 | 252 | 1256 | 30 | 8 | 4 |
| 683 | 9411686 | 218 | 1124 | 26 | 4 | 3 |
| 684 | 9411687 | 178 | 949 | 21 | 3 | 3 |
| 685 | 9411688 | 210 | 980 | 28 | 2 | 4 |
| 686 | 9411689 | 260 | 1180 | 20 | 2 | 4 |
| 687 | 9411690 | 197 | 941 | 20 | 0 | 3 |
| 688 | 9411691 | 247 | 871 | 26 | 3 | 4 |
| 689 | 9411692 | 210 | 803 | 21 | 8 | 2 |
| 690 | 9411693 | 261 | 676 | 19 | 5 | 3 |
| 691 | 9411694 | 180 | 821 | 10 | 2 | 2 |
| 692 | 9411695 | 281 | 1275 | 38 | 4 | 4 |
| 693 | 9411696 | 296 | 1390 | 42 | 6 | 4 |
| 694 | 9411697 | 284 | 1378 | 42 | 4 | 6 |
| 695 | 9411698 | 267 | 1111 | 26 | 0 | 4 |
| 696 | 9411699 | 277 | 1125 | 34 | 2 | 5 |
| 697 | 9411700 | 194 | 464 | 10 | 4 | 3 |
| 698 | 9411701 | 228 | 976 | 25 | 2 | 3 |
| 699 | 9411702 | 250 | 1153 | 22 | 6 | 3 |
| 700 | 9411703 | 275 | 1075 | 40 | 2 | 5 |
| 701 | 9411704 | 224 | 737 | 16 | 1 | 4 |
| 702 | 9411705 | 242 | 919 | 18 | 6 | 3 |
| 703 | 9411706 | 341 | 1029 | 28 | 0 | 3 |
| 704 | 9411707 | 239 | 1032 | 23 | 4 | 3 |
| 705 | 9411708 | 218 | 1004 | 11 | 1 | 1 |
| 706 | 9411709 | 229 | 659 | 17 | 2 | 3 |
| 707 | 9411710 | 227 | 1010 | 23 | 5 | 1 |
| 708 | 9411711 | 193 | 795 | 9 | 0 | 2 |
| 709 | 9411712 | 223 | 894 | 17 | 3 | 1 |
| 710 | 9411713 | 227 | 1013 | 23 | 5 | 5 |
| 711 | 9411714 | 212 | 887 | 23 | 6 | 2 |
| 712 | 9411715 | 252 | 1120 | 31 | 2 | 1 |
| 713 | 9411716 | 186 | 638 | 17 | 2 | 1 |
| 714 | 9411717 | 210 | 665 | 6 | 0 | 5 |
| 715 | 9411718 | 183 | 724 | 17 | 3 | 3 |
| 716 | 9411719 | 232 | 884 | 18 | 2 | 4 |
| 717 | 9411720 | 135 | 317 | 8 | 1 | 1 |
| 718 | 9411721 | 231 | 1047 | 26 | 4 | 3 |
| 719 | 9411722 | 250 | 1034 | 24 | 4 | 3 |
| 720 | 9411723 | 275 | 1266 | 29 | 13 | 5 |
| 721 | 9411724 | 238 | 1043 | 27 | 1 | 4 |
| 722 | 9411725 | 255 | 1158 | 21 | 1 | 3 |
| 723 | 9411726 | 259 | 1321 | 22 | 5 | 5 |
| 724 | 9411727 | 298 | 1014 | 29 | 1 | 4 |
| 725 | 9411728 | 233 | 1142 | 28 | 7 | 2 |
| 726 | 9411729 | 265 | 1131 | 32 | 6 | 4 |
| 727 | 9411730 | 231 | 900 | 21 | 3 | 3 |
| 728 | 9411731 | 280 | 1108 | 24 | 2 | 4 |
| 729 | 9411732 | 226 | 738 | 25 | 3 | 3 |
| 730 | 9411733 | 219 | 777 | 20 | 2 | 3 |
| 731 | 9411734 | 377 | 1357 | 43 | 6 | 6 |
| 732 | 9411735 | 318 | 1331 | 24 | 5 | 3 |
| 733 | 9411736 | 235 | 1053 | 19 | 6 | 4 |
| 734 | 9411737 | 351 | 1928 | 24 | 2 | 3 |
| 735 | 9411738 | 249 | 1220 | 29 | 4 | 2 |
| 736 | 9411739 | 241 | 952 | 26 | 0 | 3 |
| 737 | 9411740 | 263 | 1178 | 22 | 3 | 3 |
| 738 | 9411741 | 398 | 1769 | 45 | 7 | 4 |
| 739 | 9411742 | 192 | 741 | 14 | 0 | 5 |
| 740 | 9411743 | 216 | 886 | 28 | 5 | 4 |
| 741 | 9411744 | 256 | 975 | 32 | 6 | 2 |
| 742 | 9411745 | 280 | 1281 | 30 | 1 | 2 |
| 743 | 9411746 | 247 | 840 | 23 | 3 | 2 |
| 744 | 9411747 | 242 | 1201 | 29 | 1 | 1 |
| 745 | 9411748 | 194 | 849 | 20 | 2 | 3 |
| 746 | 9411749 | 235 | 936 | 26 | 2 | 3 |
| 747 | 9411750 | 183 | 874 | 25 | 3 | 2 |
| 748 | 9411751 | 267 | 1181 | 32 | 1 | 2 |
| 749 | 9411752 | 339 | 1357 | 34 | 0 | 4 |
| 750 | 9411753 | 394 | 1634 | 44 | 2 | 5 |
| 751 | 9411754 | 244 | 836 | 22 | 2 | 5 |
| 752 | 9411755 | 225 | 783 | 23 | 0 | 3 |
| 753 | 9411756 | 346 | 1315 | 38 | 6 | 6 |
| 754 | 9411757 | 294 | 1389 | 43 | 5 | 4 |
| 755 | 9411758 | 208 | 1008 | 19 | 3 | 3 |
| 756 | 9411759 | 272 | 1112 | 30 | 4 | 2 |
| 757 | 9411760 | 264 | 1013 | 21 | 2 | 5 |
| 758 | 9411761 | 165 | 877 | 21 | 0 | 2 |
| 759 | 9411762 | 219 | 877 | 25 | 3 | 3 |
| 760 | 9411763 | 238 | 1234 | 21 | 2 | 2 |
| 761 | 9411764 | 188 | 653 | 18 | 0 | 1 |
| 762 | 9411765 | 216 | 1021 | 22 | 2 | 3 |
| 763 | 9411766 | 268 | 1120 | 28 | 7 | 1 |
| 764 | 9411767 | 234 | 982 | 29 | 1 | 2 |
| 765 | 9411768 | 243 | 1107 | 22 | 9 | 1 |
| 766 | 9411769 | 228 | 991 | 28 | 14 | 2 |
| 767 | 9411770 | 242 | 990 | 18 | 2 | 4 |
| 768 | 9411771 | 202 | 1047 | 13 | 4 | 3 |
| 769 | 9411772 | 167 | 715 | 11 | 0 | 1 |
| 770 | 9411773 | 230 | 767 | 32 | 4 | 1 |
| 771 | 9411774 | 234 | 1134 | 31 | 3 | 4 |
| 772 | 9411775 | 193 | 803 | 19 | 2 | 2 |
| 773 | 9411776 | 290 | 1346 | 25 | 3 | 4 |
| 774 | 9411777 | 189 | 706 | 13 | 1 | 0 |
| 775 | 9411778 | 212 | 1186 | 31 | 3 | 2 |
| 776 | 9411779 | 209 | 783 | 20 | 1 | 3 |
| 777 | 9411780 | 256 | 908 | 30 | 2 | 2 |
| 778 | 9411781 | 305 | 1421 | 31 | 8 | 3 |
| 779 | 9411782 | 170 | 801 | 13 | 4 | 3 |
| 780 | 9411783 | 226 | 1384 | 29 | 1 | 3 |
| 781 | 9411784 | 270 | 1170 | 31 | 2 | 3 |
| 782 | 9411785 | 239 | 1225 | 23 | 3 | 1 |
| 783 | 9411786 | 247 | 981 | 16 | 4 | 5 |
| 784 | 9411787 | 216 | 753 | 19 | 11 | 2 |
| 785 | 9411788 | 285 | 1380 | 28 | 3 | 5 |
| 786 | 9411789 | 228 | 828 | 22 | 1 | 3 |
| 787 | 9411790 | 237 | 990 | 24 | 1 | 4 |
| 788 | 9411791 | 227 | 1186 | 21 | 1 | 2 |
| 789 | 9411792 | 305 | 1159 | 12 | 2 | 4 |
| 790 | 9411793 | 223 | 886 | 10 | 1 | 4 |
| 791 | 9411794 | 217 | 639 | 24 | 3 | 2 |
| 792 | 9411795 | 246 | 869 | 11 | 7 | 2 |
| 793 | 9411796 | 240 | 1097 | 13 | 4 | 3 |
| 794 | 9411797 | 299 | 1347 | 26 | 9 | 4 |
| 795 | 9411798 | 241 | 1008 | 29 | 7 | 2 |
| 796 | 9411799 | 211 | 848 | 31 | 4 | 4 |
| 797 | 9411800 | 249 | 967 | 22 | 4 | 3 |
| 798 | 9411801 | 241 | 887 | 25 | 11 | 2 |
| 799 | 9411802 | 241 | 890 | 22 | 4 | 3 |
| 800 | 9411803 | 247 | 1126 | 23 | 0 | 3 |
| 801 | 9411804 | 161 | 814 | 17 | 2 | 1 |
| 802 | 9411805 | 346 | 1396 | 28 | 4 | 6 |
| 803 | 9411806 | 226 | 811 | 17 | 0 | 2 |
| 804 | 9411807 | 234 | 824 | 20 | 2 | 4 |
| 805 | 9411808 | 241 | 950 | 33 | 2 | 5 |
| 806 | 9411809 | 306 | 1014 | 22 | 5 | 5 |
| 807 | 9411810 | 250 | 1060 | 25 | 5 | 2 |
| 808 | 9411811 | 285 | 1209 | 36 | 7 | 5 |
| 809 | 9411812 | 204 | 1009 | 29 | 1 | 4 |
| 810 | 9411813 | 199 | 882 | 14 | 1 | 1 |
| 811 | 9411814 | 238 | 861 | 30 | 6 | 4 |
| 812 | 9411815 | 195 | 857 | 20 | 4 | 3 |
| 813 | 9411816 | 222 | 980 | 23 | 2 | 1 |
| 814 | 9411817 | 313 | 1566 | 39 | 12 | 2 |
| 815 | 9411818 | 249 | 1110 | 31 | 2 | 4 |
| 816 | 9411819 | 268 | 1187 | 27 | 3 | 4 |
| 817 | 9411820 | 284 | 1313 | 17 | 1 | 4 |
| 818 | 9411821 | 256 | 778 | 25 | 4 | 3 |
| 819 | 9411822 | 315 | 981 | 21 | 1 | 6 |
| 820 | 9411823 | 283 | 1364 | 36 | 0 | 3 |
| 821 | 9411824 | 274 | 1335 | 20 | 3 | 4 |
| 822 | 9411825 | 267 | 1116 | 28 | 4 | 3 |
| 823 | 9411826 | 237 | 1116 | 23 | 1 | 3 |
| 824 | 9411827 | 363 | 1565 | 34 | 3 | 4 |
| 825 | 9411828 | 196 | 828 | 14 | 1 | 2 |
| 826 | 9411829 | 271 | 1061 | 15 | 1 | 4 |
| 827 | 9411830 | 256 | 1125 | 23 | 1 | 2 |
| 828 | 9411831 | 268 | 1221 | 38 | 1 | 3 |
| 829 | 9411832 | 314 | 1472 | 41 | 3 | 4 |
| 830 | 9411833 | 265 | 1004 | 32 | 0 | 3 |
| 831 | 9411834 | 251 | 1202 | 25 | 3 | 5 |
| 832 | 9411835 | 264 | 1126 | 24 | 1 | 3 |
| 833 | 9411836 | 226 | 1092 | 38 | 1 | 3 |
| 834 | 9411837 | 148 | 674 | 9 | 3 | 3 |
| 835 | 9411838 | 298 | 1266 | 33 | 3 | 3 |
| 836 | 9411839 | 259 | 1252 | 33 | 1 | 3 |
| 837 | 9411840 | 211 | 842 | 18 | 1 | 3 |
| 838 | 9411841 | 287 | 1359 | 25 | 1 | 5 |
| 839 | 9411842 | 222 | 826 | 19 | 4 | 2 |
| 840 | 9411843 | 462 | 2139 | 59 | 0 | 5 |
| 841 | 9411844 | 239 | 995 | 29 | 2 | 4 |
| 842 | 9411845 | 306 | 994 | 29 | 1 | 6 |
| 843 | 9411846 | 241 | 1022 | 22 | 4 | 2 |
| 844 | 9411847 | 180 | 672 | 17 | 2 | 3 |
| 845 | 9411848 | 264 | 1166 | 29 | 2 | 2 |
| 846 | 9411849 | 223 | 870 | 25 | 2 | 3 |
| 847 | 9411850 | 183 | 633 | 20 | 1 | 4 |
| 848 | 9411851 | 309 | 1455 | 59 | 13 | 3 |
| 849 | 9411852 | 206 | 1096 | 24 | 4 | 2 |
| 850 | 9411853 | 274 | 1103 | 35 | 1 | 2 |
| 851 | 9411854 | 345 | 1626 | 44 | 2 | 4 |
| 852 | 9411855 | 221 | 928 | 30 | 6 | 5 |
| 853 | 9411856 | 342 | 1817 | 46 | 0 | 3 |
| 854 | 9411857 | 226 | 960 | 20 | 4 | 2 |
| 855 | 9411858 | 243 | 1273 | 30 | 4 | 5 |
| 856 | 9411859 | 327 | 1735 | 30 | 6 | 6 |
| 857 | 9411860 | 203 | 1085 | 18 | 4 | 1 |
| 858 | 9411861 | 228 | 985 | 35 | 0 | 2 |
| 859 | 9411862 | 235 | 820 | 28 | 1 | 2 |
| 860 | 9411863 | 234 | 1140 | 29 | 7 | 4 |
| 861 | 9411864 | 167 | 792 | 12 | 2 | 2 |
| 862 | 9411865 | 246 | 1009 | 27 | 3 | 3 |
| 863 | 9411866 | 206 | 1126 | 26 | 1 | 2 |
| 864 | 9411867 | 268 | 1140 | 31 | 3 | 3 |
| 865 | 9411868 | 296 | 1374 | 29 | 2 | 2 |
| 866 | 9411869 | 179 | 627 | 20 | 2 | 4 |
| 867 | 9411870 | 203 | 754 | 10 | 1 | 2 |
| 868 | 9411871 | 296 | 1415 | 42 | 3 | 4 |
| 869 | 9411872 | 239 | 1332 | 24 | 3 | 2 |
| 870 | 9411873 | 316 | 1225 | 38 | 5 | 4 |
| 871 | 9411874 | 257 | 1183 | 24 | 2 | 1 |
| 872 | 9411875 | 277 | 1135 | 27 | 1 | 5 |
| 873 | 9411876 | 211 | 770 | 20 | 4 | 4 |
| 874 | 9411877 | 296 | 1349 | 32 | 2 | 5 |
| 875 | 9411878 | 307 | 1193 | 25 | 1 | 5 |
| 876 | 9411879 | 194 | 485 | 19 | 2 | 4 |
| 877 | 9411880 | 227 | 931 | 21 | 0 | 3 |
| 878 | 9411881 | 324 | 1450 | 36 | 0 | 3 |
| 879 | 9411882 | 270 | 932 | 35 | 5 | 2 |
| 880 | 9411883 | 212 | 865 | 16 | 4 | 4 |
| 881 | 9411884 | 237 | 1020 | 16 | 1 | 5 |
| 882 | 9411885 | 229 | 874 | 30 | 6 | 3 |
| 883 | 9411886 | 243 | 756 | 26 | 0 | 5 |
| 884 | 9411887 | 294 | 997 | 14 | 6 | 3 |
| 885 | 9411888 | 264 | 1118 | 41 | 3 | 3 |
| 886 | 9411889 | 193 | 934 | 19 | 3 | 1 |
| 887 | 9411890 | 288 | 1146 | 37 | 8 | 2 |
| 888 | 9411891 | 197 | 634 | 23 | 2 | 3 |
| 889 | 9411892 | 246 | 982 | 17 | 3 | 2 |
| 890 | 9411893 | 352 | 1554 | 39 | 6 | 3 |
| 891 | 9411894 | 264 | 1024 | 26 | 2 | 5 |
| 892 | 9411895 | 242 | 901 | 13 | 6 | 3 |
| 893 | 9411896 | 208 | 875 | 20 | 5 | 4 |
| 894 | 9411897 | 246 | 906 | 22 | 4 | 3 |
| 895 | 9411898 | 296 | 826 | 28 | 1 | 6 |
| 896 | 9411899 | 264 | 1286 | 39 | 4 | 3 |
| 897 | 9411900 | 220 | 845 | 23 | 3 | 3 |
| 898 | 9411901 | 193 | 716 | 18 | 6 | 2 |
| 899 | 9411902 | 202 | 835 | 23 | 4 | 3 |
| 900 | 9411903 | 200 | 1013 | 25 | 5 | 2 |
| 901 | 9411904 | 222 | 800 | 25 | 4 | 3 |
| 902 | 9411905 | 213 | 839 | 19 | 2 | 4 |
| 903 | 9411906 | 214 | 903 | 26 | 2 | 4 |
| 904 | 9411907 | 290 | 949 | 29 | 4 | 4 |
| 905 | 9411908 | 300 | 1139 | 28 | 2 | 4 |
| 906 | 9411909 | 258 | 1059 | 31 | 1 | 3 |
| 907 | 9411910 | 290 | 1264 | 40 | 1 | 3 |
| 908 | 9411911 | 244 | 1197 | 20 | 2 | 3 |
| 909 | 9411912 | 268 | 1004 | 31 | 1 | 5 |
| 910 | 9411913 | 319 | 1533 | 23 | 2 | 4 |
| 911 | 9411914 | 300 | 1500 | 27 | 2 | 3 |
| 912 | 9411915 | 258 | 894 | 27 | 1 | 4 |
| 913 | 9411916 | 217 | 830 | 21 | 3 | 5 |
| 914 | 9411917 | 230 | 885 | 21 | 2 | 3 |
| 915 | 9411918 | 189 | 750 | 19 | 0 | 3 |
| 916 | 9411919 | 181 | 765 | 14 | 5 | 3 |
| 917 | 9411920 | 211 | 1000 | 17 | 2 | 4 |
| 918 | 9411921 | 329 | 1602 | 28 | 2 | 3 |
| 919 | 9411922 | 175 | 611 | 12 | 3 | 3 |
| 920 | 9411923 | 244 | 947 | 24 | 1 | 4 |
| 921 | 9411924 | 281 | 1032 | 26 | 2 | 3 |
| 922 | 9411925 | 242 | 888 | 35 | 6 | 4 |
| 923 | 9411926 | 296 | 1028 | 29 | 1 | 6 |
| 924 | 9411927 | 188 | 601 | 10 | 2 | 3 |
| 925 | 9411928 | 251 | 905 | 23 | 7 | 5 |
| 926 | 9411929 | 197 | 808 | 23 | 3 | 5 |
| 927 | 9411930 | 500 | 2121 | 48 | 1 | 4 |
| 928 | 9411931 | 255 | 1166 | 29 | 0 | 4 |
| 929 | 9411932 | 221 | 892 | 31 | 5 | 4 |
| 930 | 9411933 | 243 | 972 | 31 | 4 | 3 |
| 931 | 9411934 | 230 | 987 | 27 | 2 | 5 |
| 932 | 9411935 | 232 | 983 | 27 | 0 | 3 |
| 933 | 9411936 | 192 | 735 | 22 | 0 | 2 |
| 934 | 9411937 | 220 | 838 | 21 | 3 | 3 |
| 935 | 9411938 | 233 | 903 | 16 | 5 | 3 |
| 936 | 9411939 | 320 | 1667 | 27 | 1 | 2 |
| 937 | 9411940 | 245 | 1210 | 26 | 8 | 1 |
| 938 | 9411941 | 324 | 1379 | 44 | 0 | 3 |
| 939 | 9411942 | 282 | 1310 | 36 | 2 | 4 |
| 940 | 9411943 | 248 | 920 | 27 | 4 | 3 |
| 941 | 9411944 | 293 | 1284 | 48 | 4 | 6 |
| 942 | 9411945 | 235 | 1091 | 31 | 5 | 3 |
| 943 | 9411946 | 268 | 1159 | 33 | 18 | 4 |
| 944 | 9411947 | 241 | 1188 | 35 | 4 | 2 |
| 945 | 9411948 | 380 | 1739 | 40 | 7 | 5 |
| 946 | 9411949 | 196 | 837 | 22 | 2 | 2 |
| 947 | 9411950 | 220 | 1141 | 21 | 3 | 2 |
| 948 | 9411951 | 189 | 737 | 12 | 2 | 0 |
| 949 | 9411952 | 188 | 889 | 20 | 2 | 3 |
| 950 | 9411953 | 195 | 1022 | 16 | 1 | 1 |
| 951 | 9411954 | 184 | 880 | 17 | 2 | 1 |
| 952 | 9411955 | 262 | 1430 | 31 | 4 | 3 |
| 953 | 9411956 | 339 | 1415 | 36 | 3 | 3 |
| 954 | 9411957 | 185 | 794 | 16 | 2 | 1 |
| 955 | 9411958 | 255 | 1072 | 24 | 4 | 4 |
| 956 | 9411959 | 299 | 1482 | 31 | 6 | 3 |
| 957 | 9411960 | 290 | 1300 | 27 | 4 | 4 |
| 958 | 9411961 | 184 | 776 | 16 | 2 | 3 |
| 959 | 9411962 | 172 | 602 | 11 | 7 | 1 |
| 960 | 9411963 | 266 | 896 | 25 | 3 | 5 |
| 961 | 9411964 | 310 | 1261 | 30 | 7 | 4 |
| 962 | 9411965 | 500 | 2318 | 34 | 4 | 4 |
| 963 | 9411966 | 314 | 1182 | 50 | 2 | 5 |
| 964 | 9411967 | 254 | 904 | 28 | 1 | 5 |
| 965 | 9411968 | 224 | 936 | 32 | 0 | 4 |
| 966 | 9411969 | 249 | 934 | 22 | 3 | 3 |
| 967 | 9411970 | 229 | 956 | 20 | 1 | 6 |
| 968 | 9411971 | 180 | 723 | 12 | 6 | 0 |
| 969 | 9411972 | 283 | 1251 | 18 | 3 | 4 |
| 970 | 9411973 | 259 | 901 | 21 | 6 | 3 |
| 971 | 9411974 | 272 | 900 | 25 | 3 | 4 |
| 972 | 9411975 | 323 | 1240 | 43 | 1 | 6 |
| 973 | 9411976 | 316 | 1265 | 36 | 2 | 3 |
| 974 | 9411977 | 244 | 926 | 14 | 3 | 2 |
| 975 | 9411978 | 185 | 827 | 15 | 6 | 1 |
| 976 | 9411979 | 276 | 1157 | 25 | 6 | 3 |
| 977 | 9411980 | 196 | 780 | 21 | 3 | 2 |
| 978 | 9411981 | 265 | 1253 | 20 | 6 | 4 |
| 979 | 9411982 | 244 | 1080 | 14 | 2 | 4 |
| 980 | 9411983 | 230 | 1059 | 13 | 9 | 4 |
| 981 | 9411984 | 183 | 855 | 8 | 2 | 4 |
| 982 | 9411985 | 250 | 1114 | 29 | 1 | 3 |
| 983 | 9411986 | 277 | 1190 | 21 | 3 | 2 |
| 984 | 9411987 | 250 | 1008 | 21 | 6 | 4 |
| 985 | 9411988 | 256 | 1153 | 27 | 3 | 2 |
| 986 | 9411989 | 196 | 953 | 27 | 5 | 2 |
| 987 | 9411990 | 204 | 776 | 24 | 4 | 1 |
| 988 | 9411991 | 271 | 968 | 31 | 3 | 5 |
| 989 | 9411992 | 158 | 543 | 15 | 2 | 3 |
| 990 | 9411993 | 225 | 882 | 9 | 1 | 4 |
| 991 | 9411994 | 297 | 1272 | 27 | 2 | 5 |
| 992 | 9411995 | 287 | 1142 | 30 | 1 | 5 |
| 993 | 9411996 | 221 | 923 | 23 | 1 | 2 |
| 994 | 9411997 | 235 | 1229 | 27 | 5 | 3 |
| 995 | 9411998 | 200 | 969 | 17 | 0 | 3 |
| 996 | 9411999 | 184 | 855 | 17 | 4 | 2 |
| 997 | 9412000 | 239 | 864 | 21 | 2 | 4 |
| 998 | 9412001 | 245 | 1135 | 16 | 2 | 5 |
| 999 | 9412002 | 350 | 1481 | 36 | 6 | 4 |
| 1000 | 9412003 | 267 | 1181 | 30 | 4 | 5 |
| 1001 | 9412004 | 237 | 925 | 19 | 5 | 3 |
| 1002 | 9412005 | 317 | 1140 | 43 | 5 | 5 |
| 1003 | 9412006 | 269 | 1189 | 13 | 2 | 5 |
| 1004 | 9412007 | 264 | 970 | 27 | 2 | 5 |
| 1005 | 9412008 | 209 | 942 | 24 | 3 | 3 |
| 1006 | 9412009 | 235 | 1092 | 21 | 0 | 4 |
| 1007 | 9412010 | 300 | 904 | 24 | 5 | 5 |
| 1008 | 9412011 | 245 | 1150 | 24 | 3 | 2 |
| 1009 | 9412012 | 277 | 1100 | 28 | 2 | 5 |
| 1010 | 9412013 | 205 | 907 | 27 | 1 | 3 |
| 1011 | 9412014 | 198 | 697 | 19 | 2 | 4 |
| 1012 | 9412015 | 336 | 1456 | 37 | 2 | 3 |
| 1013 | 9412016 | 202 | 695 | 21 | 0 | 4 |
| 1014 | 9412017 | 222 | 986 | 24 | 0 | 4 |
| 1015 | 9412018 | 245 | 888 | 26 | 0 | 3 |
| 1016 | 9412019 | 183 | 875 | 18 | 3 | 2 |
| 1017 | 9412020 | 222 | 962 | 30 | 2 | 5 |
| 1018 | 9412021 | 269 | 903 | 38 | 7 | 3 |
| 1019 | 9412022 | 203 | 1093 | 24 | 3 | 2 |
| 1020 | 9412023 | 290 | 1552 | 37 | 0 | 3 |
| 1021 | 9412024 | 223 | 740 | 22 | 0 | 4 |
| 1022 | 9412025 | 343 | 1542 | 35 | 2 | 3 |
| 1023 | 9412026 | 258 | 1198 | 33 | 0 | 4 |
| 1024 | 9412027 | 179 | 601 | 13 | 2 | 2 |
| 1025 | 9412028 | 238 | 1048 | 23 | 5 | 2 |
| 1026 | 9412029 | 240 | 1088 | 29 | 5 | 5 |
| 1027 | 9412030 | 217 | 1042 | 20 | 4 | 1 |
| 1028 | 9412031 | 235 | 727 | 34 | 9 | 4 |
| 1029 | 9412032 | 234 | 796 | 29 | 2 | 3 |
| 1030 | 9412033 | 223 | 1048 | 32 | 3 | 1 |
| 1031 | 9412034 | 242 | 1099 | 25 | 3 | 3 |
| 1032 | 9412035 | 202 | 853 | 21 | 5 | 2 |
| 1033 | 9412036 | 223 | 925 | 19 | 6 | 3 |
| 1034 | 9412037 | 252 | 1114 | 24 | 2 | 3 |
| 1035 | 9412038 | 253 | 1481 | 21 | 13 | 2 |
| 1036 | 9412039 | 268 | 1555 | 24 | 6 | 2 |
| 1037 | 9412040 | 392 | 1631 | 56 | 5 | 6 |
| 1038 | 9412041 | 275 | 1602 | 31 | 1 | 3 |
| 1039 | 9412042 | 220 | 995 | 24 | 5 | 3 |
| 1040 | 9412043 | 283 | 1280 | 38 | 3 | 3 |
| 1041 | 9412044 | 247 | 1187 | 36 | 5 | 5 |
| 1042 | 9412045 | 161 | 677 | 8 | 4 | 2 |
| 1043 | 9412046 | 188 | 733 | 24 | 3 | 1 |
| 1044 | 9412047 | 288 | 1473 | 25 | 7 | 4 |
| 1045 | 9412048 | 203 | 884 | 24 | 2 | 3 |
| 1046 | 9412049 | 173 | 452 | 8 | 1 | 0 |
| 1047 | 9412050 | 266 | 868 | 15 | 4 | 2 |
| 1048 | 9412051 | 253 | 896 | 12 | 2 | 3 |
| 1049 | 9412052 | 265 | 995 | 23 | 6 | 3 |
| 1050 | 9412053 | 279 | 1077 | 32 | 4 | 3 |
| 1051 | 9412054 | 229 | 878 | 18 | 1 | 4 |
| 1052 | 9412055 | 336 | 1376 | 28 | 4 | 3 |
| 1053 | 9412056 | 232 | 930 | 29 | 1 | 2 |
| 1054 | 9412057 | 280 | 1260 | 19 | 4 | 2 |
| 1055 | 9412058 | 232 | 965 | 20 | 3 | 3 |
| 1056 | 9412059 | 257 | 1009 | 20 | 2 | 4 |
| 1057 | 9412060 | 217 | 621 | 22 | 8 | 4 |
| 1058 | 9412061 | 246 | 996 | 15 | 2 | 4 |
| 1059 | 9412062 | 233 | 918 | 17 | 4 | 3 |
| 1060 | 9412063 | 336 | 1712 | 26 | 7 | 4 |
| 1061 | 9412064 | 292 | 1020 | 24 | 6 | 2 |
| 1062 | 9412065 | 211 | 903 | 23 | 3 | 3 |
| 1063 | 9412066 | 271 | 1184 | 35 | 4 | 2 |
| 1064 | 9412067 | 248 | 1227 | 28 | 2 | 5 |
| 1065 | 9412068 | 341 | 1629 | 34 | 6 | 5 |
| 1066 | 9412069 | 255 | 1037 | 21 | 4 | 3 |
| 1067 | 9412070 | 230 | 1011 | 30 | 3 | 3 |
| 1068 | 9412071 | 244 | 1194 | 31 | 4 | 3 |
| 1069 | 9412072 | 279 | 1150 | 25 | 4 | 4 |
| 1070 | 9412073 | 223 | 990 | 26 | 1 | 2 |
| 1071 | 9412074 | 190 | 965 | 23 | 8 | 1 |
| 1072 | 9412075 | 280 | 1247 | 33 | 3 | 3 |
| 1073 | 9412076 | 189 | 720 | 24 | 2 | 4 |
| 1074 | 9412077 | 290 | 1378 | 23 | 9 | 3 |
| 1075 | 9412078 | 253 | 1108 | 34 | 1 | 3 |
| 1076 | 9412079 | 282 | 1190 | 32 | 7 | 4 |
| 1077 | 9412080 | 275 | 1060 | 32 | 4 | 6 |
| 1078 | 9412081 | 500 | 2428 | 51 | 2 | 3 |
| 1079 | 9412082 | 245 | 1245 | 32 | 6 | 3 |
| 1080 | 9412083 | 244 | 1095 | 26 | 2 | 3 |
| 1081 | 9412084 | 363 | 1664 | 51 | 1 | 4 |
| 1082 | 9412085 | 250 | 1050 | 26 | 1 | 2 |
| 1083 | 9412086 | 215 | 967 | 34 | 2 | 5 |
| 1084 | 9412087 | 229 | 884 | 21 | 1 | 3 |
| 1085 | 9412088 | 377 | 1375 | 27 | 2 | 5 |
| 1086 | 9412089 | 230 | 886 | 27 | 5 | 3 |
| 1087 | 9412090 | 189 | 835 | 25 | 6 | 2 |
| 1088 | 9412091 | 238 | 1060 | 19 | 2 | 3 |
| 1089 | 9412092 | 209 | 1042 | 25 | 3 | 5 |
| 1090 | 9412093 | 202 | 1111 | 22 | 2 | 4 |
| 1091 | 9412094 | 361 | 1147 | 32 | 3 | 5 |
| 1092 | 9412095 | 327 | 1458 | 29 | 2 | 4 |
| 1093 | 9412096 | 280 | 1512 | 34 | 2 | 4 |
| 1094 | 9412097 | 266 | 868 | 28 | 2 | 5 |
| 1095 | 9412098 | 256 | 1042 | 23 | 0 | 3 |
| 1096 | 9412099 | 236 | 949 | 28 | 1 | 4 |
| 1097 | 9412100 | 242 | 1076 | 33 | 3 | 3 |
| 1098 | 9412101 | 235 | 780 | 25 | 3 | 5 |
| 1099 | 9412102 | 226 | 1001 | 23 | 2 | 5 |
| 1100 | 9412103 | 199 | 907 | 22 | 4 | 4 |
| 1101 | 9412104 | 197 | 940 | 23 | 1 | 2 |
| 1102 | 9412105 | 243 | 953 | 18 | 2 | 5 |
| 1103 | 9412106 | 236 | 1291 | 29 | 0 | 2 |
| 1104 | 9412107 | 217 | 746 | 19 | 2 | 3 |
| 1105 | 9412108 | 191 | 875 | 18 | 1 | 2 |
| 1106 | 9412109 | 237 | 924 | 20 | 2 | 4 |
| 1107 | 9412110 | 271 | 1216 | 28 | 1 | 3 |
| 1108 | 9412111 | 285 | 1105 | 28 | 7 | 4 |
| 1109 | 9412112 | 262 | 866 | 23 | 0 | 4 |
| 1110 | 9412113 | 245 | 1072 | 27 | 4 | 5 |
| 1111 | 9412114 | 205 | 915 | 20 | 2 | 4 |
| 1112 | 9412115 | 306 | 1503 | 51 | 4 | 3 |
| 1113 | 9412116 | 171 | 700 | 13 | 2 | 1 |
| 1114 | 9412117 | 264 | 1392 | 28 | 3 | 3 |
| 1115 | 9412118 | 195 | 932 | 28 | 4 | 3 |
| 1116 | 9412119 | 248 | 973 | 20 | 3 | 2 |
| 1117 | 9412120 | 213 | 1019 | 13 | 5 | 1 |
| 1118 | 9412121 | 254 | 1197 | 33 | 8 | 4 |
| 1119 | 9412122 | 201 | 825 | 19 | 1 | 2 |
| 1120 | 9412123 | 262 | 1243 | 24 | 2 | 4 |
| 1121 | 9412124 | 291 | 1099 | 27 | 9 | 1 |
| 1122 | 9412125 | 180 | 933 | 16 | 7 | 4 |
| 1123 | 9412126 | 284 | 1446 | 38 | 4 | 6 |
| 1124 | 9412127 | 236 | 1262 | 22 | 5 | 3 |
| 1125 | 9412128 | 246 | 1211 | 23 | 1 | 2 |
| 1126 | 9412129 | 263 | 1512 | 34 | 4 | 4 |
| 1127 | 9412130 | 456 | 2004 | 58 | 7 | 5 |
| 1128 | 9412131 | 307 | 1527 | 43 | 4 | 5 |
| 1129 | 9412132 | 251 | 1230 | 25 | 9 | 4 |
| 1130 | 9412133 | 161 | 807 | 17 | 4 | 2 |
| 1131 | 9412134 | 182 | 1031 | 19 | 2 | 2 |
| 1132 | 9412135 | 271 | 1198 | 28 | 6 | 5 |
| 1133 | 9412136 | 277 | 1335 | 30 | 4 | 4 |
| 1134 | 9412137 | 276 | 1147 | 25 | 1 | 4 |
| 1135 | 9412138 | 271 | 1213 | 31 | 4 | 6 |
| 1136 | 9412139 | 235 | 1158 | 20 | 3 | 3 |
| 1137 | 9412140 | 256 | 1331 | 33 | 2 | 2 |
| 1138 | 9412141 | 252 | 972 | 22 | 1 | 1 |
| 1139 | 9412142 | 347 | 1551 | 31 | 4 | 3 |
| 1140 | 9412143 | 241 | 736 | 18 | 0 | 5 |
| 1141 | 9412144 | 234 | 890 | 29 | 1 | 2 |
| 1142 | 9412145 | 224 | 688 | 28 | 1 | 3 |
| 1143 | 9412146 | 246 | 990 | 24 | 1 | 3 |
| 1144 | 9412147 | 279 | 1016 | 32 | 3 | 4 |
| 1145 | 9412148 | 235 | 1079 | 28 | 3 | 2 |
| 1146 | 9412149 | 224 | 843 | 21 | 1 | 3 |
| 1147 | 9412150 | 244 | 1015 | 16 | 5 | 5 |
| 1148 | 9412151 | 251 | 1189 | 25 | 2 | 2 |
| 1149 | 9412152 | 230 | 903 | 24 | 3 | 3 |
| 1150 | 9412153 | 214 | 684 | 20 | 6 | 1 |
| 1151 | 9412154 | 270 | 1048 | 24 | 5 | 2 |
| 1152 | 9412155 | 237 | 781 | 24 | 1 | 5 |
| 1153 | 9412156 | 213 | 786 | 22 | 4 | 4 |
| 1154 | 9412157 | 175 | 491 | 11 | 4 | 2 |
| 1155 | 9412158 | 310 | 1298 | 32 | 7 | 3 |
| 1156 | 9412159 | 200 | 769 | 24 | 5 | 3 |
| 1157 | 9412160 | 294 | 1245 | 23 | 7 | 3 |
| 1158 | 9412161 | 214 | 742 | 27 | 0 | 3 |
| 1159 | 9412162 | 192 | 778 | 18 | 5 | 0 |
| 1160 | 9412163 | 211 | 784 | 24 | 1 | 4 |
| 1161 | 9412164 | 324 | 1277 | 50 | 5 | 6 |
| 1162 | 9412165 | 217 | 1061 | 19 | 4 | 2 |
| 1163 | 9412166 | 202 | 955 | 12 | 4 | 3 |
| 1164 | 9412167 | 153 | 435 | 11 | 3 | 2 |
| 1165 | 9412168 | 253 | 1154 | 29 | 9 | 2 |
| 1166 | 9412169 | 268 | 1285 | 21 | 3 | 4 |
| 1167 | 9412170 | 269 | 1007 | 30 | 1 | 4 |
| 1168 | 9412171 | 166 | 612 | 13 | 2 | 4 |
| 1169 | 9412172 | 264 | 778 | 24 | 1 | 5 |
| 1170 | 9412173 | 224 | 988 | 23 | 6 | 4 |
| 1171 | 9412174 | 290 | 1237 | 36 | 5 | 5 |
| 1172 | 9412175 | 189 | 668 | 14 | 2 | 0 |
| 1173 | 9412176 | 255 | 965 | 21 | 11 | 3 |
| 1174 | 9412177 | 217 | 938 | 18 | 2 | 2 |
| 1175 | 9412178 | 204 | 713 | 17 | 1 | 2 |
| 1176 | 9412179 | 268 | 1254 | 21 | 1 | 1 |
| 1177 | 9412180 | 282 | 1066 | 13 | 0 | 3 |
| 1178 | 9412181 | 203 | 715 | 19 | 2 | 3 |
| 1179 | 9412182 | 236 | 996 | 17 | 4 | 3 |
| 1180 | 9412183 | 295 | 1073 | 16 | 5 | 5 |
| 1181 | 9412184 | 213 | 985 | 23 | 6 | 2 |
| 1182 | 9412185 | 232 | 939 | 15 | 4 | 3 |
| 1183 | 9412186 | 247 | 1052 | 21 | 2 | 3 |
| 1184 | 9412187 | 239 | 1185 | 28 | 2 | 1 |
| 1185 | 9412188 | 205 | 992 | 17 | 3 | 4 |
| 1186 | 9412189 | 188 | 824 | 22 | 1 | 2 |
| 1187 | 9412190 | 201 | 876 | 37 | 1 | 4 |
| 1188 | 9412191 | 286 | 968 | 26 | 0 | 5 |
| 1189 | 9412192 | 351 | 1294 | 33 | 2 | 5 |
| 1190 | 9412193 | 249 | 863 | 20 | 5 | 3 |
| 1191 | 9412194 | 224 | 936 | 21 | 1 | 2 |
| 1192 | 9412195 | 320 | 1598 | 42 | 4 | 4 |
| 1193 | 9412196 | 347 | 1447 | 54 | 2 | 5 |
| 1194 | 9412197 | 184 | 677 | 16 | 1 | 4 |
| 1195 | 9412198 | 278 | 1356 | 24 | 4 | 2 |
| 1196 | 9412199 | 241 | 668 | 19 | 4 | 5 |
| 1197 | 9412200 | 232 | 985 | 26 | 0 | 4 |
| 1198 | 9412201 | 265 | 1234 | 30 | 5 | 3 |
| 1199 | 9412202 | 313 | 1622 | 37 | 6 | 4 |
| 1200 | 9412203 | 405 | 1732 | 45 | 2 | 4 |
| 1201 | 9412204 | 421 | 1448 | 35 | 7 | 6 |
| 1202 | 9412205 | 224 | 1180 | 28 | 3 | 2 |
| 1203 | 9412206 | 151 | 500 | 13 | 3 | 2 |
| 1204 | 9412207 | 272 | 1011 | 30 | 4 | 4 |
| 1205 | 9412208 | 250 | 1181 | 33 | 7 | 4 |
| 1206 | 9412209 | 230 | 1234 | 29 | 4 | 4 |
| 1207 | 9412210 | 238 | 1219 | 30 | 6 | 3 |
| 1208 | 9412211 | 289 | 1555 | 38 | 9 | 2 |
| 1209 | 9412212 | 221 | 917 | 16 | 9 | 5 |
| 1210 | 9412213 | 315 | 1274 | 36 | 3 | 4 |
| 1211 | 9412214 | 178 | 733 | 19 | 3 | 2 |
| 1212 | 9412215 | 201 | 932 | 23 | 1 | 3 |
| 1213 | 9412216 | 308 | 1472 | 23 | 2 | 4 |
| 1214 | 9412217 | 244 | 996 | 22 | 2 | 2 |
| 1215 | 9412218 | 233 | 1363 | 19 | 1 | 3 |
| 1216 | 9412219 | 204 | 897 | 30 | 2 | 4 |
| 1217 | 9412220 | 301 | 1233 | 41 | 3 | 6 |
| 1218 | 9412221 | 165 | 642 | 12 | 1 | 3 |
| 1219 | 9412222 | 246 | 1263 | 16 | 2 | 3 |
| 1220 | 9412223 | 234 | 1147 | 24 | 5 | 2 |
| 1221 | 9412224 | 227 | 890 | 20 | 4 | 4 |
| 1222 | 9412225 | 178 | 792 | 16 | 4 | 2 |
| 1223 | 9412226 | 334 | 1425 | 33 | 2 | 3 |
| 1224 | 9412227 | 243 | 788 | 19 | 3 | 4 |
| 1225 | 9412228 | 280 | 1204 | 31 | 1 | 3 |
| 1226 | 9412229 | 311 | 1581 | 30 | 5 | 3 |
| 1227 | 9412230 | 269 | 1227 | 23 | 1 | 5 |
| 1228 | 9412231 | 229 | 901 | 15 | 0 | 4 |
| 1229 | 9412232 | 225 | 725 | 24 | 0 | 3 |
| 1230 | 9412233 | 237 | 1027 | 14 | 5 | 2 |
| 1231 | 9412234 | 296 | 1123 | 23 | 2 | 5 |
| 1232 | 9412235 | 220 | 1053 | 12 | 4 | 4 |
| 1233 | 9412236 | 261 | 1036 | 21 | 3 | 3 |
| 1234 | 9412237 | 227 | 1279 | 30 | 4 | 3 |
| 1235 | 9412238 | 274 | 930 | 29 | 5 | 4 |
| 1236 | 9412239 | 227 | 880 | 14 | 3 | 4 |
| 1237 | 9412240 | 292 | 1207 | 21 | 4 | 3 |
| 1238 | 9412241 | 298 | 1041 | 22 | 1 | 3 |
| 1239 | 9412242 | 205 | 751 | 20 | 6 | 2 |
| 1240 | 9412243 | 191 | 909 | 11 | 3 | 4 |
| 1241 | 9412244 | 260 | 1055 | 20 | 8 | 4 |
| 1242 | 9412245 | 291 | 1212 | 42 | 6 | 4 |
| 1243 | 9412246 | 290 | 819 | 15 | 5 | 4 |
| 1244 | 9412247 | 309 | 1477 | 26 | 7 | 3 |
| 1245 | 9412248 | 197 | 829 | 22 | 3 | 3 |
| 1246 | 9412249 | 309 | 1305 | 32 | 9 | 3 |
| 1247 | 9412250 | 209 | 882 | 13 | 3 | 3 |
| 1248 | 9412251 | 195 | 705 | 19 | 4 | 2 |
| 1249 | 9412252 | 232 | 960 | 17 | 5 | 2 |
| 1250 | 9412253 | 259 | 1055 | 30 | 4 | 4 |
| 1251 | 9412254 | 327 | 1313 | 46 | 3 | 2 |
| 1252 | 9412255 | 201 | 701 | 15 | 0 | 3 |
| 1253 | 9412256 | 234 | 931 | 22 | 3 | 3 |
| 1254 | 9412257 | 223 | 992 | 31 | 3 | 2 |
| 1255 | 9412258 | 215 | 1073 | 25 | 2 | 2 |
| 1256 | 9412259 | 303 | 1195 | 40 | 4 | 4 |
| 1257 | 9412260 | 229 | 1090 | 16 | 3 | 4 |
| 1258 | 9412261 | 242 | 677 | 14 | 3 | 3 |
| 1259 | 9412262 | 215 | 766 | 20 | 4 | 5 |
| 1260 | 9412263 | 256 | 1096 | 39 | 2 | 4 |
| 1261 | 9412264 | 300 | 1414 | 17 | 2 | 5 |
| 1262 | 9412265 | 301 | 1262 | 32 | 2 | 5 |
| 1263 | 9412266 | 280 | 988 | 31 | 0 | 4 |
| 1264 | 9412267 | 229 | 1008 | 24 | 1 | 2 |
| 1265 | 9412268 | 268 | 1229 | 33 | 3 | 5 |
| 1266 | 9412269 | 357 | 1433 | 30 | 4 | 5 |
| 1267 | 9412270 | 303 | 1312 | 43 | 2 | 5 |
| 1268 | 9412271 | 230 | 792 | 32 | 3 | 4 |
| 1269 | 9412272 | 226 | 1100 | 24 | 5 | 4 |
| 1270 | 9412273 | 253 | 1043 | 27 | 5 | 2 |
| 1271 | 9412274 | 223 | 769 | 18 | 5 | 5 |
| 1272 | 9412275 | 265 | 1378 | 29 | 1 | 3 |
| 1273 | 9412276 | 216 | 959 | 20 | 0 | 4 |
| 1274 | 9412277 | 380 | 2262 | 60 | 1 | 4 |
| 1275 | 9412278 | 263 | 1018 | 33 | 3 | 4 |
| 1276 | 9412279 | 310 | 1454 | 44 | 3 | 5 |
| 1277 | 9412280 | 179 | 789 | 18 | 3 | 2 |
| 1278 | 9412281 | 311 | 1282 | 38 | 1 | 4 |
| 1279 | 9412282 | 423 | 1466 | 43 | 4 | 6 |
| 1280 | 9412283 | 259 | 1170 | 31 | 2 | 1 |
| 1281 | 9412284 | 288 | 1366 | 44 | 3 | 2 |
| 1282 | 9412285 | 227 | 802 | 21 | 1 | 4 |
| 1283 | 9412286 | 258 | 1396 | 35 | 3 | 3 |
| 1284 | 9412287 | 384 | 1264 | 31 | 4 | 5 |
| 1285 | 9412288 | 192 | 728 | 25 | 1 | 4 |
| 1286 | 9412289 | 176 | 823 | 10 | 1 | 2 |
| 1287 | 9412290 | 244 | 909 | 17 | 3 | 2 |
| 1288 | 9412291 | 259 | 1215 | 33 | 2 | 5 |
| 1289 | 9412292 | 328 | 1528 | 64 | 1 | 3 |
| 1290 | 9412293 | 263 | 1386 | 35 | 2 | 4 |
| 1291 | 9412294 | 275 | 1187 | 35 | 2 | 1 |
| 1292 | 9412295 | 187 | 732 | 22 | 4 | 2 |
| 1293 | 9412296 | 161 | 729 | 19 | 0 | 3 |
| 1294 | 9412297 | 174 | 706 | 16 | 5 | 2 |
| 1295 | 9412298 | 225 | 852 | 25 | 2 | 2 |
| 1296 | 9412299 | 278 | 1228 | 25 | 1 | 2 |
| 1297 | 9412300 | 176 | 843 | 15 | 5 | 1 |
| 1298 | 9412301 | 261 | 1204 | 22 | 4 | 4 |
| 1299 | 9412302 | 194 | 1001 | 16 | 4 | 2 |
| 1300 | 9412303 | 357 | 1378 | 33 | 6 | 2 |
| 1301 | 9412304 | 308 | 1522 | 25 | 2 | 3 |
| 1302 | 9412305 | 208 | 803 | 22 | 6 | 3 |
| 1303 | 9412306 | 204 | 863 | 17 | 1 | 3 |
| 1304 | 9412307 | 207 | 977 | 21 | 6 | 4 |
| 1305 | 9412308 | 309 | 1528 | 38 | 6 | 3 |
| 1306 | 9412309 | 378 | 1902 | 49 | 5 | 5 |
| 1307 | 9412310 | 356 | 1326 | 36 | 4 | 5 |
| 1308 | 9412311 | 241 | 1056 | 27 | 4 | 4 |
| 1309 | 9412312 | 258 | 1139 | 26 | 9 | 3 |
| 1310 | 9412313 | 255 | 875 | 21 | 2 | 3 |
| 1311 | 9412314 | 263 | 1034 | 23 | 3 | 3 |
| 1312 | 9412315 | 344 | 1336 | 33 | 4 | 5 |
| 1313 | 9412316 | 214 | 739 | 19 | 5 | 2 |
| 1314 | 9412317 | 251 | 1021 | 16 | 1 | 5 |
| 1315 | 9412318 | 268 | 1143 | 30 | 2 | 4 |
| 1316 | 9412319 | 170 | 649 | 11 | 3 | 2 |
| 1317 | 9412320 | 258 | 781 | 17 | 6 | 3 |
| 1318 | 9412321 | 183 | 828 | 15 | 2 | 2 |
| 1319 | 9412322 | 221 | 749 | 25 | 2 | 5 |
| 1320 | 9412323 | 288 | 1113 | 31 | 3 | 3 |
| 1321 | 9412324 | 238 | 1283 | 26 | 3 | 3 |
| 1322 | 9412325 | 264 | 1072 | 30 | 8 | 3 |
| 1323 | 9412326 | 235 | 993 | 24 | 2 | 5 |
| 1324 | 9412327 | 253 | 1050 | 31 | 3 | 3 |
| 1325 | 9412328 | 334 | 1554 | 50 | 9 | 5 |
| 1326 | 9412329 | 239 | 1095 | 17 | 1 | 4 |
| 1327 | 9412330 | 246 | 1043 | 31 | 4 | 1 |
| 1328 | 9412331 | 231 | 963 | 19 | 0 | 2 |
| 1329 | 9412332 | 189 | 629 | 12 | 7 | 3 |
| 1330 | 9412333 | 228 | 1033 | 24 | 3 | 2 |
| 1331 | 9412334 | 179 | 706 | 14 | 4 | 3 |
| 1332 | 9412335 | 267 | 1213 | 29 | 10 | 2 |
| 1333 | 9412336 | 173 | 600 | 12 | 2 | 0 |
| 1334 | 9412337 | 226 | 821 | 14 | 3 | 2 |
| 1335 | 9412338 | 208 | 1085 | 27 | 2 | 4 |
| 1336 | 9412339 | 197 | 767 | 20 | 5 | 3 |
| 1337 | 9412340 | 196 | 816 | 18 | 1 | 1 |
| 1338 | 9412341 | 233 | 1261 | 14 | 6 | 3 |
| 1339 | 9412342 | 237 | 936 | 31 | 5 | 5 |
| 1340 | 9412343 | 170 | 773 | 21 | 4 | 1 |
| 1341 | 9412344 | 248 | 1448 | 26 | 5 | 5 |
| 1342 | 9412345 | 222 | 986 | 32 | 3 | 2 |
| 1343 | 9412346 | 206 | 917 | 23 | 2 | 3 |
| 1344 | 9412347 | 260 | 897 | 22 | 1 | 4 |
| 1345 | 9412348 | 271 | 1180 | 45 | 1 | 4 |
| 1346 | 9412349 | 189 | 717 | 13 | 0 | 2 |
| 1347 | 9412350 | 236 | 1252 | 38 | 3 | 3 |
| 1348 | 9412351 | 242 | 908 | 21 | 4 | 4 |
| 1349 | 9412352 | 229 | 650 | 16 | 5 | 5 |
| 1350 | 9412353 | 207 | 932 | 23 | 2 | 4 |
| 1351 | 9412354 | 192 | 687 | 15 | 3 | 2 |
| 1352 | 9412355 | 277 | 1483 | 39 | 1 | 2 |
| 1353 | 9412356 | 211 | 748 | 17 | 5 | 4 |
| 1354 | 9412357 | 257 | 998 | 21 | 3 | 4 |
| 1355 | 9412358 | 252 | 1080 | 31 | 3 | 2 |
| 1356 | 9412359 | 263 | 1361 | 34 | 1 | 3 |
| 1357 | 9412360 | 233 | 871 | 25 | 1 | 4 |
| 1358 | 9412361 | 224 | 1062 | 24 | 5 | 4 |
| 1359 | 9412362 | 257 | 921 | 21 | 3 | 3 |
| 1360 | 9412363 | 232 | 1112 | 28 | 2 | 3 |
| 1361 | 9412364 | 177 | 426 | 15 | 1 | 4 |
| 1362 | 9412365 | 224 | 1148 | 19 | 8 | 2 |
| 1363 | 9412366 | 279 | 1269 | 27 | 2 | 3 |
| 1364 | 9412367 | 246 | 1086 | 20 | 4 | 4 |
| 1365 | 9412368 | 229 | 987 | 31 | 5 | 6 |
| 1366 | 9412369 | 166 | 641 | 10 | 3 | 1 |
| 1367 | 9412370 | 151 | 495 | 10 | 1 | 4 |
| 1368 | 9412371 | 186 | 763 | 15 | 3 | 2 |
| 1369 | 9412372 | 214 | 856 | 19 | 0 | 2 |
| 1370 | 9412373 | 240 | 1245 | 21 | 5 | 3 |
| 1371 | 9412374 | 272 | 987 | 28 | 4 | 5 |
| 1372 | 9412375 | 190 | 745 | 21 | 4 | 4 |
| 1373 | 9412376 | 219 | 1099 | 28 | 2 | 3 |
| 1374 | 9412377 | 224 | 1095 | 25 | 4 | 3 |
| 1375 | 9412378 | 260 | 1411 | 32 | 2 | 2 |
| 1376 | 9412379 | 209 | 864 | 18 | 5 | 4 |
| 1377 | 9412380 | 233 | 1302 | 31 | 2 | 2 |
| 1378 | 9412381 | 310 | 1298 | 42 | 1 | 5 |
| 1379 | 9412382 | 321 | 1207 | 27 | 1 | 3 |
| 1380 | 9412383 | 213 | 936 | 22 | 5 | 3 |
| 1381 | 9412384 | 299 | 1270 | 45 | 2 | 3 |
| 1382 | 9412385 | 155 | 703 | 16 | 3 | 2 |
| 1383 | 9412386 | 196 | 903 | 14 | 1 | 2 |
| 1384 | 9412387 | 214 | 1142 | 26 | 1 | 2 |
| 1385 | 9412388 | 198 | 1036 | 11 | 2 | 3 |
| 1386 | 9412389 | 197 | 1011 | 22 | 3 | 1 |
| 1387 | 9412390 | 160 | 771 | 19 | 4 | 1 |
| 1388 | 9412391 | 302 | 1451 | 29 | 2 | 4 |
| 1389 | 9412392 | 249 | 1245 | 26 | 6 | 4 |
| 1390 | 9412393 | 272 | 1209 | 30 | 3 | 4 |
| 1391 | 9412394 | 214 | 1133 | 29 | 7 | 5 |
| 1392 | 9412395 | 234 | 1134 | 22 | 7 | 4 |
| 1393 | 9412396 | 210 | 961 | 26 | 6 | 2 |
| 1394 | 9412397 | 347 | 1486 | 50 | 2 | 4 |
| 1395 | 9412398 | 184 | 907 | 14 | 2 | 2 |
| 1396 | 9412399 | 280 | 1330 | 28 | 3 | 2 |
| 1397 | 9412400 | 210 | 897 | 14 | 4 | 4 |
| 1398 | 9412401 | 240 | 1238 | 25 | 4 | 1 |
| 1399 | 9412402 | 239 | 1134 | 29 | 5 | 2 |
| 1400 | 9412403 | 292 | 1265 | 36 | 1 | 2 |
| 1401 | 9412404 | 243 | 898 | 18 | 3 | 3 |
| 1402 | 9412405 | 235 | 1015 | 26 | 4 | 4 |
| 1403 | 9412406 | 228 | 786 | 5 | 3 | 3 |
| 1404 | 9412407 | 250 | 917 | 29 | 0 | 5 |
| 1405 | 9412408 | 258 | 1009 | 27 | 4 | 3 |
| 1406 | 9412409 | 309 | 1519 | 26 | 5 | 2 |
| 1407 | 9412410 | 243 | 1186 | 11 | 4 | 3 |
| 1408 | 9412411 | 283 | 1238 | 43 | 5 | 4 |
| 1409 | 9412412 | 261 | 1060 | 31 | 7 | 3 |
| 1410 | 9412413 | 211 | 741 | 18 | 1 | 3 |
| 1411 | 9412414 | 210 | 773 | 21 | 3 | 3 |
| 1412 | 9412415 | 283 | 1153 | 25 | 5 | 4 |
| 1413 | 9412416 | 235 | 917 | 20 | 2 | 3 |
| 1414 | 9412417 | 279 | 1297 | 27 | 4 | 5 |
| 1415 | 9412418 | 181 | 767 | 15 | 3 | 1 |
| 1416 | 9412419 | 316 | 1509 | 38 | 0 | 4 |
| 1417 | 9412420 | 225 | 838 | 20 | 4 | 3 |
| 1418 | 9412421 | 222 | 764 | 22 | 7 | 3 |
| 1419 | 9412422 | 269 | 1221 | 28 | 4 | 2 |
| 1420 | 9412423 | 176 | 585 | 16 | 2 | 2 |
| 1421 | 9412424 | 270 | 1261 | 31 | 4 | 1 |
| 1422 | 9412425 | 241 | 777 | 23 | 3 | 5 |
| 1423 | 9412426 | 196 | 714 | 16 | 8 | 3 |
| 1424 | 9412427 | 364 | 1381 | 39 | 3 | 5 |
| 1425 | 9412428 | 252 | 915 | 21 | 4 | 5 |
| 1426 | 9412429 | 426 | 1529 | 37 | 5 | 5 |
| 1427 | 9412430 | 240 | 851 | 25 | 4 | 2 |
| 1428 | 9412431 | 213 | 948 | 28 | 3 | 3 |
| 1429 | 9412432 | 221 | 829 | 21 | 8 | 3 |
| 1430 | 9412433 | 221 | 931 | 29 | 1 | 5 |
| 1431 | 9412434 | 333 | 1693 | 30 | 4 | 1 |
| 1432 | 9412435 | 267 | 1423 | 28 | 5 | 3 |
| 1433 | 9412436 | 281 | 1194 | 28 | 2 | 3 |
| 1434 | 9412437 | 301 | 1275 | 52 | 7 | 3 |
| 1435 | 9412438 | 286 | 1345 | 21 | 2 | 6 |
| 1436 | 9412439 | 373 | 1200 | 33 | 2 | 5 |
| 1437 | 9412440 | 256 | 1283 | 27 | 2 | 2 |
| 1438 | 9412441 | 216 | 735 | 17 | 2 | 5 |
| 1439 | 9412442 | 328 | 1260 | 20 | 1 | 4 |
| 1440 | 9412443 | 214 | 897 | 24 | 1 | 4 |
| 1441 | 9412444 | 222 | 1026 | 19 | 2 | 3 |
| 1442 | 9412445 | 299 | 1485 | 33 | 2 | 5 |
| 1443 | 9412446 | 232 | 1100 | 30 | 3 | 4 |
| 1444 | 9412447 | 262 | 1027 | 23 | 4 | 3 |
| 1445 | 9412448 | 232 | 1098 | 32 | 1 | 4 |
| 1446 | 9412449 | 348 | 1808 | 48 | 2 | 3 |
| 1447 | 9412450 | 297 | 1316 | 37 | 1 | 5 |
| 1448 | 9412451 | 252 | 1075 | 31 | 0 | 1 |
| 1449 | 9412452 | 199 | 808 | 21 | 2 | 3 |
| 1450 | 9412453 | 246 | 1126 | 30 | 3 | 3 |
| 1451 | 9412454 | 325 | 1504 | 52 | 0 | 5 |
| 1452 | 9412455 | 244 | 1067 | 17 | 4 | 2 |
| 1453 | 9412456 | 257 | 1020 | 19 | 1 | 2 |
| 1454 | 9412457 | 230 | 949 | 24 | 3 | 3 |
| 1455 | 9412458 | 197 | 863 | 27 | 1 | 2 |
| 1456 | 9412459 | 232 | 1197 | 41 | 1 | 3 |
| 1457 | 9412460 | 224 | 818 | 25 | 1 | 4 |
| 1458 | 9412461 | 263 | 1263 | 30 | 3 | 4 |
| 1459 | 9412462 | 176 | 654 | 22 | 3 | 3 |
| 1460 | 9412463 | 287 | 1055 | 39 | 3 | 4 |
| 1461 | 9412464 | 246 | 1152 | 29 | 1 | 3 |
| 1462 | 9412465 | 257 | 927 | 30 | 6 | 3 |
| 1463 | 9412466 | 265 | 1145 | 28 | 1 | 2 |
| 1464 | 9412467 | 189 | 705 | 24 | 7 | 3 |
| 1465 | 9412468 | 263 | 1290 | 36 | 6 | 3 |
| 1466 | 9412469 | 261 | 1242 | 27 | 8 | 5 |
| 1467 | 9412470 | 219 | 1022 | 31 | 3 | 3 |
| 1468 | 9412471 | 172 | 717 | 19 | 3 | 2 |
| 1469 | 9412472 | 223 | 1152 | 28 | 3 | 3 |
| 1470 | 9412473 | 175 | 774 | 18 | 5 | 1 |
| 1471 | 9412474 | 248 | 1130 | 24 | 10 | 2 |
| 1472 | 9412475 | 192 | 940 | 20 | 4 | 1 |
| 1473 | 9412476 | 200 | 963 | 29 | 3 | 3 |
| 1474 | 9412477 | 290 | 1663 | 46 | 2 | 4 |
| 1475 | 9412478 | 266 | 921 | 24 | 5 | 2 |
| 1476 | 9412479 | 194 | 939 | 20 | 4 | 3 |
| 1477 | 9412480 | 156 | 673 | 4 | 5 | 0 |
| 1478 | 9412481 | 237 | 1101 | 21 | 6 | 2 |
| 1479 | 9412482 | 250 | 1302 | 23 | 6 | 3 |
| 1480 | 9412483 | 240 | 1158 | 30 | 7 | 1 |
| 1481 | 9412484 | 268 | 1117 | 24 | 5 | 3 |
| 1482 | 9412485 | 249 | 1256 | 41 | 6 | 3 |
| 1483 | 9412486 | 219 | 832 | 16 | 4 | 2 |
| 1484 | 9412487 | 413 | 2309 | 57 | 1 | 4 |
| 1485 | 9412488 | 221 | 1012 | 29 | 0 | 3 |
| 1486 | 9412489 | 262 | 1301 | 30 | 3 | 2 |
| 1487 | 9412490 | 500 | 2020 | 49 | 8 | 5 |
| 1488 | 9412491 | 309 | 1229 | 28 | 6 | 3 |
| 1489 | 9412492 | 184 | 676 | 9 | 2 | 1 |
| 1490 | 9412493 | 318 | 1036 | 22 | 4 | 4 |
| 1491 | 9412494 | 297 | 1092 | 37 | 0 | 5 |
| 1492 | 9412495 | 214 | 751 | 12 | 1 | 3 |
| 1493 | 9412496 | 323 | 1342 | 32 | 3 | 3 |
| 1494 | 9412497 | 332 | 1445 | 23 | 5 | 3 |
| 1495 | 9412498 | 262 | 901 | 26 | 5 | 3 |
| 1496 | 9412499 | 239 | 878 | 28 | 2 | 4 |
| 1497 | 9412500 | 288 | 1302 | 33 | 6 | 4 |
| 1498 | 9412501 | 361 | 1671 | 39 | 3 | 3 |
| 1499 | 9412502 | 205 | 803 | 36 | 4 | 4 |
| 1500 | 9412503 | 191 | 1001 | 18 | 2 | 2 |
| 1501 | 9412504 | 268 | 990 | 21 | 6 | 3 |
| 1502 | 9412505 | 238 | 892 | 29 | 2 | 4 |
| 1503 | 9412506 | 236 | 982 | 21 | 3 | 5 |
| 1504 | 9412507 | 260 | 1124 | 22 | 1 | 3 |
| 1505 | 9412508 | 227 | 770 | 20 | 2 | 2 |
| 1506 | 9412509 | 296 | 1592 | 25 | 3 | 5 |
| 1507 | 9412510 | 268 | 1110 | 27 | 0 | 5 |
| 1508 | 9412511 | 228 | 1073 | 19 | 1 | 2 |
| 1509 | 9412512 | 268 | 1099 | 23 | 1 | 2 |
| 1510 | 9412513 | 287 | 1321 | 28 | 2 | 3 |
| 1511 | 9412514 | 310 | 1506 | 22 | 11 | 6 |
| 1512 | 9412515 | 230 | 1121 | 23 | 5 | 4 |
| 1513 | 9412516 | 281 | 1203 | 23 | 3 | 2 |
| 1514 | 9412517 | 326 | 1595 | 32 | 4 | 2 |
| 1515 | 9412518 | 288 | 1187 | 18 | 3 | 1 |
| 1516 | 9412519 | 273 | 974 | 26 | 6 | 5 |
| 1517 | 9412520 | 288 | 1477 | 32 | 5 | 2 |
| 1518 | 9412521 | 220 | 902 | 18 | 2 | 3 |
| 1519 | 9412522 | 256 | 1371 | 30 | 0 | 1 |
| 1520 | 9412523 | 310 | 1336 | 38 | 2 | 3 |
| 1521 | 9412524 | 220 | 786 | 31 | 0 | 5 |
| 1522 | 9412525 | 500 | 1715 | 50 | 1 | 5 |
| 1523 | 9412526 | 221 | 883 | 22 | 4 | 4 |
| 1524 | 9412527 | 250 | 1330 | 19 | 3 | 2 |
| 1525 | 9412528 | 221 | 885 | 20 | 4 | 3 |
| 1526 | 9412529 | 210 | 824 | 14 | 5 | 5 |
| 1527 | 9412530 | 214 | 887 | 26 | 0 | 4 |
| 1528 | 9412531 | 218 | 1099 | 18 | 2 | 2 |
| 1529 | 9412532 | 304 | 1244 | 32 | 2 | 4 |
| 1530 | 9412533 | 262 | 1048 | 27 | 1 | 2 |
| 1531 | 9412534 | 270 | 958 | 21 | 1 | 4 |
| 1532 | 9412535 | 313 | 1364 | 35 | 3 | 5 |
| 1533 | 9412536 | 257 | 1126 | 36 | 1 | 2 |
| 1534 | 9412537 | 225 | 1122 | 18 | 4 | 4 |
| 1535 | 9412538 | 199 | 945 | 14 | 5 | 3 |
| 1536 | 9412539 | 228 | 1172 | 17 | 1 | 2 |
| 1537 | 9412540 | 381 | 1773 | 44 | 5 | 3 |
| 1538 | 9412541 | 224 | 872 | 21 | 0 | 2 |
| 1539 | 9412542 | 244 | 1298 | 28 | 2 | 4 |
| 1540 | 9412543 | 193 | 732 | 20 | 0 | 2 |
| 1541 | 9412544 | 312 | 1275 | 40 | 3 | 4 |
| 1542 | 9412545 | 231 | 921 | 29 | 2 | 3 |
| 1543 | 9412546 | 292 | 1203 | 34 | 2 | 3 |
| 1544 | 9412547 | 268 | 1171 | 29 | 6 | 3 |
| 1545 | 9412548 | 190 | 773 | 19 | 1 | 3 |
| 1546 | 9412549 | 209 | 758 | 13 | 7 | 4 |
| 1547 | 9412550 | 232 | 846 | 26 | 0 | 4 |
| 1548 | 9412551 | 245 | 1062 | 33 | 1 | 4 |
| 1549 | 9412552 | 277 | 1347 | 31 | 2 | 3 |
| 1550 | 9412553 | 332 | 1002 | 40 | 2 | 3 |
| 1551 | 9412554 | 347 | 1671 | 45 | 1 | 4 |
| 1552 | 9412555 | 201 | 1021 | 25 | 7 | 5 |
| 1553 | 9412556 | 344 | 1671 | 54 | 1 | 6 |
| 1554 | 9412557 | 222 | 978 | 16 | 2 | 3 |
| 1555 | 9412558 | 191 | 907 | 18 | 2 | 4 |
| 1556 | 9412559 | 249 | 1313 | 35 | 3 | 2 |
| 1557 | 9412560 | 210 | 823 | 22 | 4 | 2 |
| 1558 | 9412561 | 278 | 1340 | 40 | 3 | 2 |
| 1559 | 9412562 | 234 | 1080 | 34 | 1 | 3 |
| 1560 | 9412563 | 284 | 1205 | 29 | 4 | 3 |
| 1561 | 9412564 | 238 | 1174 | 34 | 4 | 3 |
| 1562 | 9412565 | 203 | 775 | 27 | 7 | 3 |
| 1563 | 9412566 | 201 | 1099 | 24 | 3 | 2 |
| 1564 | 9412567 | 298 | 1319 | 35 | 7 | 3 |
| 1565 | 9412568 | 250 | 1354 | 35 | 5 | 4 |
| 1566 | 9412569 | 265 | 1044 | 20 | 9 | 3 |
| 1567 | 9412570 | 255 | 1237 | 36 | 8 | 2 |
| 1568 | 9412571 | 210 | 1049 | 36 | 2 | 5 |
| 1569 | 9412572 | 306 | 1464 | 35 | 1 | 4 |
| 1570 | 9412573 | 190 | 678 | 16 | 3 | 3 |
| 1571 | 9412574 | 204 | 1040 | 27 | 1 | 4 |
| 1572 | 9412575 | 198 | 1022 | 19 | 2 | 2 |
| 1573 | 9412576 | 172 | 620 | 16 | 1 | 3 |
| 1574 | 9412577 | 235 | 889 | 17 | 1 | 5 |
| 1575 | 9412578 | 285 | 1379 | 40 | 1 | 2 |
| 1576 | 9412579 | 222 | 962 | 33 | 4 | 4 |
| 1577 | 9412580 | 403 | 1660 | 26 | 4 | 6 |
| 1578 | 9412581 | 232 | 1230 | 30 | 3 | 2 |
| 1579 | 9412582 | 317 | 1297 | 31 | 0 | 4 |
| 1580 | 9412583 | 403 | 1740 | 46 | 3 | 5 |
| 1581 | 9412584 | 305 | 1241 | 36 | 2 | 3 |
| 1582 | 9412585 | 298 | 1118 | 20 | 7 | 5 |
| 1583 | 9412586 | 219 | 658 | 19 | 3 | 3 |
| 1584 | 9412587 | 272 | 1005 | 34 | 1 | 3 |
| 1585 | 9412588 | 257 | 1000 | 12 | 4 | 2 |
| 1586 | 9412589 | 282 | 966 | 18 | 0 | 5 |
| 1587 | 9412590 | 233 | 1025 | 22 | 7 | 3 |
| 1588 | 9412591 | 216 | 831 | 27 | 1 | 4 |
| 1589 | 9412592 | 362 | 1680 | 34 | 4 | 2 |
| 1590 | 9412593 | 326 | 1325 | 23 | 4 | 4 |
| 1591 | 9412594 | 269 | 1187 | 32 | 6 | 4 |
| 1592 | 9412595 | 212 | 973 | 16 | 3 | 3 |
| 1593 | 9412596 | 217 | 933 | 19 | 5 | 3 |
| 1594 | 9412597 | 235 | 838 | 20 | 0 | 3 |
| 1595 | 9412598 | 241 | 965 | 19 | 4 | 5 |
| 1596 | 9412599 | 261 | 840 | 28 | 2 | 3 |
| 1597 | 9412600 | 256 | 1119 | 23 | 4 | 3 |
| 1598 | 9412601 | 261 | 1236 | 25 | 3 | 4 |
| 1599 | 9412602 | 206 | 912 | 19 | 2 | 2 |
| 1600 | 9412603 | 177 | 821 | 20 | 1 | 4 |
| 1601 | 9412604 | 289 | 1578 | 26 | 2 | 3 |
| 1602 | 9412605 | 245 | 1255 | 33 | 5 | 3 |
| 1603 | 9412606 | 213 | 1046 | 24 | 5 | 3 |
| 1604 | 9412607 | 365 | 1352 | 28 | 6 | 4 |
| 1605 | 9412608 | 219 | 839 | 17 | 1 | 1 |
| 1606 | 9412609 | 300 | 1487 | 31 | 4 | 1 |
| 1607 | 9412610 | 189 | 721 | 20 | 5 | 3 |
| 1608 | 9412611 | 234 | 1360 | 16 | 4 | 3 |
| 1609 | 9412612 | 288 | 878 | 18 | 5 | 4 |
| 1610 | 9412613 | 271 | 1345 | 11 | 2 | 2 |
| 1611 | 9412614 | 234 | 1135 | 26 | 2 | 2 |
| 1612 | 9412615 | 251 | 1017 | 24 | 3 | 4 |
| 1613 | 9412616 | 329 | 1414 | 27 | 4 | 2 |
| 1614 | 9412617 | 213 | 1162 | 15 | 2 | 3 |
| 1615 | 9412618 | 197 | 848 | 23 | 3 | 3 |
| 1616 | 9412619 | 287 | 967 | 25 | 3 | 2 |
| 1617 | 9412620 | 260 | 965 | 24 | 5 | 4 |
| 1618 | 9412621 | 201 | 703 | 14 | 7 | 1 |
| 1619 | 9412622 | 208 | 1071 | 22 | 2 | 1 |
| 1620 | 9412623 | 226 | 1076 | 17 | 2 | 6 |
| 1621 | 9412624 | 273 | 1054 | 18 | 3 | 3 |
| 1622 | 9412625 | 369 | 1538 | 50 | 8 | 3 |
| 1623 | 9412626 | 277 | 1355 | 31 | 7 | 2 |
| 1624 | 9412627 | 203 | 968 | 20 | 1 | 4 |
| 1625 | 9412628 | 359 | 1465 | 35 | 3 | 4 |
| 1626 | 9412629 | 221 | 783 | 20 | 1 | 1 |
| 1627 | 9412630 | 296 | 1042 | 34 | 2 | 5 |
| 1628 | 9412631 | 298 | 1089 | 40 | 3 | 5 |
| 1629 | 9412632 | 265 | 1190 | 43 | 4 | 4 |
| 1630 | 9412633 | 246 | 860 | 21 | 0 | 6 |
| 1631 | 9412634 | 195 | 681 | 14 | 2 | 1 |
| 1632 | 9412635 | 297 | 1717 | 48 | 0 | 4 |
| 1633 | 9412636 | 187 | 745 | 22 | 1 | 4 |
| 1634 | 9412637 | 263 | 1181 | 45 | 3 | 3 |
| 1635 | 9412638 | 500 | 1519 | 48 | 2 | 5 |
| 1636 | 9412639 | 151 | 601 | 9 | 4 | 2 |
| 1637 | 9412640 | 260 | 948 | 35 | 2 | 2 |
| 1638 | 9412641 | 278 | 1195 | 41 | 3 | 4 |
| 1639 | 9412642 | 258 | 974 | 26 | 0 | 5 |
| 1640 | 9412643 | 237 | 833 | 22 | 1 | 3 |
| 1641 | 9412644 | 254 | 912 | 27 | 2 | 3 |
| 1642 | 9412645 | 183 | 921 | 11 | 2 | 1 |
| 1643 | 9412646 | 247 | 1054 | 34 | 4 | 2 |
| 1644 | 9412647 | 241 | 956 | 24 | 2 | 0 |
| 1645 | 9412648 | 218 | 777 | 21 | 4 | 5 |
| 1646 | 9412649 | 244 | 1085 | 41 | 4 | 5 |
| 1647 | 9412650 | 232 | 900 | 31 | 5 | 4 |
| 1648 | 9412651 | 194 | 766 | 13 | 4 | 2 |
| 1649 | 9412652 | 187 | 1048 | 18 | 1 | 2 |
| 1650 | 9412653 | 234 | 947 | 24 | 5 | 4 |
| 1651 | 9412654 | 284 | 1079 | 21 | 8 | 5 |
| 1652 | 9412655 | 208 | 1068 | 20 | 6 | 2 |
| 1653 | 9412656 | 180 | 713 | 15 | 7 | 3 |
| 1654 | 9412657 | 406 | 2049 | 30 | 4 | 4 |
| 1655 | 9412658 | 221 | 805 | 21 | 3 | 2 |
| 1656 | 9412659 | 208 | 1003 | 18 | 1 | 3 |
| 1657 | 9412660 | 248 | 1029 | 29 | 5 | 4 |
| 1658 | 9412661 | 212 | 971 | 22 | 4 | 4 |
| 1659 | 9412662 | 175 | 788 | 18 | 1 | 1 |
| 1660 | 9412663 | 217 | 989 | 17 | 5 | 4 |
| 1661 | 9412664 | 209 | 849 | 24 | 2 | 2 |
| 1662 | 9412665 | 217 | 1165 | 33 | 2 | 1 |
| 1663 | 9412666 | 318 | 1081 | 38 | 3 | 4 |
| 1664 | 9412667 | 187 | 822 | 11 | 1 | 4 |
| 1665 | 9412668 | 249 | 1174 | 20 | 1 | 4 |
| 1666 | 9412669 | 235 | 908 | 21 | 3 | 4 |
| 1667 | 9412670 | 222 | 964 | 25 | 2 | 3 |
| 1668 | 9412671 | 296 | 953 | 30 | 4 | 6 |
| 1669 | 9412672 | 209 | 641 | 16 | 1 | 4 |
| 1670 | 9412673 | 255 | 1351 | 20 | 4 | 3 |
| 1671 | 9412674 | 318 | 1660 | 40 | 1 | 3 |
| 1672 | 9412675 | 263 | 735 | 15 | 1 | 5 |
| 1673 | 9412676 | 168 | 553 | 11 | 4 | 1 |
| 1674 | 9412677 | 230 | 910 | 15 | 2 | 5 |
| 1675 | 9412678 | 248 | 891 | 25 | 2 | 4 |
| 1676 | 9412679 | 222 | 994 | 19 | 2 | 5 |
| 1677 | 9412680 | 244 | 1128 | 19 | 3 | 1 |
| 1678 | 9412681 | 247 | 990 | 25 | 4 | 2 |
| 1679 | 9412682 | 263 | 817 | 20 | 2 | 4 |
| 1680 | 9412683 | 340 | 1151 | 20 | 2 | 3 |
| 1681 | 9412684 | 243 | 1160 | 15 | 4 | 2 |
| 1682 | 9412685 | 236 | 805 | 26 | 4 | 3 |
| 1683 | 9412686 | 219 | 1103 | 17 | 6 | 2 |
| 1684 | 9412687 | 273 | 999 | 16 | 5 | 3 |
| 1685 | 9412688 | 306 | 1537 | 26 | 1 | 3 |
| 1686 | 9412689 | 278 | 1137 | 29 | 1 | 3 |
| 1687 | 9412690 | 397 | 1394 | 33 | 1 | 5 |
| 1688 | 9412691 | 193 | 1044 | 21 | 1 | 4 |
| 1689 | 9412692 | 262 | 1336 | 32 | 5 | 1 |
| 1690 | 9412693 | 344 | 1060 | 32 | 3 | 5 |
| 1691 | 9412694 | 241 | 852 | 25 | 5 | 2 |
| 1692 | 9412695 | 321 | 1220 | 31 | 7 | 6 |
| 1693 | 9412696 | 228 | 987 | 16 | 0 | 2 |
| 1694 | 9412697 | 229 | 846 | 30 | 8 | 4 |
| 1695 | 9412698 | 215 | 1010 | 22 | 3 | 5 |
| 1696 | 9412699 | 297 | 1323 | 38 | 1 | 4 |
| 1697 | 9412700 | 190 | 777 | 21 | 8 | 3 |
| 1698 | 9412701 | 212 | 897 | 25 | 2 | 4 |
| 1699 | 9412702 | 232 | 965 | 20 | 4 | 4 |
| 1700 | 9412703 | 226 | 765 | 24 | 9 | 5 |
| 1701 | 9412704 | 313 | 1343 | 20 | 6 | 5 |
| 1702 | 9412705 | 271 | 1138 | 16 | 1 | 5 |
| 1703 | 9412706 | 173 | 673 | 9 | 2 | 2 |
| 1704 | 9412707 | 285 | 1247 | 33 | 2 | 5 |
| 1705 | 9412708 | 230 | 1081 | 29 | 4 | 2 |
| 1706 | 9412709 | 270 | 1279 | 27 | 2 | 5 |
| 1707 | 9412710 | 267 | 1142 | 33 | 2 | 4 |
| 1708 | 9412711 | 228 | 1015 | 18 | 4 | 4 |
| 1709 | 9412712 | 256 | 1300 | 22 | 6 | 3 |
| 1710 | 9412713 | 198 | 827 | 20 | 0 | 1 |
| 1711 | 9412714 | 207 | 875 | 19 | 2 | 3 |
| 1712 | 9412715 | 230 | 871 | 16 | 1 | 4 |
| 1713 | 9412716 | 305 | 1319 | 47 | 4 | 4 |
| 1714 | 9412717 | 248 | 927 | 24 | 0 | 2 |
| 1715 | 9412718 | 233 | 894 | 27 | 3 | 3 |
| 1716 | 9412719 | 280 | 1211 | 44 | 0 | 3 |
| 1717 | 9412720 | 249 | 1185 | 36 | 3 | 4 |
| 1718 | 9412721 | 258 | 912 | 31 | 1 | 3 |
| 1719 | 9412722 | 250 | 1035 | 24 | 3 | 5 |
| 1720 | 9412723 | 214 | 1007 | 25 | 3 | 1 |
| 1721 | 9412724 | 290 | 1189 | 27 | 0 | 2 |
| 1722 | 9412725 | 286 | 1207 | 37 | 3 | 5 |
| 1723 | 9412726 | 190 | 652 | 18 | 2 | 3 |
| 1724 | 9412727 | 190 | 839 | 25 | 2 | 1 |
| 1725 | 9412728 | 313 | 1260 | 33 | 1 | 2 |
| 1726 | 9412729 | 206 | 751 | 17 | 1 | 4 |
| 1727 | 9412730 | 183 | 544 | 12 | 4 | 2 |
| 1728 | 9412731 | 217 | 1016 | 28 | 3 | 3 |
| 1729 | 9412732 | 226 | 1017 | 33 | 1 | 3 |
| 1730 | 9412733 | 253 | 1257 | 41 | 6 | 4 |
| 1731 | 9412734 | 224 | 963 | 25 | 4 | 4 |
| 1732 | 9412735 | 228 | 854 | 21 | 1 | 3 |
| 1733 | 9412736 | 218 | 1259 | 25 | 3 | 1 |
| 1734 | 9412737 | 308 | 1412 | 33 | 4 | 3 |
| 1735 | 9412738 | 290 | 1722 | 36 | 2 | 2 |
| 1736 | 9412739 | 235 | 1269 | 21 | 0 | 4 |
| 1737 | 9412740 | 170 | 747 | 13 | 2 | 2 |
| 1738 | 9412741 | 255 | 1250 | 36 | 2 | 3 |
| 1739 | 9412742 | 205 | 1028 | 23 | 1 | 2 |
| 1740 | 9412743 | 331 | 1587 | 47 | 2 | 5 |
| 1741 | 9412744 | 263 | 1259 | 30 | 4 | 3 |
| 1742 | 9412745 | 205 | 711 | 24 | 3 | 3 |
| 1743 | 9412746 | 245 | 1412 | 35 | 1 | 6 |
| 1744 | 9412747 | 184 | 779 | 13 | 2 | 2 |
| 1745 | 9412748 | 259 | 1082 | 32 | 3 | 3 |
| 1746 | 9412749 | 346 | 1460 | 35 | 1 | 3 |
| 1747 | 9412750 | 331 | 1636 | 47 | 5 | 4 |
| 1748 | 9412751 | 278 | 1263 | 17 | 4 | 4 |
| 1749 | 9412752 | 309 | 1453 | 19 | 5 | 3 |
| 1750 | 9412753 | 224 | 1142 | 29 | 5 | 2 |
| 1751 | 9412754 | 176 | 817 | 18 | 3 | 4 |
| 1752 | 9412755 | 196 | 870 | 11 | 2 | 2 |
| 1753 | 9412756 | 254 | 1175 | 24 | 6 | 3 |
| 1754 | 9412757 | 231 | 1040 | 28 | 2 | 2 |
| 1755 | 9412758 | 211 | 877 | 26 | 2 | 3 |
| 1756 | 9412759 | 275 | 979 | 32 | 5 | 5 |
| 1757 | 9412760 | 326 | 1558 | 38 | 1 | 4 |
| 1758 | 9412761 | 236 | 1012 | 22 | 4 | 2 |
| 1759 | 9412762 | 233 | 901 | 16 | 3 | 3 |
| 1760 | 9412763 | 244 | 963 | 35 | 1 | 6 |
| 1761 | 9412764 | 207 | 685 | 16 | 5 | 2 |
| 1762 | 9412765 | 231 | 960 | 30 | 4 | 3 |
| 1763 | 9412766 | 257 | 996 | 29 | 4 | 4 |
| 1764 | 9412767 | 216 | 936 | 18 | 5 | 2 |
| 1765 | 9412768 | 336 | 1411 | 31 | 4 | 3 |
| 1766 | 9412769 | 248 | 1136 | 24 | 4 | 5 |
| 1767 | 9412770 | 227 | 735 | 16 | 10 | 4 |
| 1768 | 9412771 | 206 | 771 | 13 | 1 | 2 |
| 1769 | 9412772 | 210 | 702 | 16 | 4 | 2 |
| 1770 | 9412773 | 312 | 1361 | 34 | 1 | 4 |
| 1771 | 9412774 | 224 | 982 | 22 | 8 | 3 |
| 1772 | 9412775 | 274 | 1068 | 27 | 11 | 5 |
| 1773 | 9412776 | 185 | 613 | 15 | 1 | 4 |
| 1774 | 9412777 | 275 | 1256 | 31 | 1 | 1 |
| 1775 | 9412778 | 272 | 1276 | 25 | 5 | 2 |
| 1776 | 9412779 | 289 | 1153 | 31 | 3 | 6 |
| 1777 | 9412780 | 294 | 1117 | 38 | 7 | 4 |
| 1778 | 9412781 | 327 | 1502 | 16 | 5 | 4 |
| 1779 | 9412782 | 231 | 1116 | 20 | 3 | 3 |
| 1780 | 9412783 | 227 | 955 | 20 | 0 | 2 |
| 1781 | 9412784 | 217 | 1025 | 22 | 2 | 1 |
| 1782 | 9412785 | 220 | 888 | 28 | 4 | 4 |
| 1783 | 9412786 | 282 | 1404 | 32 | 7 | 4 |
| 1784 | 9412787 | 276 | 1202 | 25 | 1 | 4 |
| 1785 | 9412788 | 232 | 1109 | 28 | 10 | 5 |
| 1786 | 9412789 | 197 | 720 | 14 | 2 | 3 |
| 1787 | 9412790 | 245 | 1192 | 20 | 4 | 3 |
| 1788 | 9412791 | 216 | 874 | 29 | 0 | 4 |
| 1789 | 9412792 | 164 | 659 | 16 | 1 | 4 |
| 1790 | 9412793 | 283 | 1197 | 33 | 3 | 3 |
| 1791 | 9412794 | 253 | 1092 | 27 | 1 | 4 |
| 1792 | 9412795 | 281 | 1228 | 38 | 3 | 4 |
| 1793 | 9412796 | 195 | 619 | 18 | 1 | 1 |
| 1794 | 9412797 | 259 | 910 | 22 | 0 | 3 |
| 1795 | 9412798 | 267 | 987 | 16 | 0 | 3 |
| 1796 | 9412799 | 278 | 977 | 28 | 5 | 4 |
| 1797 | 9412800 | 210 | 858 | 21 | 0 | 2 |
| 1798 | 9412801 | 435 | 1936 | 34 | 1 | 5 |
| 1799 | 9412802 | 236 | 1050 | 24 | 3 | 4 |
| 1800 | 9412803 | 246 | 1012 | 26 | 1 | 3 |
| 1801 | 9412804 | 221 | 805 | 19 | 4 | 3 |
| 1802 | 9412805 | 239 | 1177 | 28 | 1 | 2 |
| 1803 | 9412806 | 276 | 1070 | 31 | 2 | 5 |
| 1804 | 9412807 | 234 | 1029 | 26 | 0 | 4 |
| 1805 | 9412808 | 244 | 944 | 35 | 5 | 4 |
| 1806 | 9412809 | 179 | 623 | 15 | 3 | 3 |
| 1807 | 9412810 | 224 | 1185 | 25 | 3 | 4 |
| 1808 | 9412811 | 280 | 1488 | 38 | 4 | 2 |
| 1809 | 9412812 | 381 | 1664 | 37 | 3 | 5 |
| 1810 | 9412813 | 192 | 715 | 21 | 2 | 4 |
| 1811 | 9412814 | 195 | 645 | 24 | 0 | 4 |
| 1812 | 9412815 | 157 | 603 | 14 | 1 | 3 |
| 1813 | 9412816 | 196 | 786 | 13 | 0 | 3 |
| 1814 | 9412817 | 205 | 875 | 27 | 5 | 4 |
| 1815 | 9412818 | 189 | 810 | 19 | 0 | 2 |
| 1816 | 9412819 | 225 | 985 | 26 | 3 | 3 |
| 1817 | 9412820 | 345 | 1637 | 42 | 5 | 4 |
| 1818 | 9412821 | 232 | 1170 | 32 | 1 | 1 |
| 1819 | 9412822 | 214 | 749 | 18 | 5 | 1 |
| 1820 | 9412823 | 229 | 1005 | 27 | 9 | 4 |
| 1821 | 9412824 | 190 | 838 | 19 | 5 | 2 |
| 1822 | 9412825 | 266 | 1236 | 32 | 3 | 2 |
| 1823 | 9412826 | 235 | 1221 | 32 | 5 | 2 |
| 1824 | 9412827 | 264 | 1196 | 26 | 8 | 3 |
| 1825 | 9412828 | 224 | 1132 | 21 | 2 | 4 |
| 1826 | 9412829 | 254 | 1323 | 13 | 3 | 3 |
| 1827 | 9412830 | 191 | 690 | 17 | 3 | 1 |
| 1828 | 9412831 | 227 | 918 | 18 | 0 | 1 |
| 1829 | 9412832 | 228 | 1110 | 30 | 2 | 2 |
| 1830 | 9412833 | 247 | 1416 | 29 | 3 | 2 |
| 1831 | 9412834 | 218 | 925 | 26 | 3 | 6 |
| 1832 | 9412835 | 275 | 1468 | 15 | 6 | 4 |
| 1833 | 9412836 | 213 | 1111 | 17 | 6 | 3 |
| 1834 | 9412837 | 256 | 1318 | 18 | 1 | 2 |
| 1835 | 9412838 | 258 | 1092 | 33 | 4 | 3 |
| 1836 | 9412839 | 224 | 1013 | 31 | 8 | 5 |
| 1837 | 9412840 | 271 | 1321 | 25 | 7 | 4 |
| 1838 | 9412841 | 202 | 823 | 17 | 4 | 1 |
| 1839 | 9412842 | 292 | 1472 | 31 | 7 | 2 |
| 1840 | 9412843 | 187 | 648 | 22 | 1 | 4 |
| 1841 | 9412844 | 291 | 1274 | 20 | 4 | 4 |
| 1842 | 9412845 | 235 | 916 | 22 | 1 | 4 |
| 1843 | 9412846 | 325 | 1366 | 36 | 5 | 5 |
| 1844 | 9412847 | 301 | 1121 | 22 | 3 | 5 |
| 1845 | 9412848 | 297 | 1268 | 35 | 6 | 4 |
| 1846 | 9412849 | 224 | 1162 | 31 | 2 | 3 |
| 1847 | 9412850 | 223 | 933 | 17 | 0 | 3 |
| 1848 | 9412851 | 237 | 744 | 15 | 1 | 3 |
| 1849 | 9412852 | 286 | 989 | 28 | 6 | 4 |
| 1850 | 9412853 | 220 | 1047 | 27 | 7 | 2 |
| 1851 | 9412854 | 280 | 925 | 27 | 4 | 5 |
| 1852 | 9412855 | 215 | 697 | 18 | 3 | 3 |
| 1853 | 9412856 | 206 | 931 | 20 | 1 | 2 |
| 1854 | 9412857 | 263 | 895 | 25 | 2 | 5 |
| 1855 | 9412858 | 213 | 718 | 11 | 5 | 4 |
| 1856 | 9412859 | 492 | 2633 | 37 | 3 | 2 |
| 1857 | 9412860 | 212 | 949 | 24 | 0 | 2 |
| 1858 | 9412861 | 254 | 982 | 24 | 3 | 4 |
| 1859 | 9412862 | 236 | 1070 | 24 | 1 | 2 |
| 1860 | 9412863 | 184 | 719 | 17 | 3 | 2 |
| 1861 | 9412864 | 260 | 968 | 32 | 3 | 4 |
| 1862 | 9412865 | 207 | 942 | 14 | 5 | 3 |
| 1863 | 9412866 | 189 | 779 | 13 | 7 | 1 |
| 1864 | 9412867 | 289 | 1278 | 27 | 2 | 4 |
| 1865 | 9412868 | 252 | 1225 | 37 | 8 | 1 |
| 1866 | 9412869 | 274 | 1032 | 37 | 3 | 3 |
| 1867 | 9412870 | 226 | 1042 | 29 | 2 | 3 |
| 1868 | 9412871 | 302 | 1409 | 30 | 5 | 3 |
| 1869 | 9412872 | 235 | 1141 | 11 | 2 | 4 |
| 1870 | 9412873 | 334 | 1382 | 38 | 7 | 5 |
| 1871 | 9412874 | 216 | 717 | 16 | 7 | 4 |
| 1872 | 9412875 | 271 | 1171 | 20 | 2 | 2 |
| 1873 | 9412876 | 253 | 1028 | 24 | 4 | 5 |
| 1874 | 9412877 | 301 | 1471 | 24 | 2 | 2 |
| 1875 | 9412878 | 420 | 2118 | 31 | 6 | 4 |
| 1876 | 9412879 | 310 | 1377 | 34 | 4 | 2 |
| 1877 | 9412880 | 195 | 985 | 14 | 1 | 1 |
| 1878 | 9412881 | 274 | 1355 | 31 | 1 | 3 |
| 1879 | 9412882 | 235 | 1013 | 29 | 6 | 2 |
| 1880 | 9412883 | 235 | 856 | 24 | 0 | 4 |
| 1881 | 9412884 | 186 | 849 | 16 | 4 | 5 |
| 1882 | 9412885 | 235 | 1160 | 29 | 3 | 3 |
| 1883 | 9412886 | 291 | 1395 | 37 | 1 | 3 |
| 1884 | 9412887 | 253 | 1044 | 32 | 4 | 4 |
| 1885 | 9412888 | 398 | 1842 | 43 | 1 | 4 |
| 1886 | 9412889 | 288 | 917 | 34 | 5 | 4 |
| 1887 | 9412890 | 266 | 999 | 27 | 5 | 3 |
| 1888 | 9412891 | 237 | 637 | 23 | 3 | 6 |
| 1889 | 9412892 | 254 | 1107 | 31 | 2 | 4 |
| 1890 | 9412893 | 224 | 898 | 23 | 0 | 3 |
| 1891 | 9412894 | 213 | 1026 | 26 | 4 | 3 |
| 1892 | 9412895 | 260 | 1260 | 29 | 7 | 4 |
| 1893 | 9412896 | 226 | 971 | 29 | 2 | 4 |
| 1894 | 9412897 | 286 | 1385 | 41 | 4 | 6 |
| 1895 | 9412898 | 184 | 718 | 16 | 1 | 4 |
| 1896 | 9412899 | 216 | 1170 | 33 | 2 | 3 |
| 1897 | 9412900 | 364 | 1475 | 39 | 3 | 4 |
| 1898 | 9412901 | 177 | 474 | 7 | 6 | 2 |
| 1899 | 9412902 | 295 | 1457 | 34 | 5 | 3 |
| 1900 | 9412903 | 165 | 604 | 15 | 4 | 2 |
| 1901 | 9412904 | 136 | 544 | 11 | 2 | 1 |
| 1902 | 9412905 | 336 | 1420 | 37 | 7 | 4 |
| 1903 | 9412906 | 270 | 1125 | 37 | 2 | 3 |
| 1904 | 9412907 | 270 | 1373 | 39 | 5 | 3 |
| 1905 | 9412908 | 203 | 1178 | 20 | 2 | 3 |
| 1906 | 9412909 | 204 | 766 | 15 | 1 | 0 |
| 1907 | 9412910 | 255 | 1514 | 34 | 6 | 2 |
| 1908 | 9412911 | 205 | 1142 | 29 | 3 | 2 |
| 1909 | 9412912 | 240 | 928 | 19 | 2 | 2 |
| 1910 | 9412913 | 300 | 1384 | 29 | 1 | 3 |
| 1911 | 9412914 | 198 | 881 | 21 | 1 | 3 |
| 1912 | 9412915 | 215 | 1202 | 16 | 7 | 2 |
| 1913 | 9412916 | 244 | 1265 | 28 | 3 | 2 |
| 1914 | 9412917 | 270 | 1134 | 35 | 2 | 3 |
| 1915 | 9412918 | 206 | 612 | 17 | 7 | 2 |
| 1916 | 9412919 | 194 | 861 | 27 | 2 | 4 |
| 1917 | 9412920 | 303 | 1449 | 28 | 2 | 5 |
| 1918 | 9412921 | 284 | 1308 | 21 | 3 | 4 |
| 1919 | 9412922 | 257 | 1120 | 30 | 1 | 2 |
| 1920 | 9412923 | 387 | 1934 | 49 | 6 | 5 |
| 1921 | 9412924 | 238 | 855 | 16 | 2 | 2 |
| 1922 | 9412925 | 298 | 1524 | 30 | 3 | 3 |
| 1923 | 9412926 | 253 | 1141 | 15 | 11 | 2 |
| 1924 | 9412927 | 300 | 1441 | 24 | 4 | 2 |
| 1925 | 9412928 | 290 | 1443 | 25 | 2 | 4 |
| 1926 | 9412929 | 245 | 1315 | 43 | 4 | 4 |
| 1927 | 9412930 | 278 | 1473 | 31 | 2 | 5 |
| 1928 | 9412931 | 223 | 1033 | 14 | 2 | 4 |
| 1929 | 9412932 | 318 | 1723 | 24 | 8 | 2 |
| 1930 | 9412933 | 222 | 859 | 20 | 6 | 2 |
| 1931 | 9412934 | 210 | 730 | 24 | 0 | 4 |
| 1932 | 9412935 | 313 | 1678 | 22 | 1 | 3 |
| 1933 | 9412936 | 348 | 1341 | 32 | 2 | 5 |
| 1934 | 9412937 | 255 | 1096 | 32 | 1 | 6 |
| 1935 | 9412938 | 230 | 1109 | 25 | 1 | 3 |
| 1936 | 9412939 | 246 | 1074 | 29 | 6 | 2 |
| 1937 | 9412940 | 241 | 1100 | 24 | 4 | 3 |
| 1938 | 9412941 | 262 | 951 | 38 | 2 | 4 |
| 1939 | 9412942 | 198 | 797 | 22 | 1 | 4 |
| 1940 | 9412943 | 185 | 645 | 14 | 2 | 1 |
| 1941 | 9412944 | 281 | 1232 | 22 | 8 | 2 |
| 1942 | 9412945 | 270 | 1229 | 39 | 6 | 2 |
| 1943 | 9412946 | 260 | 1095 | 31 | 4 | 4 |
| 1944 | 9412947 | 205 | 883 | 23 | 2 | 4 |
| 1945 | 9412948 | 245 | 1246 | 28 | 3 | 2 |
| 1946 | 9412949 | 229 | 1093 | 25 | 7 | 3 |
| 1947 | 9412950 | 280 | 1164 | 30 | 3 | 3 |
| 1948 | 9412951 | 230 | 964 | 21 | 5 | 4 |
| 1949 | 9412952 | 232 | 1006 | 15 | 6 | 4 |
| 1950 | 9412953 | 258 | 1168 | 30 | 7 | 3 |
| 1951 | 9412954 | 236 | 867 | 24 | 2 | 4 |
| 1952 | 9412955 | 227 | 828 | 16 | 3 | 4 |
| 1953 | 9412956 | 344 | 1388 | 32 | 0 | 4 |
| 1954 | 9412957 | 258 | 1128 | 33 | 0 | 1 |
| 1955 | 9412958 | 195 | 991 | 25 | 5 | 2 |
| 1956 | 9412959 | 246 | 1114 | 24 | 3 | 3 |
| 1957 | 9412960 | 195 | 944 | 23 | 7 | 0 |
| 1958 | 9412961 | 213 | 693 | 20 | 1 | 6 |
| 1959 | 9412962 | 171 | 716 | 12 | 2 | 1 |
| 1960 | 9412963 | 281 | 1173 | 29 | 2 | 5 |
| 1961 | 9412964 | 322 | 1378 | 21 | 0 | 5 |
| 1962 | 9412965 | 235 | 863 | 24 | 5 | 4 |
| 1963 | 9412966 | 208 | 932 | 18 | 1 | 3 |
| 1964 | 9412967 | 228 | 874 | 21 | 2 | 3 |
| 1965 | 9412968 | 333 | 1155 | 32 | 4 | 6 |
| 1966 | 9412969 | 268 | 1103 | 34 | 13 | 5 |
| 1967 | 9412970 | 263 | 1031 | 30 | 4 | 5 |
| 1968 | 9412971 | 251 | 1079 | 21 | 0 | 3 |
| 1969 | 9412972 | 249 | 1055 | 26 | 4 | 5 |
| 1970 | 9412973 | 306 | 1267 | 36 | 3 | 4 |
| 1971 | 9412974 | 208 | 1136 | 24 | 2 | 3 |
| 1972 | 9412975 | 276 | 1222 | 31 | 7 | 3 |
| 1973 | 9412976 | 195 | 796 | 8 | 3 | 4 |
| 1974 | 9412977 | 282 | 1180 | 23 | 1 | 4 |
| 1975 | 9412978 | 177 | 756 | 15 | 1 | 3 |
| 1976 | 9412979 | 500 | 1738 | 50 | 2 | 5 |
| 1977 | 9412980 | 165 | 668 | 18 | 4 | 4 |
| 1978 | 9412981 | 170 | 621 | 20 | 2 | 2 |
| 1979 | 9412982 | 254 | 999 | 31 | 5 | 3 |
| 1980 | 9412983 | 245 | 875 | 21 | 1 | 2 |
| 1981 | 9412984 | 198 | 785 | 19 | 2 | 3 |
| 1982 | 9412985 | 193 | 820 | 24 | 1 | 4 |
| 1983 | 9412986 | 232 | 1008 | 21 | 2 | 3 |
| 1984 | 9412987 | 288 | 1077 | 34 | 3 | 4 |
| 1985 | 9412988 | 200 | 656 | 19 | 3 | 3 |
| 1986 | 9412989 | 286 | 1429 | 42 | 4 | 3 |
| 1987 | 9412990 | 249 | 1239 | 26 | 8 | 1 |
| 1988 | 9412991 | 285 | 1339 | 53 | 3 | 6 |
| 1989 | 9412992 | 220 | 1056 | 38 | 0 | 2 |
| 1990 | 9412993 | 261 | 1160 | 31 | 4 | 1 |
| 1991 | 9412994 | 294 | 1141 | 32 | 1 | 4 |
| 1992 | 9412995 | 214 | 1294 | 31 | 3 | 3 |
| 1993 | 9412996 | 351 | 1837 | 35 | 6 | 1 |
| 1994 | 9412997 | 329 | 1538 | 28 | 5 | 1 |
| 1995 | 9412998 | 191 | 570 | 14 | 5 | 3 |
| 1996 | 9412999 | 223 | 1049 | 30 | 5 | 3 |
| 1997 | 9413000 | 209 | 1144 | 37 | 2 | 1 |
| 1998 | 9413001 | 174 | 901 | 20 | 1 | 2 |
| 1999 | 9413002 | 211 | 1018 | 28 | 8 | 3 |
| 2000 | 9413003 | 221 | 868 | 25 | 5 | 3 |
| 2001 | 9413004 | 195 | 856 | 25 | 3 | 3 |
| 2002 | 9413005 | 227 | 853 | 19 | 3 | 1 |
| 2003 | 9413006 | 222 | 984 | 25 | 4 | 2 |
| 2004 | 9413007 | 364 | 1597 | 44 | 1 | 3 |
| 2005 | 9413008 | 273 | 1305 | 21 | 2 | 2 |
| 2006 | 9413009 | 237 | 869 | 21 | 5 | 4 |
| 2007 | 9413010 | 351 | 1581 | 37 | 3 | 4 |
| 2008 | 9413011 | 261 | 1306 | 31 | 4 | 4 |
| 2009 | 9413012 | 308 | 1557 | 31 | 3 | 2 |
| 2010 | 9413013 | 217 | 844 | 24 | 4 | 2 |
| 2011 | 9413014 | 212 | 960 | 11 | 2 | 3 |
| 2012 | 9413015 | 225 | 1024 | 20 | 1 | 3 |
| 2013 | 9413016 | 319 | 1527 | 40 | 1 | 3 |
| 2014 | 9413017 | 281 | 1422 | 28 | 6 | 2 |
| 2015 | 9413018 | 252 | 1173 | 24 | 1 | 2 |
| 2016 | 9413019 | 306 | 1126 | 27 | 3 | 5 |
| 2017 | 9413020 | 185 | 440 | 14 | 1 | 4 |
| 2018 | 9413021 | 232 | 1005 | 25 | 2 | 4 |
| 2019 | 9413022 | 199 | 872 | 10 | 2 | 4 |
| 2020 | 9413023 | 242 | 1036 | 15 | 6 | 1 |
| 2021 | 9413024 | 321 | 1295 | 31 | 4 | 4 |
| 2022 | 9413025 | 222 | 977 | 25 | 3 | 1 |
| 2023 | 9413026 | 310 | 1374 | 27 | 0 | 4 |
| 2024 | 9413027 | 247 | 984 | 23 | 2 | 5 |
| 2025 | 9413028 | 237 | 1042 | 16 | 1 | 3 |
| 2026 | 9413029 | 197 | 760 | 20 | 5 | 2 |
| 2027 | 9413030 | 304 | 1415 | 27 | 7 | 2 |
| 2028 | 9413031 | 224 | 871 | 23 | 6 | 3 |
| 2029 | 9413032 | 213 | 774 | 16 | 4 | 1 |
| 2030 | 9413033 | 341 | 1383 | 21 | 0 | 3 |
| 2031 | 9413034 | 210 | 785 | 20 | 3 | 1 |
| 2032 | 9413035 | 313 | 1083 | 34 | 2 | 4 |
| 2033 | 9413036 | 206 | 941 | 18 | 1 | 4 |
| 2034 | 9413037 | 209 | 732 | 13 | 3 | 5 |
| 2035 | 9413038 | 240 | 1127 | 20 | 4 | 4 |
| 2036 | 9413039 | 281 | 1228 | 22 | 3 | 5 |
| 2037 | 9413040 | 301 | 1188 | 32 | 5 | 3 |
| 2038 | 9413041 | 245 | 1037 | 15 | 1 | 4 |
| 2039 | 9413042 | 320 | 1271 | 31 | 0 | 2 |
| 2040 | 9413043 | 298 | 1406 | 30 | 6 | 2 |
| 2041 | 9413044 | 284 | 1129 | 28 | 3 | 6 |
| 2042 | 9413045 | 216 | 962 | 32 | 4 | 2 |
| 2043 | 9413046 | 303 | 1298 | 27 | 4 | 2 |
| 2044 | 9413047 | 233 | 1189 | 20 | 5 | 4 |
| 2045 | 9413048 | 241 | 1223 | 21 | 4 | 3 |
| 2046 | 9413049 | 419 | 1642 | 18 | 4 | 3 |
| 2047 | 9413050 | 190 | 749 | 13 | 1 | 2 |
| 2048 | 9413051 | 224 | 911 | 21 | 1 | 2 |
| 2049 | 9413052 | 241 | 782 | 31 | 5 | 4 |
| 2050 | 9413053 | 266 | 1136 | 25 | 1 | 3 |
| 2051 | 9413054 | 216 | 900 | 22 | 3 | 2 |
| 2052 | 9413055 | 229 | 1035 | 21 | 1 | 3 |
| 2053 | 9413056 | 223 | 715 | 27 | 0 | 4 |
| 2054 | 9413057 | 165 | 658 | 14 | 2 | 3 |
| 2055 | 9413058 | 219 | 663 | 10 | 4 | 3 |
| 2056 | 9413059 | 336 | 1292 | 38 | 2 | 5 |
| 2057 | 9413060 | 277 | 1187 | 23 | 0 | 6 |
| 2058 | 9413061 | 447 | 1896 | 47 | 9 | 5 |
| 2059 | 9413062 | 261 | 1210 | 24 | 3 | 3 |
| 2060 | 9413063 | 356 | 1556 | 24 | 2 | 5 |
| 2061 | 9413064 | 262 | 938 | 29 | 1 | 5 |
| 2062 | 9413065 | 256 | 935 | 28 | 1 | 4 |
| 2063 | 9413066 | 190 | 720 | 16 | 2 | 3 |
| 2064 | 9413067 | 218 | 969 | 25 | 2 | 6 |
| 2065 | 9413068 | 221 | 692 | 20 | 4 | 4 |
| 2066 | 9413069 | 253 | 1109 | 29 | 0 | 2 |
| 2067 | 9413070 | 203 | 719 | 15 | 0 | 3 |
| 2068 | 9413071 | 204 | 899 | 19 | 2 | 4 |
| 2069 | 9413072 | 234 | 934 | 24 | 3 | 3 |
| 2070 | 9413073 | 317 | 1448 | 37 | 4 | 4 |
| 2071 | 9413074 | 265 | 1024 | 34 | 0 | 3 |
| 2072 | 9413075 | 281 | 1074 | 25 | 5 | 5 |
| 2073 | 9413076 | 252 | 1144 | 39 | 4 | 3 |
| 2074 | 9413077 | 213 | 575 | 19 | 2 | 3 |
| 2075 | 9413078 | 259 | 1253 | 31 | 3 | 2 |
| 2076 | 9413079 | 202 | 919 | 28 | 0 | 3 |
| 2077 | 9413080 | 222 | 947 | 21 | 0 | 3 |
| 2078 | 9413081 | 213 | 713 | 15 | 1 | 3 |
| 2079 | 9413082 | 206 | 827 | 29 | 4 | 3 |
| 2080 | 9413083 | 193 | 834 | 21 | 5 | 4 |
| 2081 | 9413084 | 167 | 652 | 16 | 4 | 1 |
| 2082 | 9413085 | 209 | 976 | 27 | 5 | 1 |
| 2083 | 9413086 | 209 | 1007 | 20 | 1 | 1 |
| 2084 | 9413087 | 376 | 1711 | 52 | 9 | 4 |
| 2085 | 9413088 | 235 | 1314 | 20 | 0 | 2 |
| 2086 | 9413089 | 230 | 908 | 32 | 4 | 2 |
| 2087 | 9413090 | 475 | 2212 | 56 | 3 | 5 |
| 2088 | 9413091 | 259 | 1249 | 23 | 7 | 3 |
| 2089 | 9413092 | 153 | 516 | 16 | 2 | 1 |
| 2090 | 9413093 | 231 | 1243 | 27 | 4 | 1 |
| 2091 | 9413094 | 194 | 1093 | 29 | 1 | 3 |
| 2092 | 9413095 | 245 | 1100 | 34 | 5 | 4 |
| 2093 | 9413096 | 280 | 1547 | 14 | 2 | 1 |
| 2094 | 9413097 | 231 | 922 | 18 | 10 | 2 |
| 2095 | 9413098 | 246 | 1077 | 32 | 2 | 2 |
| 2096 | 9413099 | 192 | 971 | 20 | 2 | 2 |
| 2097 | 9413100 | 241 | 1075 | 22 | 9 | 3 |
| 2098 | 9413101 | 246 | 1066 | 13 | 2 | 1 |
| 2099 | 9413102 | 260 | 1187 | 24 | 4 | 4 |
| 2100 | 9413103 | 279 | 1284 | 29 | 13 | 4 |
| 2101 | 9413104 | 216 | 996 | 15 | 2 | 3 |
| 2102 | 9413105 | 210 | 1097 | 19 | 2 | 3 |
| 2103 | 9413106 | 351 | 1732 | 40 | 3 | 3 |
| 2104 | 9413107 | 359 | 1487 | 51 | 5 | 5 |
| 2105 | 9413108 | 254 | 1071 | 19 | 1 | 3 |
| 2106 | 9413109 | 243 | 1085 | 16 | 5 | 3 |
| 2107 | 9413110 | 320 | 1477 | 34 | 0 | 5 |
| 2108 | 9413111 | 197 | 810 | 17 | 0 | 1 |
| 2109 | 9413112 | 218 | 809 | 11 | 1 | 3 |
| 2110 | 9413113 | 222 | 881 | 11 | 8 | 3 |
| 2111 | 9413114 | 247 | 1325 | 8 | 5 | 5 |

## Throughput

- Turns simulated: 530922 (first play of each game)
- Aggregate: 290.2 turns/s over 1829.4s wall
- Per game thread: 36.3 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
