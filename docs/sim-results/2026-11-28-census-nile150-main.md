# Simulation: census-nile150-main (2026-11-28)

2112 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 8 threads, started 2026-11-28T18:57:26Z. Wall time 1807.4s.

Source checkout at run start: `0d54a50ebb189896772be9a15db1a278ed20db2e`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["/home/ubuntu/runs/census/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9311003","--threads","8","--label","census-nile150-main","--out-dir","/home/ubuntu/runs/census/out","--rules-experiment","egypt-nile-food=150"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 255.8 / 249 / 145-500 |
| Win reason mix | VP hold 91.7%, Conquest 0.1%, Capitals 7.9%, Turn limit 0.3%, Draw 0.0% |
| Median end turn | 249 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 7.9% / 91.7% / 0.3% / 0.1% |
| Games reaching the World War era (any empire) | 2093 of 2112 (99.1%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 2867 / 788 / 1939 / 140 |
| Hold break rate | 27.5% of started; 28.9% of resolved (broken / (broken + completed)) |
| Hold wins | 1936 |
| First reach to win, turns (mean / median / min-max) | 13.1 / 9 / 9-175 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 283 |
| Wins by a team another team beat to its target | 126 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1936 | 251.7 / 245 / 145-480 |
| Conquest | 2 | 374.0 / 464 / 284-464 |
| Capitals | 167 | 292.7 / 286 / 190-458 |
| Turn limit | 6 | 500.0 / 500 / 500-500 |
| Draw | 1 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 191 | 9.0% |
| India | 188 | 8.9% |
| Byzantium | 200 | 9.5% |
| Germany | 242 | 11.5% |
| Celts | 328 | 15.5% |
| Mongols | 101 | 4.8% |
| Sparta | 215 | 10.2% |
| Athens | 270 | 12.8% |
| Aztecs | 194 | 9.2% |
| Egypt | 94 | 4.5% |
| Rome | 88 | 4.2% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1936 | 91.7% |
| Conquest | 2 | 0.1% |
| Capitals | 167 | 7.9% |
| Turn limit | 6 | 0.3% |
| Draw | 1 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 191 | 12.4% |
| India | 1536 | 188 | 12.2% |
| Byzantium | 1536 | 200 | 13.0% |
| Germany | 1536 | 242 | 15.8% |
| Celts | 1536 | 328 | 21.4% |
| Mongols | 1536 | 101 | 6.6% |
| Sparta | 1536 | 215 | 14.0% |
| Athens | 1536 | 270 | 17.6% |
| Aztecs | 1536 | 194 | 12.6% |
| Egypt | 1536 | 94 | 6.1% |
| Rome | 1536 | 88 | 5.7% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2111 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 191 | 12.4% |
| India | Hard | 1536 | 188 | 12.2% |
| Byzantium | Hard | 1536 | 200 | 13.0% |
| Germany | Hard | 1536 | 242 | 15.8% |
| Celts | Hard | 1536 | 328 | 21.4% |
| Mongols | Hard | 1536 | 101 | 6.6% |
| Sparta | Hard | 1536 | 215 | 14.0% |
| Athens | Hard | 1536 | 270 | 17.6% |
| Aztecs | Hard | 1536 | 194 | 12.6% |
| Egypt | Hard | 1536 | 94 | 6.1% |
| Rome | Hard | 1536 | 88 | 5.7% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 167 | 10.9% | 123 | 163 | 207 | 278 | 423 |
| India | 1536 | 589 | 38.3% | 48 | 88 | 128 | 230 | 372 |
| Byzantium | 1536 | 850 | 55.3% | 70 | 85 | 121 | 178 | 409 |
| Germany | 1536 | 458 | 29.8% | 92 | 133 | 178 | 245 | 412 |
| Celts | 1536 | 1082 | 70.4% | 27 | 188 | 210 | 210 | 284 |
| Mongols | 1536 | 151 | 9.8% | 118 | 169 | 209 | 281 | 369 |
| Sparta | 1536 | 228 | 14.8% | 137 | 175 | 223 | 301 | 416 |
| Athens | 1536 | 627 | 40.8% | 135 | 188 | 255 | 255 | 255 |
| Aztecs | 1536 | 530 | 34.5% | 126 | 199 | 225 | 245 | 353 |
| Egypt | 1536 | 709 | 46.2% | 133 | 194 | 208 | 265 | 425 |
| Rome | 1536 | 67 | 4.4% | 155 | 172 | 211 | 293 | 428 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 669 | 211 | 669 | 371 | 212 | 270 | 0 | - | - | 922 | 193 | 13.0 | 0.5 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 1 | 312 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 145 | 199 | 249 | 323 | 500 |
| Winning team VP | 2 | 10 | 10 | 13 | 16 |
| First Soldier completed (turn, per empire) | 6 | 8 | 13 | 53 | 292 |
| First Settler completed (turn, per empire) | 2 | 12 | 16 | 28 | 250 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 5 | 17 | 23 | 52 | 254 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16133 | 763 |
| First Settler completed | 14630 | 2266 |
| First city founded | 16896 | 0 |
| Second city founded | 15657 | 1239 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 5214 |
| 1 | 2627 |
| 2 | 1897 |
| 3 | 1364 |
| 4 | 1015 |
| 5 | 840 |
| 6 | 652 |
| 7 | 507 |
| 8 | 387 |
| 9 | 261 |
| 10 | 1051 |
| 11 | 584 |
| 12 | 280 |
| 13 | 148 |
| 14 | 45 |
| 15 | 19 |
| 16 | 5 |

## End state

- Average game length: 255.8 turns
- Average cities per empire: 4.09
- Average techs per empire: 29.22
- Average eliminations per game: 3.25

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2111 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4781** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 9192 | 628 | 6.8% | 54.4% | 29.7% |
| Wide | 4176 | 1342 | 32.1% | 24.7% | 63.6% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 19 | 5 | 26.3% | 0.1% | 0.2% |
| Economic | 779 | 126 | 16.2% | 4.6% | 6.0% |
| Generalist | 2730 | 10 | 0.4% | 16.2% | 0.5% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 18.3% / 2.7% (1925) | n/a / n/a (0) | 30.0% / 1.9% (18) | 23.6% / 5.3% (654) | 85.6% / 1.4% (1749) |
| Wide | 79.0% / 2.7% (1925) | — | n/a / n/a (0) | 56.1% / 1.7% (15) | 60.1% / 4.4% (570) | 96.4% / 0.6% (1595) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 68.1% / 1.9% (18) | 42.2% / 1.7% (15) | n/a / n/a (0) | — | 40.0% / 10.0% (5) | 87.3% / 2.9% (17) |
| Economic | 71.1% / 5.3% (654) | 35.5% / 4.4% (570) | n/a / n/a (0) | 50.0% / 10.0% (5) | — | 94.3% / 1.3% (508) |
| Generalist | 13.1% / 1.4% (1749) | 3.0% / 0.6% (1595) | n/a / n/a (0) | 9.8% / 2.9% (17) | 4.4% / 1.3% (508) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 24 / 564 | 152 / 517 | 0 / 0 | 0 / 1 | 15 / 145 | 0 / 309 |
| India | 74 / 876 | 112 / 326 | 0 / 0 | 0 / 1 | 1 / 8 | 1 / 325 |
| Byzantium | 61 / 676 | 120 / 443 | 0 / 0 | 1 / 6 | 18 / 113 | 0 / 298 |
| Germany | 45 / 588 | 182 / 540 | 0 / 0 | 1 / 1 | 13 / 62 | 1 / 345 |
| Celts | 44 / 541 | 272 / 633 | 0 / 0 | 0 / 0 | 12 / 93 | 0 / 269 |
| Mongols | 66 / 1185 | 34 / 88 | 0 / 0 | 0 / 0 | 1 / 6 | 0 / 257 |
| Sparta | 124 / 1251 | 65 / 223 | 0 / 0 | 1 / 3 | 23 / 47 | 2 / 12 |
| Athens | 43 / 574 | 207 / 505 | 0 / 0 | 0 / 1 | 16 / 100 | 4 / 356 |
| Aztecs | 51 / 691 | 130 / 421 | 0 / 0 | 0 / 0 | 12 / 83 | 1 / 341 |
| Egypt | 19 / 811 | 62 / 464 | 0 / 0 | 2 / 6 | 10 / 107 | 1 / 148 |
| Rome | 77 / 1435 | 6 / 16 | 0 / 0 | 0 / 0 | 5 / 15 | 0 / 70 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2111 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 32823/2112 | 15.541 | 2112/2112 (100.0%) |
| Peace offers | 216484/2112 | 102.502 | 2112/2112 (100.0%) |
| Peace agreements | 26332/2112 | 12.468 | 2112/2112 (100.0%) |
| Battles | 2261654/2112 | 1070.859 | 2112/2112 (100.0%) |
| City captures | 53622/2112 | 25.389 | 2112/2112 (100.0%) |
| Settler captures | 7066/2112 | 3.346 | 1952/2112 (92.4%) |
| Eliminations | 6865/2112 | 3.250 | 2095/2112 (99.2%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 12520/16896 | 12520/16896 | 6634/2111 |
| Faction goals | 8808/16896 | 8808/16896 | 3816/2111 |
| Era objectives | 28115/16896 | 28115/16896 | 8910/2111 |
| Capitals taken | 5449/16896 | 5449/16896 | 3339/2111 |
| Total VP | 54892/16896 | 54892/16896 | 22699/2111 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 170/1433 (11.9%) | 1 |
| Tied leaders (winner in set) | 453/679 (66.7%) | 0 |
| Any leader set | 623/2112 (29.5%) | 1 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15734/16896 | 5 | 21 | 29 | 33 | 250 | -2.2 (2111) |
| Medieval | 14883/16896 | 36 | 59 | 63 | 69 | 255 | -2.3 (2111) |
| Renaissance | 14688/16896 | 61 | 86 | 93 | 106 | 256 | -4.6 (2111) |
| Industrial | 14018/16896 | 89 | 114 | 125 | 146 | 256 | -8.1 (2111) |
| Machine Age | 12291/16896 | 118 | 144 | 158 | 184 | 401 | -10.6 (2111) |
| World War | 9588/16896 | 139 | 169 | 187 | 217 | 339 | -12.1 (2088) |
| Modern | 6427/16896 | 161 | 193 | 217 | 254 | 405 | -11.6 (1863) |
| Future | 3515/16896 | 178 | 219 | 248 | 278 | 446 | -8.9 (1321) |

Research idle turns (techs left, no research set): 7, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16814/16896 | 9 | 3173 BC | 6000 BC |
| Ancient | Bronze Working | 14959/16896 | 18 | 2242 BC | 3300 BC |
| Ancient | Masonry | 16892/16896 | 12 | 2863 BC | 3000 BC |
| Ancient | Currency | 15945/16896 | 27 | 1311 BC | 600 BC |
| Ancient | Writing | 16026/16896 | 25 | 1518 BC | 3200 BC |
| Classical | Mathematics | 15045/16896 | 45 | 251 BC | 300 BC |
| Classical | Engineering | 14935/16896 | 52 | 100 AD | n/a |
| Classical | Iron Working | 15181/16896 | 39 | 551 BC | 1200 BC |
| Classical | Code of Laws | 14903/16896 | 60 | 500 AD | 1754 BC |
| Classical | Philosophy | 14886/16896 | 62 | 560 AD | 500 BC |
| Medieval | Feudalism | 14818/16896 | 77 | 1010 AD | n/a |
| Medieval | Machinery | 14847/16896 | 72 | 860 AD | n/a |
| Medieval | Chivalry | 13469/16896 | 83 | 1190 AD | n/a |
| Medieval | Education | 14729/16896 | 89 | 1370 AD | 1088 AD |
| Medieval | Crop Rotation | 14696/16896 | 92 | 1420 AD | n/a |
| Renaissance | Gunpowder | 14634/16896 | 100 | 1500 AD | n/a |
| Renaissance | Metallurgy | 14433/16896 | 111 | 1610 AD | n/a |
| Renaissance | Military Engineering | 14492/16896 | 108 | 1580 AD | n/a |
| Renaissance | Banking | 14188/16896 | 121 | 1710 AD | 1397 AD |
| Renaissance | Printing Press | 14069/16896 | 123 | 1730 AD | 1440 AD |
| Industrial | Rifling | 12930/16896 | 147 | 1831 AD | n/a |
| Industrial | Military Science | 13361/16896 | 139 | 1802 AD | n/a |
| Industrial | Ballistics | 13097/16896 | 151 | 1846 AD | n/a |
| Industrial | Industrialization | 13704/16896 | 134 | 1783 AD | 1769 AD |
| Industrial | Railways | 12295/16896 | 158 | 1872 AD | 1825 AD |
| Machine Age | Replaceable Parts | 11037/16896 | 173 | 1894 AD | 1800 AD |
| Machine Age | Combustion | 11649/16896 | 167 | 1887 AD | 1876 AD |
| Machine Age | Steel | 11056/16896 | 172 | 1893 AD | 1856 AD |
| Machine Age | Flight | 10127/16896 | 182 | 1904 AD | 1903 AD |
| Machine Age | Electricity | 9656/16896 | 187 | 1910 AD | 1879 AD |
| World War | Mass Mobilisation | 7913/16896 | 202 | 1931 AD | n/a |
| World War | Rocketry | 7500/16896 | 206 | 1937 AD | 1926 AD |
| World War | Armoured Warfare | 7145/16896 | 211 | 1944 AD | 1916 AD |
| World War | Air Power | 6773/16896 | 214 | 1948 AD | n/a |
| World War | Electronics | 8867/16896 | 194 | 1919 AD | n/a |
| Modern | Mechanised Warfare | 4806/16896 | 231 | 1988 AD | n/a |
| Modern | Composite Armour | 4370/16896 | 236 | 2000 AD | n/a |
| Modern | Guided Missiles | 4102/16896 | 241 | 2011 AD | n/a |
| Modern | Jet Engines | 3976/16896 | 245 | 2018 AD | 1939 AD |
| Modern | Green Revolution | 5579/16896 | 225 | 1974 AD | n/a |
| Future | Autonomous Systems | 2408/16896 | 256 | 2032 AD | n/a |
| Future | Robotics | 2008/16896 | 265 | 2041 AD | n/a |
| Future | Fusion Power | 1917/16896 | 257 | 2033 AD | n/a |
| Future | Stealth Technology | 2768/16896 | 256 | 2032 AD | n/a |
| Future | Recursive AI | 1667/16896 | 257 | 2033 AD | n/a |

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
| 0 | 0.00 | 37.81 |
| 1 | 66.70 | 8.42 |
| 2 | 20.04 | 3.33 |
| 3 | 5.23 | 0.80 |
| 4 | 0.99 | 0.18 |
| 5 | 0.17 | 0.04 |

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
| 16 | 9311019 | 299 | 1152 | 34 | 0 | 6 |
| 17 | 9311020 | 228 | 915 | 29 | 5 | 2 |
| 18 | 9311021 | 212 | 946 | 28 | 5 | 3 |
| 19 | 9311022 | 306 | 1317 | 38 | 7 | 4 |
| 20 | 9311023 | 280 | 1210 | 32 | 2 | 3 |
| 21 | 9311024 | 249 | 1087 | 32 | 2 | 4 |
| 22 | 9311025 | 261 | 1085 | 15 | 2 | 4 |
| 23 | 9311026 | 365 | 1576 | 21 | 5 | 2 |
| 24 | 9311027 | 244 | 1012 | 16 | 4 | 2 |
| 25 | 9311028 | 267 | 1141 | 32 | 5 | 4 |
| 26 | 9311029 | 215 | 909 | 15 | 5 | 5 |
| 27 | 9311030 | 201 | 704 | 8 | 4 | 3 |
| 28 | 9311031 | 412 | 1449 | 35 | 2 | 2 |
| 29 | 9311032 | 331 | 1391 | 36 | 6 | 4 |
| 30 | 9311033 | 454 | 1649 | 47 | 2 | 5 |
| 31 | 9311034 | 283 | 1273 | 19 | 3 | 3 |
| 32 | 9311035 | 313 | 1186 | 35 | 1 | 3 |
| 33 | 9311036 | 204 | 775 | 17 | 2 | 2 |
| 34 | 9311037 | 339 | 1591 | 16 | 3 | 4 |
| 35 | 9311038 | 374 | 1518 | 39 | 2 | 3 |
| 36 | 9311039 | 305 | 1282 | 33 | 7 | 5 |
| 37 | 9311040 | 232 | 911 | 22 | 4 | 4 |
| 38 | 9311041 | 359 | 1335 | 30 | 4 | 4 |
| 39 | 9311042 | 243 | 714 | 24 | 4 | 3 |
| 40 | 9311043 | 256 | 1185 | 32 | 4 | 5 |
| 41 | 9311044 | 314 | 1258 | 26 | 4 | 3 |
| 42 | 9311045 | 210 | 848 | 23 | 3 | 2 |
| 43 | 9311046 | 205 | 827 | 29 | 2 | 4 |
| 44 | 9311047 | 214 | 892 | 14 | 3 | 2 |
| 45 | 9311048 | 232 | 1020 | 28 | 4 | 1 |
| 46 | 9311049 | 288 | 1194 | 39 | 5 | 4 |
| 47 | 9311050 | 285 | 1302 | 38 | 2 | 2 |
| 48 | 9311051 | 216 | 984 | 30 | 1 | 4 |
| 49 | 9311052 | 249 | 1166 | 23 | 0 | 0 |
| 50 | 9311053 | 239 | 1041 | 27 | 4 | 4 |
| 51 | 9311054 | 254 | 771 | 30 | 0 | 4 |
| 52 | 9311055 | 226 | 928 | 31 | 5 | 2 |
| 53 | 9311056 | 341 | 1480 | 55 | 7 | 4 |
| 54 | 9311057 | 203 | 855 | 23 | 4 | 2 |
| 55 | 9311058 | 183 | 698 | 14 | 0 | 1 |
| 56 | 9311059 | 261 | 1059 | 16 | 7 | 1 |
| 57 | 9311060 | 179 | 636 | 9 | 9 | 2 |
| 58 | 9311061 | 183 | 630 | 18 | 1 | 0 |
| 59 | 9311062 | 221 | 1106 | 24 | 1 | 3 |
| 60 | 9311063 | 203 | 728 | 21 | 4 | 0 |
| 61 | 9311064 | 243 | 1063 | 29 | 6 | 5 |
| 62 | 9311065 | 238 | 983 | 35 | 2 | 1 |
| 63 | 9311066 | 246 | 1021 | 29 | 2 | 4 |
| 64 | 9311067 | 251 | 1093 | 18 | 0 | 2 |
| 65 | 9311068 | 229 | 980 | 17 | 2 | 2 |
| 66 | 9311069 | 223 | 824 | 21 | 4 | 4 |
| 67 | 9311070 | 221 | 943 | 23 | 4 | 4 |
| 68 | 9311071 | 244 | 1161 | 22 | 2 | 3 |
| 69 | 9311072 | 315 | 1357 | 30 | 4 | 4 |
| 70 | 9311073 | 267 | 979 | 30 | 5 | 2 |
| 71 | 9311074 | 274 | 1339 | 26 | 4 | 5 |
| 72 | 9311075 | 291 | 1256 | 19 | 4 | 3 |
| 73 | 9311076 | 300 | 1513 | 28 | 4 | 2 |
| 74 | 9311077 | 288 | 1507 | 34 | 4 | 3 |
| 75 | 9311078 | 177 | 683 | 11 | 1 | 2 |
| 76 | 9311079 | 224 | 924 | 20 | 4 | 2 |
| 77 | 9311080 | 297 | 1384 | 47 | 9 | 5 |
| 78 | 9311081 | 368 | 1570 | 36 | 7 | 5 |
| 79 | 9311082 | 246 | 1184 | 14 | 4 | 4 |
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
| 104 | 9311107 | 185 | 592 | 10 | 5 | 2 |
| 105 | 9311108 | 220 | 1018 | 11 | 0 | 3 |
| 106 | 9311109 | 241 | 809 | 24 | 4 | 3 |
| 107 | 9311110 | 242 | 1036 | 24 | 2 | 2 |
| 108 | 9311111 | 197 | 793 | 13 | 3 | 3 |
| 109 | 9311112 | 216 | 878 | 23 | 7 | 3 |
| 110 | 9311113 | 242 | 1099 | 25 | 1 | 4 |
| 111 | 9311114 | 252 | 989 | 24 | 10 | 5 |
| 112 | 9311115 | 268 | 1113 | 36 | 4 | 5 |
| 113 | 9311116 | 354 | 1674 | 26 | 3 | 6 |
| 114 | 9311117 | 214 | 937 | 12 | 4 | 3 |
| 115 | 9311118 | 375 | 1836 | 19 | 1 | 4 |
| 116 | 9311119 | 217 | 805 | 22 | 3 | 5 |
| 117 | 9311120 | 214 | 952 | 24 | 2 | 3 |
| 118 | 9311121 | 320 | 1325 | 25 | 4 | 6 |
| 119 | 9311122 | 284 | 1031 | 35 | 0 | 3 |
| 120 | 9311123 | 231 | 954 | 14 | 5 | 4 |
| 121 | 9311124 | 358 | 1316 | 33 | 6 | 6 |
| 122 | 9311125 | 500 | 1560 | 38 | 4 | 5 |
| 123 | 9311126 | 220 | 867 | 29 | 2 | 3 |
| 124 | 9311127 | 265 | 1038 | 31 | 2 | 3 |
| 125 | 9311128 | 238 | 1040 | 16 | 1 | 4 |
| 126 | 9311129 | 432 | 1389 | 52 | 5 | 3 |
| 127 | 9311130 | 220 | 951 | 17 | 5 | 2 |
| 128 | 9311131 | 205 | 923 | 19 | 3 | 1 |
| 129 | 9311132 | 346 | 1252 | 30 | 3 | 3 |
| 130 | 9311133 | 187 | 686 | 15 | 3 | 4 |
| 131 | 9311134 | 264 | 1225 | 28 | 1 | 3 |
| 132 | 9311135 | 220 | 828 | 19 | 0 | 4 |
| 133 | 9311136 | 292 | 1055 | 35 | 3 | 4 |
| 134 | 9311137 | 181 | 757 | 28 | 1 | 5 |
| 135 | 9311138 | 250 | 1076 | 28 | 5 | 5 |
| 136 | 9311139 | 336 | 1231 | 43 | 0 | 5 |
| 137 | 9311140 | 250 | 676 | 21 | 1 | 4 |
| 138 | 9311141 | 222 | 935 | 15 | 4 | 1 |
| 139 | 9311142 | 246 | 1104 | 30 | 3 | 4 |
| 140 | 9311143 | 272 | 1264 | 26 | 10 | 3 |
| 141 | 9311144 | 282 | 1194 | 28 | 6 | 2 |
| 142 | 9311145 | 312 | 1314 | 46 | 0 | 6 |
| 143 | 9311146 | 215 | 757 | 16 | 5 | 1 |
| 144 | 9311147 | 193 | 701 | 18 | 2 | 1 |
| 145 | 9311148 | 219 | 1094 | 28 | 3 | 2 |
| 146 | 9311149 | 257 | 1165 | 28 | 5 | 4 |
| 147 | 9311150 | 245 | 888 | 27 | 6 | 3 |
| 148 | 9311151 | 237 | 746 | 34 | 4 | 3 |
| 149 | 9311152 | 197 | 813 | 30 | 4 | 4 |
| 150 | 9311153 | 271 | 1330 | 40 | 3 | 4 |
| 151 | 9311154 | 187 | 807 | 17 | 1 | 2 |
| 152 | 9311155 | 307 | 1408 | 29 | 2 | 4 |
| 153 | 9311156 | 184 | 824 | 15 | 4 | 3 |
| 154 | 9311157 | 268 | 1467 | 39 | 4 | 3 |
| 155 | 9311158 | 238 | 1205 | 29 | 9 | 4 |
| 156 | 9311159 | 204 | 753 | 11 | 6 | 2 |
| 157 | 9311160 | 256 | 1082 | 14 | 5 | 5 |
| 158 | 9311161 | 235 | 999 | 21 | 7 | 1 |
| 159 | 9311162 | 195 | 775 | 20 | 2 | 3 |
| 160 | 9311163 | 262 | 1067 | 28 | 3 | 3 |
| 161 | 9311164 | 256 | 1016 | 25 | 10 | 3 |
| 162 | 9311165 | 197 | 799 | 12 | 7 | 4 |
| 163 | 9311166 | 223 | 1117 | 15 | 0 | 1 |
| 164 | 9311167 | 357 | 1696 | 39 | 4 | 3 |
| 165 | 9311168 | 229 | 977 | 21 | 5 | 4 |
| 166 | 9311169 | 228 | 1196 | 33 | 3 | 2 |
| 167 | 9311170 | 173 | 552 | 18 | 3 | 3 |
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
| 192 | 9311195 | 285 | 1184 | 27 | 5 | 4 |
| 193 | 9311196 | 278 | 1065 | 34 | 2 | 3 |
| 194 | 9311197 | 261 | 1251 | 17 | 2 | 3 |
| 195 | 9311198 | 326 | 1419 | 38 | 0 | 4 |
| 196 | 9311199 | 220 | 722 | 16 | 4 | 4 |
| 197 | 9311200 | 194 | 752 | 15 | 3 | 3 |
| 198 | 9311201 | 253 | 953 | 21 | 5 | 4 |
| 199 | 9311202 | 192 | 823 | 16 | 3 | 2 |
| 200 | 9311203 | 261 | 1273 | 24 | 0 | 3 |
| 201 | 9311204 | 282 | 1279 | 11 | 10 | 3 |
| 202 | 9311205 | 250 | 1135 | 29 | 4 | 1 |
| 203 | 9311206 | 193 | 691 | 5 | 2 | 3 |
| 204 | 9311207 | 228 | 989 | 15 | 2 | 5 |
| 205 | 9311208 | 279 | 1298 | 39 | 2 | 6 |
| 206 | 9311209 | 257 | 936 | 25 | 3 | 3 |
| 207 | 9311210 | 219 | 709 | 10 | 1 | 4 |
| 208 | 9311211 | 229 | 1096 | 23 | 4 | 4 |
| 209 | 9311212 | 299 | 1119 | 33 | 6 | 3 |
| 210 | 9311213 | 336 | 1492 | 24 | 5 | 3 |
| 211 | 9311214 | 207 | 1094 | 12 | 2 | 2 |
| 212 | 9311215 | 211 | 967 | 15 | 5 | 4 |
| 213 | 9311216 | 334 | 1142 | 36 | 2 | 4 |
| 214 | 9311217 | 289 | 1134 | 25 | 4 | 3 |
| 215 | 9311218 | 207 | 923 | 20 | 5 | 1 |
| 216 | 9311219 | 284 | 1283 | 30 | 2 | 4 |
| 217 | 9311220 | 300 | 1428 | 21 | 4 | 1 |
| 218 | 9311221 | 195 | 788 | 20 | 2 | 3 |
| 219 | 9311222 | 351 | 1683 | 49 | 5 | 3 |
| 220 | 9311223 | 278 | 1299 | 34 | 3 | 4 |
| 221 | 9311224 | 305 | 1227 | 33 | 2 | 5 |
| 222 | 9311225 | 277 | 1185 | 40 | 1 | 4 |
| 223 | 9311226 | 233 | 1128 | 28 | 2 | 3 |
| 224 | 9311227 | 422 | 1730 | 35 | 4 | 4 |
| 225 | 9311228 | 261 | 787 | 28 | 4 | 5 |
| 226 | 9311229 | 210 | 911 | 17 | 3 | 2 |
| 227 | 9311230 | 281 | 1149 | 28 | 1 | 4 |
| 228 | 9311231 | 234 | 938 | 23 | 0 | 3 |
| 229 | 9311232 | 231 | 990 | 20 | 1 | 4 |
| 230 | 9311233 | 293 | 1479 | 50 | 2 | 4 |
| 231 | 9311234 | 252 | 829 | 26 | 1 | 4 |
| 232 | 9311235 | 297 | 1422 | 39 | 1 | 4 |
| 233 | 9311236 | 250 | 1036 | 33 | 0 | 3 |
| 234 | 9311237 | 187 | 768 | 20 | 3 | 2 |
| 235 | 9311238 | 236 | 993 | 27 | 2 | 3 |
| 236 | 9311239 | 258 | 1028 | 22 | 8 | 2 |
| 237 | 9311240 | 276 | 1221 | 41 | 4 | 3 |
| 238 | 9311241 | 190 | 750 | 18 | 5 | 3 |
| 239 | 9311242 | 275 | 1028 | 24 | 6 | 3 |
| 240 | 9311243 | 317 | 1564 | 31 | 4 | 3 |
| 241 | 9311244 | 269 | 1209 | 28 | 4 | 4 |
| 242 | 9311245 | 273 | 1017 | 15 | 8 | 5 |
| 243 | 9311246 | 204 | 944 | 20 | 7 | 3 |
| 244 | 9311247 | 298 | 1285 | 39 | 1 | 4 |
| 245 | 9311248 | 248 | 953 | 19 | 4 | 4 |
| 246 | 9311249 | 283 | 1090 | 20 | 6 | 5 |
| 247 | 9311250 | 227 | 979 | 19 | 3 | 3 |
| 248 | 9311251 | 208 | 962 | 27 | 2 | 5 |
| 249 | 9311252 | 295 | 1232 | 24 | 5 | 5 |
| 250 | 9311253 | 278 | 1189 | 17 | 3 | 5 |
| 251 | 9311254 | 212 | 870 | 24 | 2 | 4 |
| 252 | 9311255 | 270 | 1111 | 32 | 6 | 3 |
| 253 | 9311256 | 212 | 1108 | 23 | 3 | 3 |
| 254 | 9311257 | 215 | 1067 | 25 | 9 | 2 |
| 255 | 9311258 | 276 | 1045 | 35 | 8 | 5 |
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
| 280 | 9311283 | 256 | 1185 | 24 | 9 | 4 |
| 281 | 9311284 | 236 | 904 | 21 | 1 | 2 |
| 282 | 9311285 | 267 | 1026 | 19 | 4 | 4 |
| 283 | 9311286 | 230 | 949 | 34 | 7 | 5 |
| 284 | 9311287 | 260 | 1230 | 25 | 4 | 4 |
| 285 | 9311288 | 231 | 845 | 16 | 2 | 3 |
| 286 | 9311289 | 184 | 668 | 10 | 3 | 3 |
| 287 | 9311290 | 328 | 1430 | 28 | 2 | 3 |
| 288 | 9311291 | 221 | 821 | 24 | 5 | 4 |
| 289 | 9311292 | 205 | 806 | 24 | 4 | 3 |
| 290 | 9311293 | 200 | 739 | 20 | 0 | 3 |
| 291 | 9311294 | 283 | 1185 | 38 | 7 | 2 |
| 292 | 9311295 | 210 | 818 | 10 | 4 | 4 |
| 293 | 9311296 | 279 | 1226 | 16 | 1 | 4 |
| 294 | 9311297 | 247 | 1087 | 27 | 0 | 3 |
| 295 | 9311298 | 289 | 1276 | 18 | 5 | 5 |
| 296 | 9311299 | 204 | 986 | 25 | 1 | 2 |
| 297 | 9311300 | 292 | 850 | 24 | 4 | 4 |
| 298 | 9311301 | 207 | 745 | 26 | 3 | 3 |
| 299 | 9311302 | 375 | 1131 | 19 | 5 | 6 |
| 300 | 9311303 | 257 | 974 | 19 | 2 | 4 |
| 301 | 9311304 | 340 | 1278 | 33 | 3 | 5 |
| 302 | 9311305 | 295 | 950 | 14 | 4 | 5 |
| 303 | 9311306 | 289 | 1402 | 17 | 3 | 3 |
| 304 | 9311307 | 230 | 808 | 17 | 3 | 4 |
| 305 | 9311308 | 285 | 1319 | 39 | 4 | 5 |
| 306 | 9311309 | 211 | 784 | 21 | 1 | 4 |
| 307 | 9311310 | 321 | 1272 | 37 | 3 | 4 |
| 308 | 9311311 | 191 | 918 | 14 | 1 | 1 |
| 309 | 9311312 | 187 | 790 | 16 | 2 | 2 |
| 310 | 9311313 | 290 | 1169 | 33 | 2 | 4 |
| 311 | 9311314 | 451 | 1502 | 30 | 1 | 4 |
| 312 | 9311315 | 243 | 968 | 36 | 1 | 5 |
| 313 | 9311316 | 344 | 1470 | 35 | 4 | 4 |
| 314 | 9311317 | 218 | 987 | 20 | 2 | 4 |
| 315 | 9311318 | 242 | 924 | 24 | 4 | 5 |
| 316 | 9311319 | 214 | 798 | 16 | 1 | 2 |
| 317 | 9311320 | 464 | 1630 | 48 | 3 | 7 |
| 318 | 9311321 | 187 | 710 | 17 | 5 | 3 |
| 319 | 9311322 | 262 | 960 | 23 | 1 | 5 |
| 320 | 9311323 | 335 | 1501 | 40 | 7 | 4 |
| 321 | 9311324 | 233 | 930 | 35 | 2 | 4 |
| 322 | 9311325 | 301 | 1352 | 37 | 3 | 4 |
| 323 | 9311326 | 326 | 1223 | 31 | 10 | 4 |
| 324 | 9311327 | 333 | 1544 | 40 | 3 | 4 |
| 325 | 9311328 | 225 | 958 | 24 | 2 | 3 |
| 326 | 9311329 | 250 | 1166 | 30 | 2 | 3 |
| 327 | 9311330 | 184 | 886 | 19 | 1 | 3 |
| 328 | 9311331 | 426 | 2065 | 60 | 8 | 3 |
| 329 | 9311332 | 243 | 1129 | 29 | 0 | 4 |
| 330 | 9311333 | 240 | 961 | 25 | 2 | 2 |
| 331 | 9311334 | 239 | 1177 | 18 | 3 | 1 |
| 332 | 9311335 | 173 | 825 | 14 | 3 | 1 |
| 333 | 9311336 | 266 | 1313 | 38 | 1 | 5 |
| 334 | 9311337 | 238 | 1085 | 33 | 4 | 4 |
| 335 | 9311338 | 204 | 886 | 16 | 3 | 2 |
| 336 | 9311339 | 178 | 696 | 13 | 4 | 2 |
| 337 | 9311340 | 168 | 671 | 4 | 3 | 0 |
| 338 | 9311341 | 204 | 721 | 12 | 8 | 3 |
| 339 | 9311342 | 175 | 713 | 20 | 1 | 1 |
| 340 | 9311343 | 342 | 1526 | 48 | 11 | 3 |
| 341 | 9311344 | 234 | 1143 | 24 | 3 | 5 |
| 342 | 9311345 | 301 | 1825 | 36 | 7 | 2 |
| 343 | 9311346 | 347 | 1636 | 46 | 5 | 4 |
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
| 368 | 9311371 | 175 | 712 | 14 | 4 | 2 |
| 369 | 9311372 | 152 | 424 | 9 | 1 | 3 |
| 370 | 9311373 | 219 | 836 | 17 | 2 | 3 |
| 371 | 9311374 | 223 | 937 | 37 | 4 | 2 |
| 372 | 9311375 | 220 | 940 | 22 | 13 | 3 |
| 373 | 9311376 | 287 | 1180 | 33 | 4 | 3 |
| 374 | 9311377 | 286 | 1104 | 34 | 0 | 3 |
| 375 | 9311378 | 247 | 989 | 27 | 1 | 3 |
| 376 | 9311379 | 240 | 915 | 27 | 5 | 3 |
| 377 | 9311380 | 326 | 1268 | 25 | 4 | 4 |
| 378 | 9311381 | 198 | 983 | 29 | 2 | 3 |
| 379 | 9311382 | 301 | 1117 | 36 | 4 | 3 |
| 380 | 9311383 | 284 | 1260 | 20 | 5 | 2 |
| 381 | 9311384 | 247 | 1025 | 24 | 1 | 3 |
| 382 | 9311385 | 294 | 1172 | 21 | 0 | 4 |
| 383 | 9311386 | 265 | 1000 | 30 | 2 | 5 |
| 384 | 9311387 | 278 | 1424 | 35 | 1 | 4 |
| 385 | 9311388 | 261 | 1175 | 30 | 3 | 3 |
| 386 | 9311389 | 394 | 1589 | 41 | 7 | 5 |
| 387 | 9311390 | 228 | 915 | 20 | 4 | 5 |
| 388 | 9311391 | 249 | 1087 | 10 | 1 | 6 |
| 389 | 9311392 | 214 | 842 | 21 | 1 | 3 |
| 390 | 9311393 | 220 | 863 | 15 | 3 | 5 |
| 391 | 9311394 | 266 | 1094 | 23 | 6 | 4 |
| 392 | 9311395 | 253 | 1041 | 27 | 1 | 4 |
| 393 | 9311396 | 256 | 1194 | 24 | 1 | 4 |
| 394 | 9311397 | 269 | 998 | 34 | 3 | 4 |
| 395 | 9311398 | 318 | 1387 | 39 | 2 | 1 |
| 396 | 9311399 | 193 | 810 | 16 | 3 | 1 |
| 397 | 9311400 | 209 | 679 | 16 | 2 | 3 |
| 398 | 9311401 | 302 | 1287 | 30 | 5 | 2 |
| 399 | 9311402 | 258 | 858 | 23 | 1 | 4 |
| 400 | 9311403 | 199 | 791 | 24 | 2 | 2 |
| 401 | 9311404 | 286 | 1124 | 42 | 4 | 4 |
| 402 | 9311405 | 265 | 852 | 27 | 3 | 5 |
| 403 | 9311406 | 207 | 855 | 23 | 0 | 3 |
| 404 | 9311407 | 255 | 805 | 25 | 6 | 4 |
| 405 | 9311408 | 259 | 923 | 25 | 3 | 4 |
| 406 | 9311409 | 500 | 1674 | 65 | 6 | 5 |
| 407 | 9311410 | 195 | 696 | 16 | 3 | 4 |
| 408 | 9311411 | 241 | 994 | 33 | 9 | 4 |
| 409 | 9311412 | 224 | 1065 | 28 | 2 | 1 |
| 410 | 9311413 | 200 | 793 | 18 | 4 | 1 |
| 411 | 9311414 | 233 | 945 | 29 | 6 | 2 |
| 412 | 9311415 | 249 | 1231 | 30 | 3 | 2 |
| 413 | 9311416 | 189 | 751 | 17 | 5 | 2 |
| 414 | 9311417 | 208 | 785 | 22 | 2 | 2 |
| 415 | 9311418 | 224 | 1047 | 20 | 2 | 0 |
| 416 | 9311419 | 250 | 1421 | 9 | 2 | 3 |
| 417 | 9311420 | 355 | 1942 | 54 | 3 | 4 |
| 418 | 9311421 | 240 | 1113 | 21 | 2 | 5 |
| 419 | 9311422 | 218 | 1132 | 25 | 6 | 2 |
| 420 | 9311423 | 250 | 1072 | 16 | 2 | 5 |
| 421 | 9311424 | 276 | 1185 | 26 | 12 | 2 |
| 422 | 9311425 | 350 | 1844 | 55 | 1 | 4 |
| 423 | 9311426 | 258 | 1282 | 20 | 1 | 3 |
| 424 | 9311427 | 245 | 1208 | 27 | 1 | 2 |
| 425 | 9311428 | 244 | 1087 | 27 | 3 | 3 |
| 426 | 9311429 | 330 | 1606 | 26 | 2 | 4 |
| 427 | 9311430 | 280 | 1184 | 36 | 6 | 4 |
| 428 | 9311431 | 174 | 782 | 21 | 1 | 1 |
| 429 | 9311432 | 236 | 1275 | 24 | 1 | 2 |
| 430 | 9311433 | 191 | 933 | 23 | 5 | 2 |
| 431 | 9311434 | 229 | 955 | 15 | 8 | 1 |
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
| 456 | 9311459 | 263 | 1134 | 23 | 5 | 4 |
| 457 | 9311460 | 223 | 818 | 14 | 7 | 3 |
| 458 | 9311461 | 212 | 818 | 21 | 5 | 4 |
| 459 | 9311462 | 189 | 628 | 10 | 1 | 3 |
| 460 | 9311463 | 296 | 1350 | 28 | 5 | 3 |
| 461 | 9311464 | 215 | 1070 | 22 | 1 | 2 |
| 462 | 9311465 | 334 | 1271 | 29 | 5 | 4 |
| 463 | 9311466 | 336 | 1561 | 32 | 4 | 2 |
| 464 | 9311467 | 230 | 856 | 20 | 8 | 4 |
| 465 | 9311468 | 248 | 939 | 38 | 4 | 3 |
| 466 | 9311469 | 223 | 955 | 14 | 5 | 3 |
| 467 | 9311470 | 319 | 1430 | 21 | 6 | 3 |
| 468 | 9311471 | 269 | 1157 | 15 | 4 | 4 |
| 469 | 9311472 | 237 | 920 | 18 | 2 | 2 |
| 470 | 9311473 | 197 | 758 | 8 | 3 | 4 |
| 471 | 9311474 | 271 | 1165 | 24 | 4 | 3 |
| 472 | 9311475 | 279 | 766 | 16 | 2 | 1 |
| 473 | 9311476 | 241 | 842 | 13 | 1 | 2 |
| 474 | 9311477 | 162 | 620 | 15 | 6 | 3 |
| 475 | 9311478 | 293 | 979 | 21 | 3 | 4 |
| 476 | 9311479 | 260 | 1148 | 26 | 3 | 4 |
| 477 | 9311480 | 225 | 1022 | 31 | 0 | 3 |
| 478 | 9311481 | 278 | 932 | 29 | 3 | 4 |
| 479 | 9311482 | 243 | 905 | 19 | 1 | 3 |
| 480 | 9311483 | 184 | 927 | 14 | 3 | 2 |
| 481 | 9311484 | 241 | 1017 | 24 | 2 | 5 |
| 482 | 9311485 | 221 | 1020 | 25 | 0 | 2 |
| 483 | 9311486 | 226 | 1073 | 21 | 7 | 2 |
| 484 | 9311487 | 221 | 746 | 26 | 1 | 4 |
| 485 | 9311488 | 316 | 1065 | 25 | 2 | 3 |
| 486 | 9311489 | 273 | 1193 | 27 | 3 | 4 |
| 487 | 9311490 | 215 | 796 | 22 | 3 | 3 |
| 488 | 9311491 | 295 | 1049 | 28 | 4 | 4 |
| 489 | 9311492 | 252 | 960 | 23 | 1 | 3 |
| 490 | 9311493 | 264 | 1014 | 27 | 1 | 4 |
| 491 | 9311494 | 257 | 1046 | 24 | 3 | 2 |
| 492 | 9311495 | 348 | 1504 | 33 | 2 | 4 |
| 493 | 9311496 | 310 | 1234 | 40 | 2 | 5 |
| 494 | 9311497 | 190 | 779 | 21 | 0 | 2 |
| 495 | 9311498 | 208 | 967 | 23 | 2 | 1 |
| 496 | 9311499 | 215 | 861 | 17 | 3 | 3 |
| 497 | 9311500 | 244 | 1165 | 27 | 5 | 3 |
| 498 | 9311501 | 284 | 1209 | 29 | 2 | 1 |
| 499 | 9311502 | 251 | 1134 | 28 | 6 | 2 |
| 500 | 9311503 | 215 | 1036 | 11 | 4 | 1 |
| 501 | 9311504 | 230 | 1076 | 23 | 4 | 3 |
| 502 | 9311505 | 220 | 974 | 30 | 8 | 5 |
| 503 | 9311506 | 275 | 1227 | 32 | 1 | 2 |
| 504 | 9311507 | 217 | 903 | 32 | 0 | 2 |
| 505 | 9311508 | 206 | 865 | 14 | 5 | 1 |
| 506 | 9311509 | 221 | 1012 | 14 | 4 | 2 |
| 507 | 9311510 | 244 | 1172 | 28 | 2 | 3 |
| 508 | 9311511 | 390 | 1796 | 36 | 0 | 4 |
| 509 | 9311512 | 264 | 1235 | 46 | 0 | 2 |
| 510 | 9311513 | 302 | 1226 | 26 | 0 | 6 |
| 511 | 9311514 | 283 | 910 | 18 | 1 | 3 |
| 512 | 9311515 | 197 | 970 | 20 | 2 | 1 |
| 513 | 9311516 | 259 | 1279 | 22 | 4 | 3 |
| 514 | 9311517 | 267 | 1297 | 21 | 4 | 4 |
| 515 | 9311518 | 219 | 1077 | 12 | 2 | 5 |
| 516 | 9311519 | 240 | 1027 | 31 | 5 | 4 |
| 517 | 9311520 | 255 | 1242 | 31 | 4 | 2 |
| 518 | 9311521 | 193 | 804 | 13 | 1 | 2 |
| 519 | 9311522 | 333 | 1424 | 45 | 3 | 5 |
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
| 544 | 9311547 | 225 | 964 | 20 | 2 | 3 |
| 545 | 9311548 | 240 | 1192 | 26 | 3 | 3 |
| 546 | 9311549 | 286 | 1331 | 34 | 8 | 3 |
| 547 | 9311550 | 222 | 946 | 19 | 4 | 2 |
| 548 | 9311551 | 203 | 530 | 16 | 1 | 3 |
| 549 | 9311552 | 217 | 908 | 23 | 2 | 2 |
| 550 | 9311553 | 238 | 1229 | 23 | 5 | 4 |
| 551 | 9311554 | 219 | 799 | 18 | 2 | 5 |
| 552 | 9311555 | 239 | 872 | 17 | 4 | 1 |
| 553 | 9311556 | 194 | 944 | 27 | 2 | 1 |
| 554 | 9311557 | 235 | 802 | 21 | 2 | 4 |
| 555 | 9311558 | 219 | 981 | 21 | 2 | 3 |
| 556 | 9311559 | 261 | 1188 | 27 | 5 | 2 |
| 557 | 9311560 | 255 | 1287 | 30 | 2 | 4 |
| 558 | 9311561 | 267 | 1182 | 21 | 1 | 3 |
| 559 | 9311562 | 243 | 968 | 21 | 0 | 3 |
| 560 | 9311563 | 258 | 971 | 24 | 1 | 5 |
| 561 | 9311564 | 223 | 716 | 21 | 2 | 3 |
| 562 | 9311565 | 269 | 1178 | 22 | 3 | 3 |
| 563 | 9311566 | 299 | 1041 | 25 | 3 | 3 |
| 564 | 9311567 | 338 | 1092 | 23 | 1 | 3 |
| 565 | 9311568 | 249 | 899 | 22 | 8 | 4 |
| 566 | 9311569 | 270 | 1262 | 18 | 4 | 5 |
| 567 | 9311570 | 255 | 930 | 24 | 3 | 4 |
| 568 | 9311571 | 288 | 1287 | 39 | 2 | 4 |
| 569 | 9311572 | 264 | 975 | 30 | 5 | 5 |
| 570 | 9311573 | 176 | 839 | 17 | 0 | 3 |
| 571 | 9311574 | 300 | 1089 | 34 | 2 | 5 |
| 572 | 9311575 | 255 | 1227 | 30 | 4 | 2 |
| 573 | 9311576 | 221 | 1041 | 20 | 1 | 2 |
| 574 | 9311577 | 260 | 1265 | 35 | 2 | 5 |
| 575 | 9311578 | 227 | 929 | 19 | 4 | 5 |
| 576 | 9311579 | 302 | 1075 | 35 | 1 | 4 |
| 577 | 9311580 | 300 | 1038 | 29 | 4 | 3 |
| 578 | 9311581 | 230 | 1085 | 31 | 1 | 2 |
| 579 | 9311582 | 208 | 770 | 25 | 0 | 2 |
| 580 | 9311583 | 273 | 1011 | 23 | 2 | 4 |
| 581 | 9311584 | 227 | 1060 | 22 | 2 | 1 |
| 582 | 9311585 | 243 | 1121 | 31 | 2 | 4 |
| 583 | 9311586 | 240 | 1056 | 29 | 0 | 5 |
| 584 | 9311587 | 248 | 1214 | 37 | 2 | 4 |
| 585 | 9311588 | 324 | 1145 | 34 | 7 | 4 |
| 586 | 9311589 | 249 | 1155 | 24 | 9 | 2 |
| 587 | 9311590 | 186 | 629 | 16 | 4 | 2 |
| 588 | 9311591 | 251 | 1305 | 39 | 3 | 4 |
| 589 | 9311592 | 208 | 891 | 23 | 3 | 3 |
| 590 | 9311593 | 220 | 1050 | 17 | 8 | 1 |
| 591 | 9311594 | 231 | 1127 | 27 | 3 | 1 |
| 592 | 9311595 | 222 | 924 | 16 | 9 | 3 |
| 593 | 9311596 | 310 | 1599 | 40 | 1 | 2 |
| 594 | 9311597 | 223 | 998 | 25 | 2 | 3 |
| 595 | 9311598 | 269 | 1218 | 29 | 6 | 4 |
| 596 | 9311599 | 266 | 1285 | 33 | 4 | 3 |
| 597 | 9311600 | 240 | 1019 | 29 | 6 | 2 |
| 598 | 9311601 | 197 | 785 | 16 | 5 | 4 |
| 599 | 9311602 | 228 | 998 | 19 | 3 | 3 |
| 600 | 9311603 | 254 | 1252 | 13 | 3 | 4 |
| 601 | 9311604 | 237 | 1196 | 29 | 4 | 3 |
| 602 | 9311605 | 233 | 1012 | 14 | 5 | 3 |
| 603 | 9311606 | 189 | 801 | 19 | 6 | 2 |
| 604 | 9311607 | 350 | 1701 | 33 | 3 | 4 |
| 605 | 9311608 | 235 | 1021 | 28 | 3 | 4 |
| 606 | 9311609 | 234 | 908 | 26 | 2 | 2 |
| 607 | 9311610 | 299 | 1509 | 37 | 6 | 2 |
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
| 632 | 9311635 | 261 | 1157 | 18 | 6 | 4 |
| 633 | 9311636 | 358 | 1718 | 37 | 5 | 4 |
| 634 | 9311637 | 229 | 887 | 25 | 3 | 4 |
| 635 | 9311638 | 222 | 1003 | 28 | 1 | 2 |
| 636 | 9311639 | 224 | 1072 | 23 | 6 | 3 |
| 637 | 9311640 | 248 | 1117 | 19 | 9 | 1 |
| 638 | 9311641 | 205 | 925 | 22 | 4 | 1 |
| 639 | 9311642 | 303 | 1027 | 24 | 3 | 4 |
| 640 | 9311643 | 241 | 981 | 11 | 4 | 3 |
| 641 | 9311644 | 285 | 1229 | 24 | 5 | 6 |
| 642 | 9311645 | 266 | 923 | 21 | 2 | 5 |
| 643 | 9311646 | 290 | 1198 | 22 | 2 | 4 |
| 644 | 9311647 | 235 | 952 | 21 | 5 | 2 |
| 645 | 9311648 | 278 | 1035 | 35 | 3 | 5 |
| 646 | 9311649 | 241 | 1097 | 28 | 5 | 4 |
| 647 | 9311650 | 180 | 591 | 11 | 7 | 2 |
| 648 | 9311651 | 227 | 1125 | 23 | 1 | 4 |
| 649 | 9311652 | 311 | 1211 | 31 | 2 | 3 |
| 650 | 9311653 | 385 | 1551 | 44 | 6 | 2 |
| 651 | 9311654 | 281 | 1163 | 34 | 9 | 2 |
| 652 | 9311655 | 207 | 826 | 18 | 5 | 3 |
| 653 | 9311656 | 234 | 934 | 31 | 0 | 4 |
| 654 | 9311657 | 279 | 1001 | 28 | 1 | 5 |
| 655 | 9311658 | 282 | 1463 | 26 | 2 | 4 |
| 656 | 9311659 | 206 | 1002 | 23 | 5 | 2 |
| 657 | 9311660 | 250 | 1164 | 28 | 4 | 3 |
| 658 | 9311661 | 178 | 644 | 16 | 0 | 4 |
| 659 | 9311662 | 254 | 1094 | 28 | 4 | 3 |
| 660 | 9311663 | 261 | 893 | 29 | 7 | 4 |
| 661 | 9311664 | 247 | 813 | 20 | 4 | 5 |
| 662 | 9311665 | 224 | 925 | 25 | 4 | 3 |
| 663 | 9311666 | 269 | 1292 | 31 | 3 | 5 |
| 664 | 9311667 | 206 | 951 | 22 | 5 | 3 |
| 665 | 9311668 | 333 | 1767 | 41 | 3 | 3 |
| 666 | 9311669 | 267 | 1104 | 28 | 2 | 5 |
| 667 | 9311670 | 224 | 972 | 23 | 1 | 3 |
| 668 | 9311671 | 202 | 765 | 18 | 3 | 3 |
| 669 | 9311672 | 214 | 711 | 20 | 2 | 4 |
| 670 | 9311673 | 240 | 723 | 21 | 3 | 3 |
| 671 | 9311674 | 254 | 1211 | 31 | 3 | 2 |
| 672 | 9311675 | 241 | 990 | 41 | 3 | 2 |
| 673 | 9311676 | 229 | 1151 | 36 | 4 | 3 |
| 674 | 9311677 | 334 | 1408 | 36 | 2 | 2 |
| 675 | 9311678 | 244 | 1132 | 30 | 1 | 2 |
| 676 | 9311679 | 183 | 638 | 13 | 6 | 1 |
| 677 | 9311680 | 228 | 1097 | 30 | 1 | 2 |
| 678 | 9311681 | 259 | 992 | 32 | 11 | 3 |
| 679 | 9311682 | 241 | 1183 | 26 | 1 | 0 |
| 680 | 9311683 | 281 | 1475 | 21 | 6 | 5 |
| 681 | 9311684 | 254 | 1101 | 33 | 7 | 4 |
| 682 | 9311685 | 262 | 1264 | 26 | 2 | 2 |
| 683 | 9311686 | 278 | 1327 | 29 | 1 | 3 |
| 684 | 9311687 | 176 | 799 | 20 | 5 | 3 |
| 685 | 9311688 | 276 | 1301 | 35 | 3 | 4 |
| 686 | 9311689 | 228 | 975 | 14 | 1 | 1 |
| 687 | 9311690 | 178 | 733 | 14 | 7 | 1 |
| 688 | 9311691 | 240 | 1180 | 40 | 4 | 4 |
| 689 | 9311692 | 253 | 1338 | 35 | 4 | 3 |
| 690 | 9311693 | 220 | 1082 | 20 | 1 | 1 |
| 691 | 9311694 | 242 | 1134 | 20 | 9 | 3 |
| 692 | 9311695 | 353 | 1705 | 33 | 1 | 6 |
| 693 | 9311696 | 222 | 915 | 20 | 5 | 3 |
| 694 | 9311697 | 164 | 606 | 10 | 3 | 1 |
| 695 | 9311698 | 346 | 1465 | 37 | 3 | 3 |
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
| 720 | 9311723 | 354 | 1487 | 40 | 8 | 4 |
| 721 | 9311724 | 196 | 826 | 18 | 3 | 2 |
| 722 | 9311725 | 282 | 925 | 9 | 2 | 6 |
| 723 | 9311726 | 244 | 1112 | 31 | 5 | 4 |
| 724 | 9311727 | 269 | 847 | 29 | 2 | 3 |
| 725 | 9311728 | 217 | 729 | 18 | 3 | 3 |
| 726 | 9311729 | 220 | 830 | 19 | 1 | 2 |
| 727 | 9311730 | 238 | 1055 | 13 | 16 | 3 |
| 728 | 9311731 | 250 | 1003 | 12 | 5 | 5 |
| 729 | 9311732 | 343 | 1616 | 45 | 0 | 3 |
| 730 | 9311733 | 228 | 882 | 17 | 4 | 2 |
| 731 | 9311734 | 290 | 1070 | 39 | 3 | 4 |
| 732 | 9311735 | 212 | 760 | 8 | 5 | 2 |
| 733 | 9311736 | 257 | 1148 | 21 | 3 | 6 |
| 734 | 9311737 | 242 | 882 | 24 | 3 | 5 |
| 735 | 9311738 | 209 | 848 | 23 | 3 | 3 |
| 736 | 9311739 | 229 | 714 | 18 | 1 | 3 |
| 737 | 9311740 | 263 | 1025 | 13 | 2 | 4 |
| 738 | 9311741 | 221 | 965 | 13 | 3 | 3 |
| 739 | 9311742 | 323 | 1409 | 25 | 3 | 6 |
| 740 | 9311743 | 278 | 1290 | 21 | 10 | 3 |
| 741 | 9311744 | 316 | 1292 | 37 | 3 | 4 |
| 742 | 9311745 | 301 | 1350 | 20 | 4 | 5 |
| 743 | 9311746 | 271 | 830 | 17 | 2 | 3 |
| 744 | 9311747 | 287 | 1233 | 29 | 2 | 3 |
| 745 | 9311748 | 202 | 762 | 18 | 0 | 2 |
| 746 | 9311749 | 232 | 1035 | 22 | 3 | 1 |
| 747 | 9311750 | 254 | 1141 | 28 | 2 | 3 |
| 748 | 9311751 | 275 | 1232 | 35 | 2 | 3 |
| 749 | 9311752 | 242 | 1349 | 30 | 2 | 3 |
| 750 | 9311753 | 185 | 829 | 25 | 2 | 2 |
| 751 | 9311754 | 197 | 549 | 17 | 3 | 4 |
| 752 | 9311755 | 256 | 885 | 28 | 1 | 2 |
| 753 | 9311756 | 345 | 1472 | 35 | 4 | 4 |
| 754 | 9311757 | 257 | 1226 | 27 | 3 | 3 |
| 755 | 9311758 | 256 | 1176 | 31 | 4 | 2 |
| 756 | 9311759 | 263 | 1081 | 28 | 1 | 4 |
| 757 | 9311760 | 270 | 1306 | 24 | 2 | 3 |
| 758 | 9311761 | 323 | 1204 | 45 | 1 | 3 |
| 759 | 9311762 | 210 | 952 | 17 | 3 | 2 |
| 760 | 9311763 | 200 | 831 | 22 | 4 | 2 |
| 761 | 9311764 | 269 | 1000 | 40 | 4 | 5 |
| 762 | 9311765 | 228 | 917 | 34 | 2 | 4 |
| 763 | 9311766 | 297 | 1378 | 44 | 4 | 5 |
| 764 | 9311767 | 179 | 928 | 24 | 4 | 2 |
| 765 | 9311768 | 171 | 686 | 24 | 5 | 1 |
| 766 | 9311769 | 278 | 1283 | 38 | 3 | 1 |
| 767 | 9311770 | 241 | 1092 | 24 | 5 | 3 |
| 768 | 9311771 | 268 | 1230 | 17 | 10 | 4 |
| 769 | 9311772 | 274 | 1390 | 21 | 6 | 1 |
| 770 | 9311773 | 187 | 696 | 4 | 5 | 2 |
| 771 | 9311774 | 290 | 1219 | 22 | 4 | 2 |
| 772 | 9311775 | 303 | 1262 | 32 | 2 | 3 |
| 773 | 9311776 | 304 | 1304 | 25 | 2 | 4 |
| 774 | 9311777 | 244 | 1264 | 19 | 4 | 4 |
| 775 | 9311778 | 219 | 933 | 19 | 4 | 2 |
| 776 | 9311779 | 245 | 1239 | 32 | 6 | 2 |
| 777 | 9311780 | 200 | 765 | 23 | 1 | 1 |
| 778 | 9311781 | 249 | 1139 | 22 | 2 | 5 |
| 779 | 9311782 | 230 | 913 | 15 | 3 | 5 |
| 780 | 9311783 | 239 | 1041 | 17 | 5 | 3 |
| 781 | 9311784 | 233 | 1177 | 32 | 5 | 3 |
| 782 | 9311785 | 243 | 1115 | 21 | 4 | 4 |
| 783 | 9311786 | 316 | 1339 | 36 | 5 | 4 |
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
| 808 | 9311811 | 291 | 1254 | 33 | 4 | 3 |
| 809 | 9311812 | 278 | 1135 | 28 | 2 | 4 |
| 810 | 9311813 | 259 | 938 | 25 | 8 | 2 |
| 811 | 9311814 | 240 | 1091 | 21 | 5 | 3 |
| 812 | 9311815 | 220 | 873 | 24 | 2 | 2 |
| 813 | 9311816 | 259 | 1063 | 26 | 3 | 2 |
| 814 | 9311817 | 314 | 1407 | 25 | 5 | 5 |
| 815 | 9311818 | 229 | 908 | 14 | 1 | 4 |
| 816 | 9311819 | 279 | 1398 | 29 | 3 | 2 |
| 817 | 9311820 | 350 | 1419 | 32 | 4 | 4 |
| 818 | 9311821 | 229 | 1196 | 29 | 3 | 3 |
| 819 | 9311822 | 252 | 922 | 31 | 5 | 4 |
| 820 | 9311823 | 272 | 1129 | 21 | 3 | 3 |
| 821 | 9311824 | 275 | 1100 | 18 | 0 | 4 |
| 822 | 9311825 | 236 | 1074 | 21 | 3 | 3 |
| 823 | 9311826 | 400 | 1895 | 30 | 2 | 6 |
| 824 | 9311827 | 286 | 1065 | 21 | 1 | 4 |
| 825 | 9311828 | 261 | 1144 | 20 | 2 | 3 |
| 826 | 9311829 | 250 | 1230 | 27 | 0 | 4 |
| 827 | 9311830 | 284 | 1346 | 36 | 7 | 3 |
| 828 | 9311831 | 267 | 1267 | 32 | 2 | 2 |
| 829 | 9311832 | 246 | 1155 | 22 | 3 | 2 |
| 830 | 9311833 | 217 | 924 | 13 | 3 | 3 |
| 831 | 9311834 | 214 | 943 | 24 | 1 | 3 |
| 832 | 9311835 | 229 | 804 | 30 | 1 | 4 |
| 833 | 9311836 | 265 | 907 | 28 | 0 | 4 |
| 834 | 9311837 | 225 | 942 | 21 | 2 | 3 |
| 835 | 9311838 | 222 | 928 | 21 | 2 | 4 |
| 836 | 9311839 | 238 | 1166 | 35 | 2 | 4 |
| 837 | 9311840 | 224 | 865 | 26 | 1 | 3 |
| 838 | 9311841 | 256 | 1005 | 30 | 0 | 5 |
| 839 | 9311842 | 210 | 786 | 24 | 2 | 3 |
| 840 | 9311843 | 271 | 1133 | 28 | 1 | 5 |
| 841 | 9311844 | 281 | 980 | 27 | 4 | 4 |
| 842 | 9311845 | 352 | 1642 | 45 | 6 | 2 |
| 843 | 9311846 | 272 | 1005 | 31 | 1 | 3 |
| 844 | 9311847 | 220 | 1021 | 27 | 3 | 2 |
| 845 | 9311848 | 213 | 1006 | 19 | 7 | 4 |
| 846 | 9311849 | 212 | 841 | 20 | 2 | 1 |
| 847 | 9311850 | 323 | 1357 | 44 | 4 | 3 |
| 848 | 9311851 | 212 | 922 | 33 | 5 | 3 |
| 849 | 9311852 | 191 | 836 | 28 | 7 | 2 |
| 850 | 9311853 | 275 | 962 | 26 | 1 | 2 |
| 851 | 9311854 | 203 | 880 | 22 | 6 | 2 |
| 852 | 9311855 | 243 | 1168 | 35 | 11 | 3 |
| 853 | 9311856 | 459 | 2424 | 52 | 10 | 3 |
| 854 | 9311857 | 209 | 1066 | 33 | 5 | 5 |
| 855 | 9311858 | 227 | 1143 | 22 | 4 | 3 |
| 856 | 9311859 | 269 | 944 | 25 | 2 | 4 |
| 857 | 9311860 | 223 | 1243 | 13 | 4 | 3 |
| 858 | 9311861 | 204 | 858 | 23 | 2 | 2 |
| 859 | 9311862 | 234 | 974 | 18 | 5 | 4 |
| 860 | 9311863 | 266 | 1142 | 22 | 4 | 2 |
| 861 | 9311864 | 250 | 1242 | 27 | 2 | 4 |
| 862 | 9311865 | 253 | 1281 | 16 | 1 | 4 |
| 863 | 9311866 | 153 | 576 | 9 | 2 | 2 |
| 864 | 9311867 | 241 | 966 | 24 | 15 | 3 |
| 865 | 9311868 | 253 | 1247 | 50 | 5 | 3 |
| 866 | 9311869 | 237 | 1183 | 22 | 5 | 4 |
| 867 | 9311870 | 269 | 1151 | 32 | 2 | 4 |
| 868 | 9311871 | 215 | 825 | 9 | 2 | 1 |
| 869 | 9311872 | 244 | 1235 | 26 | 2 | 2 |
| 870 | 9311873 | 274 | 1196 | 28 | 5 | 4 |
| 871 | 9311874 | 215 | 936 | 16 | 7 | 3 |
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
| 896 | 9311899 | 272 | 1295 | 21 | 3 | 1 |
| 897 | 9311900 | 266 | 1306 | 16 | 10 | 5 |
| 898 | 9311901 | 199 | 780 | 18 | 6 | 4 |
| 899 | 9311902 | 220 | 789 | 13 | 1 | 4 |
| 900 | 9311903 | 234 | 1187 | 26 | 1 | 3 |
| 901 | 9311904 | 217 | 869 | 27 | 5 | 5 |
| 902 | 9311905 | 261 | 1047 | 25 | 2 | 3 |
| 903 | 9311906 | 227 | 1059 | 20 | 5 | 4 |
| 904 | 9311907 | 405 | 1270 | 44 | 6 | 3 |
| 905 | 9311908 | 218 | 794 | 25 | 1 | 2 |
| 906 | 9311909 | 258 | 1129 | 15 | 4 | 3 |
| 907 | 9311910 | 268 | 953 | 16 | 5 | 4 |
| 908 | 9311911 | 248 | 1001 | 26 | 2 | 3 |
| 909 | 9311912 | 239 | 976 | 27 | 1 | 3 |
| 910 | 9311913 | 211 | 907 | 21 | 1 | 3 |
| 911 | 9311914 | 168 | 642 | 13 | 0 | 3 |
| 912 | 9311915 | 226 | 902 | 18 | 4 | 3 |
| 913 | 9311916 | 271 | 1197 | 21 | 1 | 3 |
| 914 | 9311917 | 365 | 1772 | 36 | 7 | 5 |
| 915 | 9311918 | 323 | 1294 | 56 | 6 | 3 |
| 916 | 9311919 | 500 | 2148 | 50 | 5 | 4 |
| 917 | 9311920 | 230 | 1029 | 33 | 3 | 4 |
| 918 | 9311921 | 230 | 1246 | 9 | 1 | 1 |
| 919 | 9311922 | 309 | 1602 | 21 | 0 | 4 |
| 920 | 9311923 | 453 | 2117 | 36 | 1 | 2 |
| 921 | 9311924 | 265 | 1043 | 23 | 0 | 4 |
| 922 | 9311925 | 210 | 704 | 17 | 0 | 3 |
| 923 | 9311926 | 293 | 895 | 32 | 1 | 3 |
| 924 | 9311927 | 248 | 857 | 26 | 2 | 4 |
| 925 | 9311928 | 197 | 739 | 14 | 1 | 2 |
| 926 | 9311929 | 207 | 755 | 19 | 2 | 2 |
| 927 | 9311930 | 364 | 1468 | 42 | 4 | 5 |
| 928 | 9311931 | 186 | 793 | 14 | 2 | 3 |
| 929 | 9311932 | 328 | 1291 | 34 | 1 | 2 |
| 930 | 9311933 | 311 | 1410 | 43 | 1 | 3 |
| 931 | 9311934 | 223 | 1053 | 31 | 0 | 4 |
| 932 | 9311935 | 220 | 983 | 26 | 4 | 4 |
| 933 | 9311936 | 213 | 985 | 26 | 0 | 2 |
| 934 | 9311937 | 240 | 835 | 26 | 2 | 5 |
| 935 | 9311938 | 237 | 1059 | 26 | 2 | 3 |
| 936 | 9311939 | 194 | 844 | 20 | 2 | 2 |
| 937 | 9311940 | 256 | 1258 | 39 | 5 | 3 |
| 938 | 9311941 | 235 | 1100 | 31 | 3 | 4 |
| 939 | 9311942 | 229 | 954 | 24 | 5 | 3 |
| 940 | 9311943 | 198 | 721 | 16 | 6 | 2 |
| 941 | 9311944 | 199 | 946 | 11 | 7 | 2 |
| 942 | 9311945 | 166 | 571 | 6 | 3 | 1 |
| 943 | 9311946 | 245 | 1162 | 27 | 3 | 3 |
| 944 | 9311947 | 329 | 1448 | 28 | 2 | 2 |
| 945 | 9311948 | 300 | 1258 | 25 | 2 | 2 |
| 946 | 9311949 | 267 | 1175 | 21 | 6 | 2 |
| 947 | 9311950 | 241 | 963 | 31 | 4 | 3 |
| 948 | 9311951 | 292 | 1204 | 19 | 3 | 5 |
| 949 | 9311952 | 248 | 1190 | 20 | 1 | 3 |
| 950 | 9311953 | 247 | 968 | 14 | 3 | 0 |
| 951 | 9311954 | 282 | 1282 | 40 | 3 | 3 |
| 952 | 9311955 | 196 | 741 | 17 | 8 | 2 |
| 953 | 9311956 | 300 | 1346 | 39 | 1 | 4 |
| 954 | 9311957 | 270 | 1385 | 37 | 2 | 3 |
| 955 | 9311958 | 242 | 1071 | 18 | 8 | 5 |
| 956 | 9311959 | 212 | 1002 | 24 | 3 | 4 |
| 957 | 9311960 | 273 | 1599 | 27 | 5 | 2 |
| 958 | 9311961 | 231 | 1023 | 25 | 4 | 2 |
| 959 | 9311962 | 317 | 1489 | 34 | 6 | 3 |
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
| 984 | 9311987 | 213 | 908 | 23 | 5 | 3 |
| 985 | 9311988 | 295 | 1148 | 35 | 2 | 4 |
| 986 | 9311989 | 408 | 2007 | 29 | 10 | 4 |
| 987 | 9311990 | 287 | 1216 | 39 | 4 | 5 |
| 988 | 9311991 | 230 | 920 | 16 | 4 | 3 |
| 989 | 9311992 | 201 | 768 | 21 | 2 | 2 |
| 990 | 9311993 | 204 | 938 | 12 | 4 | 3 |
| 991 | 9311994 | 197 | 597 | 20 | 6 | 5 |
| 992 | 9311995 | 236 | 894 | 25 | 9 | 3 |
| 993 | 9311996 | 300 | 1201 | 21 | 3 | 5 |
| 994 | 9311997 | 390 | 1469 | 13 | 3 | 4 |
| 995 | 9311998 | 313 | 1069 | 34 | 0 | 5 |
| 996 | 9311999 | 221 | 1029 | 23 | 1 | 1 |
| 997 | 9312000 | 323 | 1228 | 26 | 6 | 4 |
| 998 | 9312001 | 254 | 895 | 30 | 2 | 2 |
| 999 | 9312002 | 380 | 1349 | 38 | 4 | 4 |
| 1000 | 9312003 | 303 | 1440 | 31 | 1 | 5 |
| 1001 | 9312004 | 314 | 1235 | 29 | 4 | 5 |
| 1002 | 9312005 | 204 | 819 | 9 | 3 | 5 |
| 1003 | 9312006 | 198 | 705 | 23 | 3 | 4 |
| 1004 | 9312007 | 291 | 999 | 46 | 1 | 5 |
| 1005 | 9312008 | 249 | 1117 | 17 | 1 | 5 |
| 1006 | 9312009 | 270 | 1099 | 27 | 1 | 4 |
| 1007 | 9312010 | 251 | 1066 | 25 | 2 | 2 |
| 1008 | 9312011 | 206 | 911 | 25 | 6 | 2 |
| 1009 | 9312012 | 222 | 1001 | 33 | 5 | 3 |
| 1010 | 9312013 | 216 | 717 | 16 | 0 | 2 |
| 1011 | 9312014 | 500 | 2175 | 52 | 3 | 5 |
| 1012 | 9312015 | 309 | 952 | 37 | 6 | 6 |
| 1013 | 9312016 | 375 | 1784 | 33 | 6 | 4 |
| 1014 | 9312017 | 287 | 1055 | 33 | 1 | 4 |
| 1015 | 9312018 | 247 | 1049 | 28 | 3 | 4 |
| 1016 | 9312019 | 204 | 1028 | 31 | 4 | 3 |
| 1017 | 9312020 | 364 | 1513 | 43 | 1 | 5 |
| 1018 | 9312021 | 296 | 1088 | 37 | 4 | 3 |
| 1019 | 9312022 | 271 | 1034 | 40 | 5 | 4 |
| 1020 | 9312023 | 215 | 783 | 29 | 3 | 2 |
| 1021 | 9312024 | 241 | 988 | 24 | 8 | 2 |
| 1022 | 9312025 | 268 | 1047 | 24 | 5 | 4 |
| 1023 | 9312026 | 203 | 914 | 23 | 3 | 2 |
| 1024 | 9312027 | 302 | 1607 | 58 | 3 | 3 |
| 1025 | 9312028 | 210 | 788 | 23 | 4 | 2 |
| 1026 | 9312029 | 278 | 1536 | 32 | 1 | 3 |
| 1027 | 9312030 | 247 | 1121 | 25 | 5 | 2 |
| 1028 | 9312031 | 245 | 1078 | 27 | 3 | 2 |
| 1029 | 9312032 | 193 | 933 | 21 | 5 | 2 |
| 1030 | 9312033 | 227 | 811 | 20 | 9 | 5 |
| 1031 | 9312034 | 293 | 1231 | 32 | 3 | 1 |
| 1032 | 9312035 | 257 | 1100 | 20 | 2 | 5 |
| 1033 | 9312036 | 282 | 1087 | 25 | 6 | 4 |
| 1034 | 9312037 | 294 | 1432 | 38 | 6 | 4 |
| 1035 | 9312038 | 271 | 1270 | 30 | 1 | 3 |
| 1036 | 9312039 | 205 | 948 | 31 | 4 | 4 |
| 1037 | 9312040 | 227 | 926 | 22 | 2 | 2 |
| 1038 | 9312041 | 324 | 1621 | 36 | 7 | 4 |
| 1039 | 9312042 | 244 | 1109 | 24 | 4 | 3 |
| 1040 | 9312043 | 199 | 656 | 15 | 5 | 4 |
| 1041 | 9312044 | 265 | 1143 | 16 | 4 | 2 |
| 1042 | 9312045 | 183 | 748 | 19 | 3 | 2 |
| 1043 | 9312046 | 298 | 1287 | 30 | 4 | 6 |
| 1044 | 9312047 | 247 | 1048 | 35 | 4 | 5 |
| 1045 | 9312048 | 211 | 1098 | 24 | 3 | 3 |
| 1046 | 9312049 | 245 | 1134 | 20 | 2 | 4 |
| 1047 | 9312050 | 297 | 1099 | 33 | 8 | 5 |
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
| 1072 | 9312075 | 275 | 1318 | 34 | 1 | 4 |
| 1073 | 9312076 | 229 | 1118 | 23 | 2 | 3 |
| 1074 | 9312077 | 229 | 886 | 20 | 5 | 1 |
| 1075 | 9312078 | 262 | 1119 | 21 | 5 | 3 |
| 1076 | 9312079 | 298 | 1377 | 34 | 1 | 4 |
| 1077 | 9312080 | 220 | 851 | 15 | 6 | 4 |
| 1078 | 9312081 | 191 | 788 | 11 | 6 | 1 |
| 1079 | 9312082 | 209 | 776 | 20 | 4 | 4 |
| 1080 | 9312083 | 263 | 1152 | 19 | 3 | 4 |
| 1081 | 9312084 | 200 | 955 | 28 | 5 | 5 |
| 1082 | 9312085 | 292 | 1136 | 21 | 0 | 3 |
| 1083 | 9312086 | 199 | 836 | 17 | 1 | 3 |
| 1084 | 9312087 | 251 | 952 | 14 | 0 | 4 |
| 1085 | 9312088 | 209 | 719 | 23 | 1 | 5 |
| 1086 | 9312089 | 222 | 863 | 21 | 4 | 3 |
| 1087 | 9312090 | 204 | 1019 | 11 | 5 | 3 |
| 1088 | 9312091 | 344 | 1406 | 33 | 0 | 4 |
| 1089 | 9312092 | 268 | 1121 | 42 | 5 | 5 |
| 1090 | 9312093 | 293 | 955 | 26 | 4 | 3 |
| 1091 | 9312094 | 222 | 895 | 15 | 4 | 3 |
| 1092 | 9312095 | 280 | 1180 | 17 | 1 | 3 |
| 1093 | 9312096 | 212 | 887 | 9 | 4 | 1 |
| 1094 | 9312097 | 354 | 1810 | 38 | 7 | 3 |
| 1095 | 9312098 | 420 | 1505 | 41 | 2 | 4 |
| 1096 | 9312099 | 289 | 1376 | 37 | 3 | 3 |
| 1097 | 9312100 | 225 | 835 | 22 | 1 | 3 |
| 1098 | 9312101 | 227 | 860 | 23 | 2 | 5 |
| 1099 | 9312102 | 284 | 1096 | 30 | 2 | 4 |
| 1100 | 9312103 | 224 | 1027 | 23 | 3 | 4 |
| 1101 | 9312104 | 285 | 1369 | 27 | 2 | 2 |
| 1102 | 9312105 | 247 | 1026 | 20 | 3 | 4 |
| 1103 | 9312106 | 320 | 1094 | 26 | 5 | 2 |
| 1104 | 9312107 | 290 | 1362 | 31 | 0 | 3 |
| 1105 | 9312108 | 215 | 941 | 27 | 3 | 2 |
| 1106 | 9312109 | 164 | 557 | 12 | 0 | 4 |
| 1107 | 9312110 | 255 | 1236 | 25 | 8 | 2 |
| 1108 | 9312111 | 189 | 868 | 15 | 2 | 3 |
| 1109 | 9312112 | 224 | 993 | 22 | 4 | 2 |
| 1110 | 9312113 | 184 | 700 | 14 | 2 | 3 |
| 1111 | 9312114 | 257 | 901 | 21 | 6 | 3 |
| 1112 | 9312115 | 179 | 575 | 8 | 3 | 0 |
| 1113 | 9312116 | 170 | 561 | 8 | 3 | 1 |
| 1114 | 9312117 | 195 | 781 | 12 | 1 | 2 |
| 1115 | 9312118 | 165 | 558 | 9 | 3 | 1 |
| 1116 | 9312119 | 266 | 1220 | 30 | 6 | 2 |
| 1117 | 9312120 | 201 | 1019 | 16 | 1 | 0 |
| 1118 | 9312121 | 201 | 751 | 27 | 2 | 2 |
| 1119 | 9312122 | 214 | 870 | 17 | 2 | 3 |
| 1120 | 9312123 | 221 | 1104 | 20 | 4 | 4 |
| 1121 | 9312124 | 285 | 1290 | 17 | 3 | 3 |
| 1122 | 9312125 | 316 | 1414 | 38 | 2 | 3 |
| 1123 | 9312126 | 337 | 1843 | 29 | 2 | 3 |
| 1124 | 9312127 | 200 | 789 | 19 | 2 | 3 |
| 1125 | 9312128 | 432 | 2215 | 52 | 10 | 5 |
| 1126 | 9312129 | 271 | 1273 | 29 | 2 | 1 |
| 1127 | 9312130 | 242 | 1211 | 14 | 4 | 5 |
| 1128 | 9312131 | 260 | 1145 | 29 | 3 | 5 |
| 1129 | 9312132 | 410 | 1679 | 41 | 3 | 4 |
| 1130 | 9312133 | 208 | 1161 | 18 | 2 | 3 |
| 1131 | 9312134 | 208 | 773 | 18 | 4 | 3 |
| 1132 | 9312135 | 193 | 928 | 23 | 5 | 2 |
| 1133 | 9312136 | 267 | 1342 | 36 | 4 | 3 |
| 1134 | 9312137 | 283 | 1132 | 19 | 1 | 4 |
| 1135 | 9312138 | 229 | 1313 | 19 | 4 | 4 |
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
| 1160 | 9312163 | 198 | 784 | 13 | 1 | 2 |
| 1161 | 9312164 | 243 | 1014 | 24 | 1 | 4 |
| 1162 | 9312165 | 196 | 805 | 19 | 5 | 1 |
| 1163 | 9312166 | 242 | 926 | 34 | 3 | 2 |
| 1164 | 9312167 | 303 | 1239 | 33 | 3 | 4 |
| 1165 | 9312168 | 246 | 804 | 26 | 3 | 3 |
| 1166 | 9312169 | 232 | 982 | 23 | 7 | 4 |
| 1167 | 9312170 | 244 | 1250 | 28 | 2 | 2 |
| 1168 | 9312171 | 366 | 1453 | 37 | 4 | 5 |
| 1169 | 9312172 | 202 | 867 | 12 | 3 | 1 |
| 1170 | 9312173 | 253 | 1205 | 15 | 2 | 4 |
| 1171 | 9312174 | 269 | 1208 | 26 | 5 | 4 |
| 1172 | 9312175 | 222 | 869 | 21 | 5 | 3 |
| 1173 | 9312176 | 239 | 872 | 23 | 2 | 3 |
| 1174 | 9312177 | 216 | 884 | 26 | 5 | 4 |
| 1175 | 9312178 | 226 | 1011 | 18 | 2 | 4 |
| 1176 | 9312179 | 307 | 1270 | 37 | 4 | 4 |
| 1177 | 9312180 | 229 | 989 | 10 | 2 | 5 |
| 1178 | 9312181 | 246 | 988 | 14 | 5 | 4 |
| 1179 | 9312182 | 330 | 1374 | 28 | 3 | 6 |
| 1180 | 9312183 | 262 | 861 | 28 | 2 | 5 |
| 1181 | 9312184 | 277 | 1192 | 26 | 3 | 3 |
| 1182 | 9312185 | 266 | 988 | 33 | 1 | 5 |
| 1183 | 9312186 | 243 | 952 | 20 | 2 | 4 |
| 1184 | 9312187 | 274 | 1222 | 33 | 3 | 3 |
| 1185 | 9312188 | 237 | 1103 | 30 | 2 | 3 |
| 1186 | 9312189 | 250 | 929 | 32 | 3 | 3 |
| 1187 | 9312190 | 214 | 765 | 26 | 3 | 5 |
| 1188 | 9312191 | 284 | 1174 | 22 | 1 | 4 |
| 1189 | 9312192 | 297 | 1179 | 33 | 0 | 4 |
| 1190 | 9312193 | 186 | 845 | 22 | 0 | 5 |
| 1191 | 9312194 | 264 | 1102 | 19 | 1 | 2 |
| 1192 | 9312195 | 299 | 1530 | 41 | 1 | 3 |
| 1193 | 9312196 | 261 | 1026 | 23 | 1 | 4 |
| 1194 | 9312197 | 355 | 1317 | 34 | 6 | 4 |
| 1195 | 9312198 | 235 | 1260 | 19 | 2 | 3 |
| 1196 | 9312199 | 393 | 1463 | 43 | 1 | 5 |
| 1197 | 9312200 | 260 | 1055 | 30 | 1 | 5 |
| 1198 | 9312201 | 242 | 1251 | 38 | 5 | 2 |
| 1199 | 9312202 | 263 | 1102 | 32 | 2 | 3 |
| 1200 | 9312203 | 287 | 1189 | 44 | 7 | 4 |
| 1201 | 9312204 | 267 | 1194 | 33 | 5 | 3 |
| 1202 | 9312205 | 260 | 1263 | 42 | 2 | 4 |
| 1203 | 9312206 | 179 | 520 | 10 | 2 | 1 |
| 1204 | 9312207 | 269 | 1051 | 43 | 0 | 4 |
| 1205 | 9312208 | 256 | 991 | 26 | 3 | 3 |
| 1206 | 9312209 | 236 | 963 | 36 | 6 | 3 |
| 1207 | 9312210 | 216 | 1008 | 28 | 7 | 3 |
| 1208 | 9312211 | 253 | 1039 | 34 | 4 | 0 |
| 1209 | 9312212 | 215 | 971 | 25 | 5 | 1 |
| 1210 | 9312213 | 262 | 1350 | 32 | 6 | 2 |
| 1211 | 9312214 | 201 | 1043 | 10 | 4 | 1 |
| 1212 | 9312215 | 277 | 1187 | 26 | 4 | 3 |
| 1213 | 9312216 | 175 | 520 | 11 | 2 | 1 |
| 1214 | 9312217 | 212 | 946 | 23 | 5 | 3 |
| 1215 | 9312218 | 295 | 1589 | 30 | 2 | 3 |
| 1216 | 9312219 | 285 | 1265 | 43 | 3 | 3 |
| 1217 | 9312220 | 258 | 1059 | 30 | 2 | 2 |
| 1218 | 9312221 | 190 | 1014 | 18 | 1 | 0 |
| 1219 | 9312222 | 207 | 862 | 17 | 5 | 2 |
| 1220 | 9312223 | 254 | 1171 | 28 | 4 | 3 |
| 1221 | 9312224 | 223 | 980 | 18 | 6 | 2 |
| 1222 | 9312225 | 209 | 865 | 26 | 4 | 5 |
| 1223 | 9312226 | 323 | 1353 | 18 | 9 | 3 |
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
| 1248 | 9312251 | 208 | 733 | 15 | 4 | 4 |
| 1249 | 9312252 | 161 | 512 | 12 | 4 | 1 |
| 1250 | 9312253 | 255 | 817 | 26 | 3 | 2 |
| 1251 | 9312254 | 278 | 1326 | 34 | 8 | 3 |
| 1252 | 9312255 | 283 | 1139 | 19 | 10 | 5 |
| 1253 | 9312256 | 266 | 1019 | 22 | 5 | 1 |
| 1254 | 9312257 | 225 | 834 | 10 | 2 | 4 |
| 1255 | 9312258 | 224 | 863 | 23 | 4 | 2 |
| 1256 | 9312259 | 283 | 1466 | 30 | 2 | 5 |
| 1257 | 9312260 | 229 | 861 | 21 | 2 | 4 |
| 1258 | 9312261 | 251 | 889 | 16 | 6 | 3 |
| 1259 | 9312262 | 305 | 1094 | 37 | 3 | 4 |
| 1260 | 9312263 | 286 | 1108 | 31 | 5 | 5 |
| 1261 | 9312264 | 247 | 848 | 28 | 1 | 3 |
| 1262 | 9312265 | 278 | 1025 | 33 | 4 | 3 |
| 1263 | 9312266 | 231 | 817 | 11 | 1 | 5 |
| 1264 | 9312267 | 236 | 952 | 21 | 9 | 2 |
| 1265 | 9312268 | 357 | 1757 | 39 | 3 | 5 |
| 1266 | 9312269 | 232 | 840 | 16 | 0 | 4 |
| 1267 | 9312270 | 278 | 917 | 18 | 4 | 4 |
| 1268 | 9312271 | 211 | 725 | 14 | 3 | 4 |
| 1269 | 9312272 | 242 | 1180 | 22 | 2 | 5 |
| 1270 | 9312273 | 231 | 888 | 15 | 3 | 3 |
| 1271 | 9312274 | 251 | 870 | 18 | 2 | 4 |
| 1272 | 9312275 | 365 | 1627 | 35 | 1 | 5 |
| 1273 | 9312276 | 250 | 785 | 32 | 3 | 4 |
| 1274 | 9312277 | 279 | 1374 | 40 | 2 | 2 |
| 1275 | 9312278 | 255 | 1223 | 23 | 6 | 2 |
| 1276 | 9312279 | 199 | 793 | 20 | 4 | 3 |
| 1277 | 9312280 | 355 | 1594 | 47 | 1 | 4 |
| 1278 | 9312281 | 278 | 1318 | 39 | 5 | 5 |
| 1279 | 9312282 | 189 | 815 | 21 | 4 | 2 |
| 1280 | 9312283 | 251 | 903 | 25 | 1 | 3 |
| 1281 | 9312284 | 274 | 963 | 38 | 7 | 5 |
| 1282 | 9312285 | 299 | 926 | 39 | 5 | 6 |
| 1283 | 9312286 | 164 | 708 | 11 | 1 | 1 |
| 1284 | 9312287 | 238 | 816 | 28 | 5 | 4 |
| 1285 | 9312288 | 242 | 971 | 19 | 2 | 2 |
| 1286 | 9312289 | 307 | 1377 | 43 | 6 | 4 |
| 1287 | 9312290 | 236 | 1023 | 28 | 5 | 1 |
| 1288 | 9312291 | 204 | 759 | 24 | 5 | 3 |
| 1289 | 9312292 | 264 | 1481 | 36 | 4 | 4 |
| 1290 | 9312293 | 392 | 1708 | 60 | 5 | 5 |
| 1291 | 9312294 | 236 | 1021 | 18 | 3 | 3 |
| 1292 | 9312295 | 225 | 913 | 28 | 5 | 4 |
| 1293 | 9312296 | 236 | 903 | 22 | 5 | 2 |
| 1294 | 9312297 | 193 | 798 | 29 | 1 | 3 |
| 1295 | 9312298 | 247 | 1327 | 32 | 1 | 3 |
| 1296 | 9312299 | 205 | 869 | 21 | 5 | 4 |
| 1297 | 9312300 | 259 | 1173 | 42 | 9 | 3 |
| 1298 | 9312301 | 232 | 1244 | 29 | 2 | 1 |
| 1299 | 9312302 | 216 | 967 | 13 | 7 | 2 |
| 1300 | 9312303 | 184 | 676 | 15 | 4 | 2 |
| 1301 | 9312304 | 346 | 1657 | 26 | 5 | 4 |
| 1302 | 9312305 | 337 | 1638 | 34 | 6 | 3 |
| 1303 | 9312306 | 239 | 1158 | 19 | 4 | 4 |
| 1304 | 9312307 | 242 | 1098 | 32 | 8 | 3 |
| 1305 | 9312308 | 202 | 1006 | 29 | 3 | 2 |
| 1306 | 9312309 | 304 | 1408 | 25 | 6 | 4 |
| 1307 | 9312310 | 220 | 951 | 16 | 3 | 2 |
| 1308 | 9312311 | 289 | 1054 | 11 | 2 | 5 |
| 1309 | 9312312 | 379 | 1503 | 23 | 0 | 3 |
| 1310 | 9312313 | 266 | 1337 | 32 | 3 | 3 |
| 1311 | 9312314 | 311 | 1393 | 26 | 3 | 3 |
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
| 1336 | 9312339 | 233 | 1120 | 19 | 9 | 4 |
| 1337 | 9312340 | 282 | 1356 | 45 | 1 | 4 |
| 1338 | 9312341 | 211 | 1021 | 8 | 6 | 1 |
| 1339 | 9312342 | 343 | 1472 | 30 | 2 | 4 |
| 1340 | 9312343 | 279 | 981 | 22 | 2 | 4 |
| 1341 | 9312344 | 278 | 787 | 27 | 7 | 5 |
| 1342 | 9312345 | 268 | 1090 | 27 | 4 | 4 |
| 1343 | 9312346 | 286 | 1057 | 24 | 9 | 2 |
| 1344 | 9312347 | 207 | 668 | 12 | 7 | 5 |
| 1345 | 9312348 | 263 | 1164 | 24 | 3 | 3 |
| 1346 | 9312349 | 320 | 1534 | 37 | 2 | 2 |
| 1347 | 9312350 | 260 | 1004 | 27 | 1 | 4 |
| 1348 | 9312351 | 334 | 1714 | 54 | 4 | 3 |
| 1349 | 9312352 | 251 | 1259 | 27 | 1 | 1 |
| 1350 | 9312353 | 216 | 673 | 15 | 2 | 4 |
| 1351 | 9312354 | 433 | 1518 | 42 | 3 | 6 |
| 1352 | 9312355 | 270 | 975 | 28 | 1 | 3 |
| 1353 | 9312356 | 212 | 799 | 16 | 2 | 2 |
| 1354 | 9312357 | 171 | 493 | 15 | 2 | 3 |
| 1355 | 9312358 | 286 | 1128 | 27 | 3 | 5 |
| 1356 | 9312359 | 288 | 1254 | 32 | 2 | 3 |
| 1357 | 9312360 | 238 | 1159 | 16 | 0 | 3 |
| 1358 | 9312361 | 212 | 597 | 14 | 2 | 5 |
| 1359 | 9312362 | 302 | 960 | 10 | 1 | 6 |
| 1360 | 9312363 | 253 | 1207 | 20 | 1 | 1 |
| 1361 | 9312364 | 304 | 1048 | 28 | 1 | 4 |
| 1362 | 9312365 | 293 | 1295 | 37 | 1 | 4 |
| 1363 | 9312366 | 342 | 1415 | 29 | 4 | 3 |
| 1364 | 9312367 | 233 | 1110 | 28 | 3 | 4 |
| 1365 | 9312368 | 211 | 900 | 20 | 3 | 4 |
| 1366 | 9312369 | 254 | 823 | 28 | 4 | 5 |
| 1367 | 9312370 | 330 | 1598 | 28 | 2 | 4 |
| 1368 | 9312371 | 179 | 664 | 17 | 0 | 4 |
| 1369 | 9312372 | 216 | 1098 | 18 | 0 | 1 |
| 1370 | 9312373 | 234 | 1126 | 23 | 5 | 2 |
| 1371 | 9312374 | 323 | 1290 | 44 | 8 | 2 |
| 1372 | 9312375 | 276 | 1101 | 21 | 3 | 2 |
| 1373 | 9312376 | 249 | 1199 | 31 | 3 | 3 |
| 1374 | 9312377 | 354 | 1381 | 33 | 6 | 4 |
| 1375 | 9312378 | 241 | 1284 | 34 | 2 | 1 |
| 1376 | 9312379 | 240 | 914 | 30 | 2 | 5 |
| 1377 | 9312380 | 248 | 877 | 22 | 1 | 1 |
| 1378 | 9312381 | 210 | 832 | 22 | 3 | 2 |
| 1379 | 9312382 | 211 | 676 | 18 | 5 | 3 |
| 1380 | 9312383 | 238 | 1267 | 38 | 2 | 3 |
| 1381 | 9312384 | 417 | 1559 | 35 | 10 | 2 |
| 1382 | 9312385 | 236 | 1190 | 28 | 4 | 2 |
| 1383 | 9312386 | 283 | 1068 | 20 | 4 | 3 |
| 1384 | 9312387 | 212 | 770 | 31 | 4 | 5 |
| 1385 | 9312388 | 180 | 879 | 22 | 3 | 1 |
| 1386 | 9312389 | 293 | 1515 | 40 | 1 | 2 |
| 1387 | 9312390 | 215 | 992 | 28 | 3 | 4 |
| 1388 | 9312391 | 300 | 1578 | 34 | 3 | 4 |
| 1389 | 9312392 | 227 | 1212 | 22 | 1 | 1 |
| 1390 | 9312393 | 237 | 1071 | 23 | 4 | 4 |
| 1391 | 9312394 | 222 | 833 | 12 | 4 | 3 |
| 1392 | 9312395 | 290 | 1142 | 27 | 1 | 2 |
| 1393 | 9312396 | 197 | 767 | 22 | 2 | 2 |
| 1394 | 9312397 | 230 | 1058 | 20 | 10 | 4 |
| 1395 | 9312398 | 299 | 1326 | 29 | 2 | 4 |
| 1396 | 9312399 | 216 | 1267 | 26 | 4 | 2 |
| 1397 | 9312400 | 274 | 1162 | 24 | 9 | 4 |
| 1398 | 9312401 | 218 | 915 | 17 | 5 | 4 |
| 1399 | 9312402 | 191 | 757 | 20 | 8 | 3 |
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
| 1424 | 9312427 | 287 | 1629 | 24 | 7 | 4 |
| 1425 | 9312428 | 234 | 1144 | 12 | 5 | 4 |
| 1426 | 9312429 | 312 | 1351 | 32 | 9 | 3 |
| 1427 | 9312430 | 287 | 989 | 24 | 3 | 3 |
| 1428 | 9312431 | 273 | 1089 | 28 | 1 | 3 |
| 1429 | 9312432 | 266 | 927 | 25 | 6 | 4 |
| 1430 | 9312433 | 324 | 1014 | 36 | 2 | 6 |
| 1431 | 9312434 | 227 | 948 | 12 | 7 | 5 |
| 1432 | 9312435 | 211 | 971 | 23 | 4 | 3 |
| 1433 | 9312436 | 224 | 1135 | 15 | 3 | 4 |
| 1434 | 9312437 | 220 | 889 | 27 | 1 | 3 |
| 1435 | 9312438 | 255 | 1074 | 20 | 2 | 2 |
| 1436 | 9312439 | 240 | 807 | 28 | 1 | 5 |
| 1437 | 9312440 | 242 | 1221 | 30 | 1 | 2 |
| 1438 | 9312441 | 402 | 1796 | 40 | 2 | 1 |
| 1439 | 9312442 | 206 | 762 | 15 | 4 | 2 |
| 1440 | 9312443 | 255 | 1170 | 14 | 3 | 4 |
| 1441 | 9312444 | 257 | 998 | 22 | 1 | 2 |
| 1442 | 9312445 | 271 | 1000 | 27 | 0 | 6 |
| 1443 | 9312446 | 241 | 921 | 21 | 2 | 4 |
| 1444 | 9312447 | 210 | 914 | 16 | 5 | 3 |
| 1445 | 9312448 | 391 | 1625 | 36 | 2 | 5 |
| 1446 | 9312449 | 234 | 957 | 15 | 1 | 5 |
| 1447 | 9312450 | 200 | 719 | 15 | 3 | 3 |
| 1448 | 9312451 | 233 | 935 | 22 | 2 | 3 |
| 1449 | 9312452 | 258 | 1356 | 40 | 6 | 2 |
| 1450 | 9312453 | 234 | 864 | 28 | 3 | 3 |
| 1451 | 9312454 | 300 | 1390 | 39 | 2 | 6 |
| 1452 | 9312455 | 199 | 708 | 16 | 3 | 1 |
| 1453 | 9312456 | 331 | 1608 | 50 | 4 | 1 |
| 1454 | 9312457 | 229 | 858 | 15 | 2 | 2 |
| 1455 | 9312458 | 247 | 966 | 25 | 0 | 2 |
| 1456 | 9312459 | 245 | 1106 | 29 | 0 | 3 |
| 1457 | 9312460 | 167 | 653 | 20 | 3 | 3 |
| 1458 | 9312461 | 232 | 977 | 29 | 11 | 2 |
| 1459 | 9312462 | 207 | 797 | 16 | 2 | 2 |
| 1460 | 9312463 | 227 | 882 | 26 | 1 | 2 |
| 1461 | 9312464 | 172 | 643 | 15 | 3 | 3 |
| 1462 | 9312465 | 249 | 850 | 25 | 0 | 3 |
| 1463 | 9312466 | 239 | 1040 | 24 | 3 | 3 |
| 1464 | 9312467 | 230 | 1019 | 29 | 4 | 2 |
| 1465 | 9312468 | 199 | 863 | 16 | 1 | 2 |
| 1466 | 9312469 | 195 | 874 | 16 | 4 | 2 |
| 1467 | 9312470 | 197 | 672 | 29 | 4 | 2 |
| 1468 | 9312471 | 273 | 1230 | 42 | 1 | 4 |
| 1469 | 9312472 | 256 | 1329 | 37 | 6 | 3 |
| 1470 | 9312473 | 283 | 1328 | 34 | 6 | 3 |
| 1471 | 9312474 | 308 | 1379 | 32 | 4 | 4 |
| 1472 | 9312475 | 240 | 1038 | 15 | 4 | 3 |
| 1473 | 9312476 | 185 | 851 | 16 | 2 | 3 |
| 1474 | 9312477 | 211 | 850 | 25 | 4 | 4 |
| 1475 | 9312478 | 254 | 1156 | 21 | 3 | 3 |
| 1476 | 9312479 | 280 | 1155 | 36 | 3 | 5 |
| 1477 | 9312480 | 236 | 991 | 28 | 0 | 1 |
| 1478 | 9312481 | 283 | 1418 | 25 | 2 | 4 |
| 1479 | 9312482 | 230 | 1040 | 19 | 2 | 4 |
| 1480 | 9312483 | 285 | 1348 | 35 | 4 | 2 |
| 1481 | 9312484 | 218 | 979 | 19 | 6 | 3 |
| 1482 | 9312485 | 256 | 1224 | 19 | 3 | 3 |
| 1483 | 9312486 | 237 | 1096 | 27 | 7 | 3 |
| 1484 | 9312487 | 215 | 842 | 14 | 2 | 4 |
| 1485 | 9312488 | 247 | 1052 | 24 | 4 | 3 |
| 1486 | 9312489 | 302 | 1212 | 29 | 4 | 3 |
| 1487 | 9312490 | 215 | 706 | 21 | 2 | 4 |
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
| 1512 | 9312515 | 221 | 1137 | 26 | 4 | 2 |
| 1513 | 9312516 | 276 | 1259 | 37 | 3 | 3 |
| 1514 | 9312517 | 252 | 1182 | 21 | 5 | 2 |
| 1515 | 9312518 | 261 | 1201 | 34 | 0 | 2 |
| 1516 | 9312519 | 266 | 1045 | 17 | 2 | 4 |
| 1517 | 9312520 | 187 | 720 | 17 | 2 | 3 |
| 1518 | 9312521 | 364 | 1272 | 41 | 6 | 4 |
| 1519 | 9312522 | 280 | 1320 | 22 | 5 | 2 |
| 1520 | 9312523 | 286 | 1098 | 30 | 0 | 3 |
| 1521 | 9312524 | 257 | 946 | 20 | 2 | 4 |
| 1522 | 9312525 | 344 | 1436 | 30 | 4 | 5 |
| 1523 | 9312526 | 219 | 1070 | 20 | 4 | 1 |
| 1524 | 9312527 | 262 | 1325 | 17 | 7 | 4 |
| 1525 | 9312528 | 287 | 1089 | 25 | 5 | 4 |
| 1526 | 9312529 | 301 | 1386 | 41 | 8 | 1 |
| 1527 | 9312530 | 367 | 1121 | 32 | 2 | 4 |
| 1528 | 9312531 | 285 | 898 | 25 | 3 | 3 |
| 1529 | 9312532 | 201 | 862 | 18 | 4 | 5 |
| 1530 | 9312533 | 286 | 1131 | 37 | 3 | 3 |
| 1531 | 9312534 | 185 | 804 | 12 | 0 | 2 |
| 1532 | 9312535 | 262 | 1134 | 38 | 1 | 5 |
| 1533 | 9312536 | 295 | 1074 | 23 | 4 | 5 |
| 1534 | 9312537 | 257 | 1202 | 19 | 1 | 4 |
| 1535 | 9312538 | 217 | 934 | 30 | 0 | 3 |
| 1536 | 9312539 | 218 | 977 | 26 | 4 | 2 |
| 1537 | 9312540 | 195 | 771 | 31 | 5 | 4 |
| 1538 | 9312541 | 291 | 1366 | 40 | 5 | 4 |
| 1539 | 9312542 | 276 | 753 | 29 | 5 | 5 |
| 1540 | 9312543 | 236 | 983 | 27 | 1 | 3 |
| 1541 | 9312544 | 278 | 1095 | 19 | 0 | 4 |
| 1542 | 9312545 | 259 | 1148 | 38 | 4 | 4 |
| 1543 | 9312546 | 278 | 1076 | 27 | 2 | 3 |
| 1544 | 9312547 | 271 | 962 | 27 | 0 | 4 |
| 1545 | 9312548 | 175 | 671 | 10 | 1 | 3 |
| 1546 | 9312549 | 306 | 1510 | 36 | 1 | 1 |
| 1547 | 9312550 | 193 | 634 | 16 | 5 | 3 |
| 1548 | 9312551 | 260 | 1387 | 34 | 4 | 2 |
| 1549 | 9312552 | 249 | 946 | 22 | 2 | 1 |
| 1550 | 9312553 | 245 | 1038 | 27 | 4 | 4 |
| 1551 | 9312554 | 245 | 1007 | 26 | 1 | 4 |
| 1552 | 9312555 | 273 | 1162 | 30 | 3 | 2 |
| 1553 | 9312556 | 225 | 1074 | 19 | 5 | 2 |
| 1554 | 9312557 | 371 | 1572 | 47 | 8 | 2 |
| 1555 | 9312558 | 307 | 1224 | 39 | 6 | 3 |
| 1556 | 9312559 | 187 | 748 | 26 | 2 | 3 |
| 1557 | 9312560 | 258 | 1127 | 21 | 10 | 2 |
| 1558 | 9312561 | 340 | 1277 | 33 | 3 | 4 |
| 1559 | 9312562 | 196 | 803 | 25 | 5 | 3 |
| 1560 | 9312563 | 168 | 655 | 10 | 2 | 1 |
| 1561 | 9312564 | 314 | 1382 | 41 | 1 | 4 |
| 1562 | 9312565 | 286 | 676 | 9 | 7 | 1 |
| 1563 | 9312566 | 282 | 1323 | 28 | 10 | 5 |
| 1564 | 9312567 | 260 | 1239 | 26 | 0 | 4 |
| 1565 | 9312568 | 253 | 1344 | 32 | 3 | 2 |
| 1566 | 9312569 | 173 | 544 | 12 | 6 | 2 |
| 1567 | 9312570 | 270 | 1408 | 24 | 4 | 2 |
| 1568 | 9312571 | 239 | 1097 | 26 | 5 | 4 |
| 1569 | 9312572 | 218 | 1047 | 6 | 1 | 1 |
| 1570 | 9312573 | 323 | 1794 | 34 | 5 | 3 |
| 1571 | 9312574 | 258 | 1218 | 20 | 8 | 0 |
| 1572 | 9312575 | 283 | 1305 | 31 | 9 | 2 |
| 1573 | 9312576 | 273 | 1259 | 30 | 4 | 4 |
| 1574 | 9312577 | 247 | 1253 | 27 | 2 | 4 |
| 1575 | 9312578 | 197 | 845 | 19 | 3 | 3 |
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
| 1600 | 9312603 | 228 | 1189 | 19 | 10 | 4 |
| 1601 | 9312604 | 173 | 803 | 17 | 3 | 2 |
| 1602 | 9312605 | 272 | 969 | 36 | 4 | 4 |
| 1603 | 9312606 | 425 | 1562 | 45 | 7 | 6 |
| 1604 | 9312607 | 238 | 747 | 23 | 1 | 4 |
| 1605 | 9312608 | 269 | 1440 | 47 | 2 | 5 |
| 1606 | 9312609 | 261 | 1147 | 22 | 5 | 4 |
| 1607 | 9312610 | 172 | 535 | 10 | 2 | 1 |
| 1608 | 9312611 | 271 | 1135 | 29 | 5 | 4 |
| 1609 | 9312612 | 360 | 1838 | 19 | 3 | 1 |
| 1610 | 9312613 | 276 | 893 | 23 | 2 | 2 |
| 1611 | 9312614 | 252 | 935 | 18 | 3 | 2 |
| 1612 | 9312615 | 225 | 962 | 27 | 3 | 2 |
| 1613 | 9312616 | 245 | 938 | 31 | 5 | 3 |
| 1614 | 9312617 | 207 | 683 | 19 | 0 | 3 |
| 1615 | 9312618 | 318 | 1081 | 34 | 4 | 4 |
| 1616 | 9312619 | 287 | 1350 | 35 | 4 | 4 |
| 1617 | 9312620 | 272 | 1237 | 29 | 7 | 2 |
| 1618 | 9312621 | 240 | 968 | 23 | 0 | 4 |
| 1619 | 9312622 | 351 | 1616 | 41 | 2 | 3 |
| 1620 | 9312623 | 233 | 1036 | 26 | 2 | 2 |
| 1621 | 9312624 | 247 | 949 | 20 | 4 | 2 |
| 1622 | 9312625 | 189 | 889 | 10 | 2 | 3 |
| 1623 | 9312626 | 252 | 811 | 20 | 0 | 5 |
| 1624 | 9312627 | 215 | 937 | 31 | 3 | 3 |
| 1625 | 9312628 | 207 | 643 | 19 | 4 | 4 |
| 1626 | 9312629 | 418 | 2093 | 49 | 1 | 5 |
| 1627 | 9312630 | 352 | 1462 | 36 | 5 | 2 |
| 1628 | 9312631 | 390 | 1270 | 36 | 7 | 5 |
| 1629 | 9312632 | 229 | 1023 | 26 | 2 | 3 |
| 1630 | 9312633 | 307 | 1378 | 30 | 5 | 3 |
| 1631 | 9312634 | 298 | 1079 | 35 | 2 | 5 |
| 1632 | 9312635 | 297 | 1277 | 36 | 3 | 4 |
| 1633 | 9312636 | 227 | 948 | 28 | 1 | 4 |
| 1634 | 9312637 | 248 | 880 | 48 | 0 | 3 |
| 1635 | 9312638 | 268 | 1251 | 33 | 2 | 3 |
| 1636 | 9312639 | 500 | 1982 | 41 | 10 | 4 |
| 1637 | 9312640 | 211 | 719 | 24 | 1 | 3 |
| 1638 | 9312641 | 249 | 871 | 15 | 3 | 2 |
| 1639 | 9312642 | 169 | 632 | 12 | 0 | 3 |
| 1640 | 9312643 | 281 | 1070 | 30 | 5 | 3 |
| 1641 | 9312644 | 268 | 1134 | 26 | 6 | 3 |
| 1642 | 9312645 | 343 | 1482 | 42 | 1 | 4 |
| 1643 | 9312646 | 258 | 1097 | 27 | 2 | 3 |
| 1644 | 9312647 | 193 | 753 | 16 | 4 | 3 |
| 1645 | 9312648 | 286 | 1306 | 32 | 4 | 2 |
| 1646 | 9312649 | 178 | 617 | 11 | 4 | 2 |
| 1647 | 9312650 | 212 | 964 | 21 | 3 | 3 |
| 1648 | 9312651 | 285 | 1205 | 34 | 9 | 5 |
| 1649 | 9312652 | 169 | 625 | 6 | 2 | 1 |
| 1650 | 9312653 | 208 | 993 | 29 | 3 | 3 |
| 1651 | 9312654 | 232 | 903 | 27 | 4 | 3 |
| 1652 | 9312655 | 246 | 1100 | 30 | 1 | 4 |
| 1653 | 9312656 | 252 | 1196 | 25 | 1 | 4 |
| 1654 | 9312657 | 253 | 1027 | 20 | 3 | 2 |
| 1655 | 9312658 | 256 | 1052 | 29 | 1 | 4 |
| 1656 | 9312659 | 212 | 1148 | 15 | 1 | 1 |
| 1657 | 9312660 | 183 | 715 | 10 | 5 | 5 |
| 1658 | 9312661 | 276 | 1472 | 26 | 4 | 3 |
| 1659 | 9312662 | 281 | 1138 | 37 | 7 | 3 |
| 1660 | 9312663 | 206 | 1116 | 18 | 6 | 2 |
| 1661 | 9312664 | 218 | 1014 | 18 | 2 | 1 |
| 1662 | 9312665 | 298 | 1385 | 43 | 10 | 4 |
| 1663 | 9312666 | 280 | 1208 | 34 | 12 | 3 |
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
| 1688 | 9312691 | 290 | 865 | 34 | 1 | 4 |
| 1689 | 9312692 | 258 | 1082 | 20 | 2 | 5 |
| 1690 | 9312693 | 211 | 925 | 14 | 4 | 2 |
| 1691 | 9312694 | 224 | 966 | 11 | 2 | 4 |
| 1692 | 9312695 | 254 | 1012 | 29 | 4 | 3 |
| 1693 | 9312696 | 305 | 1268 | 15 | 1 | 2 |
| 1694 | 9312697 | 190 | 697 | 17 | 9 | 0 |
| 1695 | 9312698 | 255 | 688 | 28 | 3 | 4 |
| 1696 | 9312699 | 172 | 757 | 12 | 0 | 3 |
| 1697 | 9312700 | 235 | 1007 | 26 | 3 | 5 |
| 1698 | 9312701 | 262 | 1231 | 39 | 2 | 5 |
| 1699 | 9312702 | 271 | 1010 | 31 | 1 | 5 |
| 1700 | 9312703 | 239 | 927 | 23 | 3 | 4 |
| 1701 | 9312704 | 313 | 1205 | 35 | 3 | 4 |
| 1702 | 9312705 | 213 | 850 | 25 | 1 | 3 |
| 1703 | 9312706 | 271 | 1410 | 23 | 2 | 0 |
| 1704 | 9312707 | 247 | 866 | 23 | 1 | 3 |
| 1705 | 9312708 | 276 | 1225 | 28 | 1 | 4 |
| 1706 | 9312709 | 236 | 818 | 24 | 2 | 5 |
| 1707 | 9312710 | 244 | 892 | 26 | 3 | 3 |
| 1708 | 9312711 | 256 | 1214 | 15 | 1 | 4 |
| 1709 | 9312712 | 319 | 1510 | 47 | 1 | 3 |
| 1710 | 9312713 | 226 | 919 | 7 | 2 | 6 |
| 1711 | 9312714 | 267 | 984 | 18 | 4 | 5 |
| 1712 | 9312715 | 199 | 747 | 14 | 0 | 4 |
| 1713 | 9312716 | 211 | 1026 | 25 | 1 | 3 |
| 1714 | 9312717 | 215 | 947 | 20 | 0 | 1 |
| 1715 | 9312718 | 335 | 1506 | 42 | 0 | 4 |
| 1716 | 9312719 | 219 | 781 | 17 | 4 | 2 |
| 1717 | 9312720 | 249 | 1009 | 33 | 2 | 4 |
| 1718 | 9312721 | 254 | 1083 | 23 | 1 | 4 |
| 1719 | 9312722 | 199 | 876 | 19 | 2 | 2 |
| 1720 | 9312723 | 452 | 1817 | 39 | 0 | 3 |
| 1721 | 9312724 | 227 | 942 | 22 | 1 | 3 |
| 1722 | 9312725 | 272 | 832 | 25 | 3 | 5 |
| 1723 | 9312726 | 212 | 850 | 21 | 5 | 4 |
| 1724 | 9312727 | 288 | 1296 | 30 | 5 | 2 |
| 1725 | 9312728 | 242 | 1348 | 33 | 2 | 3 |
| 1726 | 9312729 | 226 | 946 | 23 | 1 | 1 |
| 1727 | 9312730 | 300 | 1121 | 34 | 6 | 3 |
| 1728 | 9312731 | 284 | 1234 | 33 | 3 | 3 |
| 1729 | 9312732 | 247 | 1278 | 28 | 3 | 4 |
| 1730 | 9312733 | 219 | 850 | 20 | 1 | 1 |
| 1731 | 9312734 | 347 | 1869 | 41 | 1 | 4 |
| 1732 | 9312735 | 213 | 678 | 20 | 5 | 3 |
| 1733 | 9312736 | 213 | 806 | 25 | 3 | 3 |
| 1734 | 9312737 | 302 | 1326 | 40 | 2 | 6 |
| 1735 | 9312738 | 216 | 940 | 28 | 2 | 3 |
| 1736 | 9312739 | 276 | 1225 | 10 | 6 | 1 |
| 1737 | 9312740 | 184 | 927 | 19 | 2 | 1 |
| 1738 | 9312741 | 211 | 837 | 19 | 0 | 3 |
| 1739 | 9312742 | 228 | 784 | 28 | 3 | 3 |
| 1740 | 9312743 | 239 | 1161 | 26 | 5 | 2 |
| 1741 | 9312744 | 259 | 1153 | 29 | 4 | 3 |
| 1742 | 9312745 | 232 | 1074 | 23 | 5 | 3 |
| 1743 | 9312746 | 175 | 689 | 12 | 7 | 2 |
| 1744 | 9312747 | 323 | 1195 | 28 | 2 | 3 |
| 1745 | 9312748 | 236 | 1134 | 19 | 5 | 3 |
| 1746 | 9312749 | 181 | 814 | 12 | 4 | 2 |
| 1747 | 9312750 | 243 | 1248 | 20 | 4 | 2 |
| 1748 | 9312751 | 264 | 1245 | 33 | 6 | 4 |
| 1749 | 9312752 | 175 | 558 | 12 | 0 | 5 |
| 1750 | 9312753 | 200 | 960 | 21 | 2 | 3 |
| 1751 | 9312754 | 295 | 1270 | 25 | 3 | 3 |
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
| 1776 | 9312779 | 325 | 1421 | 40 | 4 | 4 |
| 1777 | 9312780 | 212 | 709 | 19 | 1 | 5 |
| 1778 | 9312781 | 232 | 861 | 22 | 2 | 3 |
| 1779 | 9312782 | 235 | 988 | 19 | 6 | 3 |
| 1780 | 9312783 | 268 | 1020 | 30 | 4 | 3 |
| 1781 | 9312784 | 238 | 1056 | 23 | 4 | 4 |
| 1782 | 9312785 | 251 | 968 | 14 | 3 | 4 |
| 1783 | 9312786 | 211 | 821 | 25 | 1 | 4 |
| 1784 | 9312787 | 269 | 1052 | 23 | 0 | 2 |
| 1785 | 9312788 | 232 | 855 | 23 | 4 | 4 |
| 1786 | 9312789 | 264 | 1071 | 17 | 1 | 5 |
| 1787 | 9312790 | 243 | 1040 | 15 | 3 | 4 |
| 1788 | 9312791 | 277 | 1389 | 18 | 3 | 5 |
| 1789 | 9312792 | 235 | 928 | 19 | 1 | 1 |
| 1790 | 9312793 | 194 | 829 | 16 | 0 | 2 |
| 1791 | 9312794 | 347 | 1307 | 37 | 4 | 5 |
| 1792 | 9312795 | 264 | 1072 | 37 | 1 | 4 |
| 1793 | 9312796 | 376 | 1735 | 34 | 4 | 2 |
| 1794 | 9312797 | 269 | 1111 | 37 | 4 | 2 |
| 1795 | 9312798 | 435 | 1729 | 46 | 1 | 5 |
| 1796 | 9312799 | 266 | 919 | 21 | 0 | 2 |
| 1797 | 9312800 | 280 | 1109 | 32 | 2 | 4 |
| 1798 | 9312801 | 207 | 961 | 20 | 2 | 2 |
| 1799 | 9312802 | 252 | 1003 | 20 | 2 | 6 |
| 1800 | 9312803 | 213 | 1026 | 23 | 3 | 3 |
| 1801 | 9312804 | 277 | 1330 | 28 | 4 | 1 |
| 1802 | 9312805 | 280 | 954 | 27 | 0 | 3 |
| 1803 | 9312806 | 234 | 728 | 19 | 6 | 4 |
| 1804 | 9312807 | 252 | 1017 | 26 | 2 | 3 |
| 1805 | 9312808 | 222 | 898 | 21 | 0 | 4 |
| 1806 | 9312809 | 314 | 1418 | 45 | 5 | 4 |
| 1807 | 9312810 | 319 | 922 | 19 | 1 | 3 |
| 1808 | 9312811 | 231 | 904 | 29 | 2 | 5 |
| 1809 | 9312812 | 242 | 1014 | 25 | 2 | 5 |
| 1810 | 9312813 | 272 | 1221 | 23 | 0 | 3 |
| 1811 | 9312814 | 209 | 847 | 35 | 1 | 4 |
| 1812 | 9312815 | 295 | 1446 | 25 | 1 | 2 |
| 1813 | 9312816 | 282 | 1202 | 34 | 3 | 5 |
| 1814 | 9312817 | 204 | 794 | 19 | 3 | 2 |
| 1815 | 9312818 | 277 | 1401 | 38 | 12 | 1 |
| 1816 | 9312819 | 265 | 1108 | 29 | 8 | 5 |
| 1817 | 9312820 | 247 | 1049 | 31 | 5 | 3 |
| 1818 | 9312821 | 241 | 1190 | 34 | 6 | 3 |
| 1819 | 9312822 | 182 | 542 | 19 | 7 | 4 |
| 1820 | 9312823 | 204 | 974 | 34 | 1 | 3 |
| 1821 | 9312824 | 294 | 1450 | 40 | 1 | 5 |
| 1822 | 9312825 | 284 | 1258 | 33 | 3 | 2 |
| 1823 | 9312826 | 253 | 1038 | 27 | 3 | 2 |
| 1824 | 9312827 | 252 | 1237 | 25 | 9 | 1 |
| 1825 | 9312828 | 207 | 875 | 23 | 3 | 3 |
| 1826 | 9312829 | 347 | 1758 | 51 | 6 | 3 |
| 1827 | 9312830 | 192 | 831 | 20 | 4 | 1 |
| 1828 | 9312831 | 262 | 1366 | 31 | 0 | 3 |
| 1829 | 9312832 | 227 | 872 | 15 | 7 | 4 |
| 1830 | 9312833 | 372 | 1927 | 40 | 3 | 3 |
| 1831 | 9312834 | 273 | 1355 | 30 | 3 | 1 |
| 1832 | 9312835 | 227 | 840 | 23 | 5 | 5 |
| 1833 | 9312836 | 282 | 1253 | 28 | 4 | 4 |
| 1834 | 9312837 | 267 | 953 | 26 | 5 | 4 |
| 1835 | 9312838 | 238 | 1020 | 32 | 9 | 3 |
| 1836 | 9312839 | 289 | 1018 | 32 | 5 | 5 |
| 1837 | 9312840 | 332 | 1629 | 50 | 0 | 5 |
| 1838 | 9312841 | 221 | 985 | 27 | 2 | 5 |
| 1839 | 9312842 | 260 | 1040 | 28 | 4 | 3 |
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
| 1864 | 9312867 | 233 | 905 | 10 | 2 | 4 |
| 1865 | 9312868 | 346 | 1429 | 31 | 3 | 3 |
| 1866 | 9312869 | 247 | 1126 | 24 | 2 | 3 |
| 1867 | 9312870 | 316 | 1484 | 38 | 2 | 3 |
| 1868 | 9312871 | 235 | 924 | 12 | 3 | 4 |
| 1869 | 9312872 | 225 | 780 | 24 | 0 | 3 |
| 1870 | 9312873 | 181 | 821 | 19 | 7 | 3 |
| 1871 | 9312874 | 236 | 824 | 31 | 3 | 5 |
| 1872 | 9312875 | 458 | 2022 | 42 | 4 | 6 |
| 1873 | 9312876 | 211 | 668 | 22 | 2 | 2 |
| 1874 | 9312877 | 190 | 791 | 18 | 0 | 3 |
| 1875 | 9312878 | 218 | 959 | 18 | 1 | 3 |
| 1876 | 9312879 | 231 | 880 | 19 | 1 | 3 |
| 1877 | 9312880 | 267 | 1378 | 25 | 5 | 5 |
| 1878 | 9312881 | 240 | 835 | 19 | 3 | 3 |
| 1879 | 9312882 | 254 | 710 | 22 | 4 | 4 |
| 1880 | 9312883 | 217 | 849 | 20 | 1 | 3 |
| 1881 | 9312884 | 239 | 798 | 20 | 3 | 3 |
| 1882 | 9312885 | 250 | 1213 | 26 | 6 | 3 |
| 1883 | 9312886 | 265 | 950 | 20 | 2 | 3 |
| 1884 | 9312887 | 254 | 1042 | 15 | 2 | 4 |
| 1885 | 9312888 | 246 | 1009 | 28 | 3 | 4 |
| 1886 | 9312889 | 367 | 1900 | 26 | 0 | 3 |
| 1887 | 9312890 | 228 | 1040 | 39 | 2 | 4 |
| 1888 | 9312891 | 298 | 1010 | 23 | 3 | 3 |
| 1889 | 9312892 | 281 | 1252 | 27 | 2 | 3 |
| 1890 | 9312893 | 437 | 1466 | 58 | 3 | 5 |
| 1891 | 9312894 | 192 | 843 | 21 | 2 | 2 |
| 1892 | 9312895 | 279 | 1007 | 21 | 3 | 5 |
| 1893 | 9312896 | 237 | 761 | 20 | 2 | 4 |
| 1894 | 9312897 | 291 | 1041 | 26 | 0 | 2 |
| 1895 | 9312898 | 270 | 911 | 28 | 2 | 6 |
| 1896 | 9312899 | 262 | 875 | 23 | 4 | 4 |
| 1897 | 9312900 | 193 | 777 | 20 | 4 | 2 |
| 1898 | 9312901 | 239 | 941 | 28 | 3 | 3 |
| 1899 | 9312902 | 265 | 884 | 32 | 4 | 6 |
| 1900 | 9312903 | 205 | 891 | 22 | 1 | 3 |
| 1901 | 9312904 | 258 | 1054 | 29 | 0 | 2 |
| 1902 | 9312905 | 258 | 1305 | 37 | 2 | 3 |
| 1903 | 9312906 | 203 | 735 | 21 | 1 | 4 |
| 1904 | 9312907 | 191 | 741 | 14 | 0 | 4 |
| 1905 | 9312908 | 330 | 1423 | 57 | 4 | 4 |
| 1906 | 9312909 | 211 | 794 | 22 | 4 | 4 |
| 1907 | 9312910 | 214 | 971 | 18 | 0 | 4 |
| 1908 | 9312911 | 226 | 1060 | 27 | 4 | 3 |
| 1909 | 9312912 | 258 | 1086 | 33 | 3 | 4 |
| 1910 | 9312913 | 206 | 1023 | 26 | 4 | 4 |
| 1911 | 9312914 | 282 | 1400 | 41 | 6 | 2 |
| 1912 | 9312915 | 211 | 844 | 21 | 1 | 3 |
| 1913 | 9312916 | 221 | 1245 | 29 | 7 | 2 |
| 1914 | 9312917 | 181 | 661 | 16 | 5 | 2 |
| 1915 | 9312918 | 199 | 936 | 19 | 4 | 3 |
| 1916 | 9312919 | 218 | 1146 | 12 | 6 | 4 |
| 1917 | 9312920 | 237 | 1095 | 30 | 6 | 2 |
| 1918 | 9312921 | 261 | 1449 | 24 | 2 | 3 |
| 1919 | 9312922 | 272 | 1403 | 25 | 4 | 3 |
| 1920 | 9312923 | 236 | 967 | 27 | 3 | 2 |
| 1921 | 9312924 | 390 | 2002 | 27 | 5 | 3 |
| 1922 | 9312925 | 255 | 868 | 23 | 13 | 3 |
| 1923 | 9312926 | 225 | 1135 | 19 | 4 | 3 |
| 1924 | 9312927 | 353 | 1413 | 50 | 6 | 4 |
| 1925 | 9312928 | 262 | 1095 | 31 | 1 | 2 |
| 1926 | 9312929 | 267 | 1061 | 46 | 0 | 5 |
| 1927 | 9312930 | 263 | 984 | 25 | 4 | 4 |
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
| 1952 | 9312955 | 272 | 1080 | 40 | 4 | 3 |
| 1953 | 9312956 | 192 | 790 | 12 | 0 | 1 |
| 1954 | 9312957 | 265 | 895 | 22 | 5 | 3 |
| 1955 | 9312958 | 216 | 750 | 29 | 3 | 4 |
| 1956 | 9312959 | 308 | 1320 | 34 | 4 | 5 |
| 1957 | 9312960 | 253 | 643 | 30 | 0 | 6 |
| 1958 | 9312961 | 221 | 903 | 14 | 2 | 6 |
| 1959 | 9312962 | 227 | 977 | 24 | 4 | 3 |
| 1960 | 9312963 | 197 | 816 | 20 | 1 | 3 |
| 1961 | 9312964 | 296 | 1038 | 43 | 4 | 5 |
| 1962 | 9312965 | 285 | 882 | 23 | 4 | 4 |
| 1963 | 9312966 | 216 | 542 | 19 | 0 | 4 |
| 1964 | 9312967 | 308 | 1448 | 31 | 1 | 3 |
| 1965 | 9312968 | 362 | 1275 | 33 | 0 | 5 |
| 1966 | 9312969 | 242 | 875 | 24 | 3 | 4 |
| 1967 | 9312970 | 359 | 1486 | 41 | 3 | 4 |
| 1968 | 9312971 | 211 | 695 | 10 | 3 | 3 |
| 1969 | 9312972 | 288 | 1141 | 7 | 0 | 4 |
| 1970 | 9312973 | 302 | 1098 | 32 | 3 | 4 |
| 1971 | 9312974 | 312 | 1323 | 44 | 0 | 5 |
| 1972 | 9312975 | 260 | 1287 | 32 | 2 | 4 |
| 1973 | 9312976 | 294 | 1245 | 32 | 1 | 4 |
| 1974 | 9312977 | 204 | 858 | 4 | 3 | 3 |
| 1975 | 9312978 | 308 | 925 | 27 | 6 | 4 |
| 1976 | 9312979 | 263 | 1357 | 33 | 0 | 4 |
| 1977 | 9312980 | 227 | 838 | 17 | 3 | 2 |
| 1978 | 9312981 | 404 | 1263 | 33 | 5 | 5 |
| 1979 | 9312982 | 242 | 981 | 29 | 1 | 4 |
| 1980 | 9312983 | 282 | 1235 | 41 | 0 | 5 |
| 1981 | 9312984 | 282 | 1209 | 38 | 0 | 5 |
| 1982 | 9312985 | 276 | 1184 | 33 | 0 | 4 |
| 1983 | 9312986 | 267 | 1148 | 26 | 2 | 1 |
| 1984 | 9312987 | 246 | 663 | 19 | 0 | 4 |
| 1985 | 9312988 | 250 | 941 | 27 | 5 | 2 |
| 1986 | 9312989 | 353 | 1271 | 27 | 3 | 4 |
| 1987 | 9312990 | 310 | 1246 | 25 | 1 | 4 |
| 1988 | 9312991 | 246 | 1063 | 19 | 4 | 1 |
| 1989 | 9312992 | 260 | 822 | 29 | 2 | 4 |
| 1990 | 9312993 | 388 | 1424 | 43 | 1 | 5 |
| 1991 | 9312994 | 255 | 862 | 21 | 2 | 3 |
| 1992 | 9312995 | 297 | 1409 | 33 | 6 | 3 |
| 1993 | 9312996 | 209 | 894 | 22 | 4 | 2 |
| 1994 | 9312997 | 189 | 820 | 18 | 3 | 2 |
| 1995 | 9312998 | 264 | 1201 | 37 | 3 | 3 |
| 1996 | 9312999 | 238 | 793 | 24 | 4 | 3 |
| 1997 | 9313000 | 267 | 1195 | 30 | 6 | 3 |
| 1998 | 9313001 | 205 | 811 | 13 | 0 | 1 |
| 1999 | 9313002 | 237 | 1010 | 25 | 3 | 1 |
| 2000 | 9313003 | 258 | 1238 | 24 | 3 | 4 |
| 2001 | 9313004 | 312 | 1716 | 38 | 7 | 3 |
| 2002 | 9313005 | 217 | 738 | 25 | 4 | 3 |
| 2003 | 9313006 | 226 | 1027 | 33 | 4 | 3 |
| 2004 | 9313007 | 232 | 909 | 24 | 3 | 2 |
| 2005 | 9313008 | 340 | 1642 | 23 | 0 | 4 |
| 2006 | 9313009 | 200 | 715 | 15 | 1 | 2 |
| 2007 | 9313010 | 322 | 1481 | 33 | 6 | 3 |
| 2008 | 9313011 | 291 | 1383 | 33 | 7 | 4 |
| 2009 | 9313012 | 246 | 1122 | 24 | 6 | 5 |
| 2010 | 9313013 | 247 | 1297 | 23 | 4 | 3 |
| 2011 | 9313014 | 242 | 1157 | 39 | 2 | 4 |
| 2012 | 9313015 | 288 | 1199 | 27 | 5 | 3 |
| 2013 | 9313016 | 252 | 1098 | 26 | 2 | 4 |
| 2014 | 9313017 | 500 | 2202 | 71 | 7 | 5 |
| 2015 | 9313018 | 214 | 861 | 27 | 7 | 4 |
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
| 2040 | 9313043 | 247 | 1208 | 18 | 3 | 5 |
| 2041 | 9313044 | 260 | 1133 | 21 | 1 | 4 |
| 2042 | 9313045 | 344 | 1387 | 35 | 1 | 4 |
| 2043 | 9313046 | 212 | 656 | 28 | 5 | 4 |
| 2044 | 9313047 | 247 | 1101 | 22 | 9 | 4 |
| 2045 | 9313048 | 271 | 1157 | 28 | 7 | 2 |
| 2046 | 9313049 | 264 | 981 | 33 | 3 | 5 |
| 2047 | 9313050 | 208 | 975 | 20 | 3 | 1 |
| 2048 | 9313051 | 260 | 803 | 20 | 3 | 3 |
| 2049 | 9313052 | 236 | 886 | 14 | 0 | 4 |
| 2050 | 9313053 | 258 | 1273 | 18 | 7 | 4 |
| 2051 | 9313054 | 184 | 841 | 12 | 7 | 2 |
| 2052 | 9313055 | 238 | 943 | 15 | 4 | 2 |
| 2053 | 9313056 | 220 | 783 | 15 | 2 | 3 |
| 2054 | 9313057 | 251 | 959 | 23 | 1 | 3 |
| 2055 | 9313058 | 204 | 799 | 21 | 0 | 4 |
| 2056 | 9313059 | 199 | 922 | 25 | 5 | 3 |
| 2057 | 9313060 | 232 | 883 | 13 | 2 | 5 |
| 2058 | 9313061 | 310 | 1501 | 29 | 4 | 2 |
| 2059 | 9313062 | 266 | 945 | 33 | 6 | 4 |
| 2060 | 9313063 | 264 | 1287 | 26 | 5 | 3 |
| 2061 | 9313064 | 217 | 810 | 12 | 1 | 2 |
| 2062 | 9313065 | 274 | 931 | 25 | 5 | 6 |
| 2063 | 9313066 | 316 | 1363 | 17 | 1 | 5 |
| 2064 | 9313067 | 316 | 1170 | 19 | 3 | 1 |
| 2065 | 9313068 | 222 | 856 | 22 | 3 | 4 |
| 2066 | 9313069 | 175 | 701 | 12 | 5 | 2 |
| 2067 | 9313070 | 298 | 958 | 31 | 2 | 5 |
| 2068 | 9313071 | 255 | 1078 | 23 | 1 | 2 |
| 2069 | 9313072 | 178 | 774 | 20 | 2 | 3 |
| 2070 | 9313073 | 217 | 1131 | 35 | 1 | 4 |
| 2071 | 9313074 | 254 | 1047 | 32 | 3 | 4 |
| 2072 | 9313075 | 338 | 1279 | 30 | 2 | 2 |
| 2073 | 9313076 | 236 | 1001 | 25 | 3 | 1 |
| 2074 | 9313077 | 199 | 705 | 17 | 4 | 1 |
| 2075 | 9313078 | 223 | 1015 | 22 | 1 | 2 |
| 2076 | 9313079 | 338 | 1431 | 36 | 0 | 3 |
| 2077 | 9313080 | 262 | 808 | 19 | 1 | 4 |
| 2078 | 9313081 | 242 | 1064 | 30 | 4 | 4 |
| 2079 | 9313082 | 219 | 930 | 26 | 6 | 3 |
| 2080 | 9313083 | 193 | 783 | 21 | 12 | 3 |
| 2081 | 9313084 | 260 | 1194 | 27 | 3 | 1 |
| 2082 | 9313085 | 177 | 592 | 9 | 3 | 1 |
| 2083 | 9313086 | 229 | 1198 | 23 | 2 | 2 |
| 2084 | 9313087 | 237 | 1199 | 30 | 2 | 3 |
| 2085 | 9313088 | 224 | 892 | 28 | 6 | 4 |
| 2086 | 9313089 | 253 | 1000 | 31 | 5 | 4 |
| 2087 | 9313090 | 232 | 914 | 27 | 2 | 2 |
| 2088 | 9313091 | 295 | 1165 | 29 | 5 | 3 |
| 2089 | 9313092 | 264 | 1398 | 44 | 2 | 2 |
| 2090 | 9313093 | 250 | 1130 | 34 | 0 | 4 |
| 2091 | 9313094 | 185 | 692 | 8 | 0 | 3 |
| 2092 | 9313095 | 292 | 1512 | 23 | 3 | 3 |
| 2093 | 9313096 | 240 | 822 | 10 | 3 | 2 |
| 2094 | 9313097 | 209 | 780 | 21 | 7 | 1 |
| 2095 | 9313098 | 327 | 1418 | 25 | 3 | 2 |
| 2096 | 9313099 | 250 | 1085 | 24 | 2 | 3 |
| 2097 | 9313100 | 356 | 1872 | 35 | 4 | 5 |
| 2098 | 9313101 | 199 | 863 | 17 | 5 | 2 |
| 2099 | 9313102 | 222 | 940 | 20 | 2 | 4 |
| 2100 | 9313103 | 280 | 1490 | 14 | 8 | 2 |
| 2101 | 9313104 | 196 | 954 | 16 | 1 | 4 |
| 2102 | 9313105 | 381 | 1730 | 26 | 9 | 6 |
| 2103 | 9313106 | 297 | 1212 | 25 | 2 | 3 |
| 2104 | 9313107 | 215 | 772 | 23 | 2 | 4 |
| 2105 | 9313108 | 284 | 1347 | 39 | 0 | 4 |
| 2106 | 9313109 | 232 | 959 | 16 | 2 | 2 |
| 2107 | 9313110 | 225 | 974 | 23 | 7 | 3 |
| 2108 | 9313111 | 207 | 654 | 19 | 2 | 3 |
| 2109 | 9313112 | 196 | 766 | 13 | 4 | 4 |
| 2110 | 9313113 | 267 | 1075 | 29 | 10 | 4 |
| 2111 | 9313114 | 209 | 636 | 10 | 0 | 2 |

## Throughput

- Turns simulated: 540344 (first play of each game)
- Aggregate: 299.0 turns/s over 1807.4s wall
- Per game thread: 37.5 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
