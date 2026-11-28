# Simulation: census-nile175-heldout (2026-11-28)

2112 games, first seed 9411003, brain `scripted`, turn limit off, safety cap 1200, 8 threads, started 2026-11-28T20:59:46Z. Wall time 1871.1s.

Source checkout at run start: `6c5e57d34a662f7030294273baf0d8d349065539`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["/home/ubuntu/runs/census/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9411003","--threads","8","--label","census-nile175-heldout","--out-dir","/home/ubuntu/runs/census/out","--rules-experiment","egypt-nile-food=175"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 256.6 / 248 / 135-500 |
| Win reason mix | VP hold 92.1%, Conquest 0.0%, Capitals 7.4%, Turn limit 0.4% |
| Median end turn | 248 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 7.4% / 92.1% / 0.4% / 0.0% |
| Games reaching the World War era (any empire) | 2097 of 2112 (99.3%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 2812 / 748 / 1948 / 116 |
| Hold break rate | 26.6% of started; 27.7% of resolved (broken / (broken + completed)) |
| Hold wins | 1946 |
| First reach to win, turns (mean / median / min-max) | 13.2 / 9 / 9-250 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 281 |
| Wins by a team another team beat to its target | 125 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1946 | 252.0 / 245 / 135-497 |
| Conquest | 1 | 453.0 / 453 / 453-453 |
| Capitals | 157 | 299.3 / 288 / 195-494 |
| Turn limit | 8 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 180 | 8.5% |
| India | 160 | 7.6% |
| Byzantium | 182 | 8.6% |
| Germany | 240 | 11.4% |
| Celts | 257 | 12.2% |
| Mongols | 107 | 5.1% |
| Sparta | 209 | 9.9% |
| Athens | 225 | 10.7% |
| Aztecs | 185 | 8.8% |
| Egypt | 290 | 13.7% |
| Rome | 77 | 3.6% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1946 | 92.1% |
| Conquest | 1 | 0.0% |
| Capitals | 157 | 7.4% |
| Turn limit | 8 | 0.4% |
| Draw | 0 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 180 | 11.7% |
| India | 1536 | 160 | 10.4% |
| Byzantium | 1536 | 182 | 11.8% |
| Germany | 1536 | 240 | 15.6% |
| Celts | 1536 | 257 | 16.7% |
| Mongols | 1536 | 107 | 7.0% |
| Sparta | 1536 | 209 | 13.6% |
| Athens | 1536 | 225 | 14.6% |
| Aztecs | 1536 | 185 | 12.0% |
| Egypt | 1536 | 290 | 18.9% |
| Rome | 1536 | 77 | 5.0% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2112 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 180 | 11.7% |
| India | Hard | 1536 | 160 | 10.4% |
| Byzantium | Hard | 1536 | 182 | 11.8% |
| Germany | Hard | 1536 | 240 | 15.6% |
| Celts | Hard | 1536 | 257 | 16.7% |
| Mongols | Hard | 1536 | 107 | 7.0% |
| Sparta | Hard | 1536 | 209 | 13.6% |
| Athens | Hard | 1536 | 225 | 14.6% |
| Aztecs | Hard | 1536 | 185 | 12.0% |
| Egypt | Hard | 1536 | 290 | 18.9% |
| Rome | Hard | 1536 | 77 | 5.0% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 142 | 9.2% | 113 | 164 | 213 | 275 | 446 |
| India | 1536 | 586 | 38.2% | 44 | 89 | 124 | 219 | 356 |
| Byzantium | 1536 | 823 | 53.6% | 70 | 88 | 121 | 181 | 333 |
| Germany | 1536 | 465 | 30.3% | 92 | 134 | 179 | 244 | 370 |
| Celts | 1536 | 1042 | 67.8% | 31 | 191 | 210 | 210 | 275 |
| Mongols | 1536 | 147 | 9.6% | 89 | 174 | 214 | 295 | 390 |
| Sparta | 1536 | 235 | 15.3% | 133 | 176 | 229 | 302 | 437 |
| Athens | 1536 | 598 | 38.9% | 126 | 184 | 255 | 255 | 255 |
| Aztecs | 1536 | 547 | 35.6% | 123 | 194 | 225 | 241 | 374 |
| Egypt | 1536 | 663 | 43.2% | 121 | 191 | 214 | 282 | 495 |
| Rome | 1536 | 49 | 3.2% | 138 | 156 | 213 | 278 | 441 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 580 | 218 | 580 | 381 | 137 | 178 | 0 | - | - | 901 | 198 | 12.3 | 0.7 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 1 | 232 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 135 | 198 | 248 | 321 | 500 |
| Winning team VP | 1 | 10 | 10 | 13 | 21 |
| First Soldier completed (turn, per empire) | 6 | 8 | 13 | 54 | 430 |
| First Settler completed (turn, per empire) | 4 | 11 | 16 | 30 | 280 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 7 | 16 | 23 | 51 | 284 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16144 | 752 |
| First Settler completed | 14597 | 2299 |
| First city founded | 16896 | 0 |
| Second city founded | 15580 | 1316 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 5302 |
| 1 | 2508 |
| 2 | 1912 |
| 3 | 1345 |
| 4 | 1022 |
| 5 | 830 |
| 6 | 669 |
| 7 | 525 |
| 8 | 376 |
| 9 | 274 |
| 10 | 1078 |
| 11 | 545 |
| 12 | 283 |
| 13 | 143 |
| 14 | 53 |
| 15 | 20 |
| 16 | 7 |
| 17 | 3 |
| 21 | 1 |

## End state

- Average game length: 256.6 turns
- Average cities per empire: 4.15
- Average techs per empire: 29.31
- Average eliminations per game: 3.25

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2112 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4767** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 9152 | 600 | 6.6% | 54.2% | 28.4% |
| Wide | 4208 | 1362 | 32.4% | 24.9% | 64.5% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 13 | 2 | 15.4% | 0.1% | 0.1% |
| Economic | 791 | 135 | 17.1% | 4.7% | 6.4% |
| Generalist | 2732 | 13 | 0.5% | 16.2% | 0.6% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 18.3% / 2.6% (1943) | n/a / n/a (0) | 38.5% / 7.7% (13) | 23.2% / 5.0% (652) | 87.1% / 1.4% (1790) |
| Wide | 79.2% / 2.6% (1943) | — | n/a / n/a (0) | 56.4% / 3.8% (13) | 58.7% / 3.8% (583) | 96.6% / 0.7% (1651) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 53.8% / 7.7% (13) | 39.7% / 3.8% (13) | n/a / n/a (0) | — | 33.3% / 0.0% (6) | 95.8% / 0.0% (12) |
| Economic | 71.8% / 5.0% (652) | 37.5% / 3.8% (583) | n/a / n/a (0) | 66.7% / 0.0% (6) | — | 95.0% / 1.3% (539) |
| Generalist | 11.6% / 1.4% (1790) | 2.7% / 0.7% (1651) | n/a / n/a (0) | 4.2% / 0.0% (12) | 3.7% / 1.3% (539) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 26 / 592 | 137 / 498 | 0 / 0 | 0 / 0 | 17 / 146 | 0 / 300 |
| India | 75 / 876 | 84 / 291 | 0 / 0 | 0 / 0 | 0 / 7 | 1 / 362 |
| Byzantium | 54 / 692 | 118 / 429 | 0 / 0 | 0 / 3 | 9 / 101 | 1 / 311 |
| Germany | 39 / 619 | 190 / 531 | 0 / 0 | 0 / 1 | 11 / 58 | 0 / 327 |
| Celts | 41 / 570 | 205 / 565 | 0 / 0 | 0 / 0 | 11 / 105 | 0 / 296 |
| Mongols | 66 / 1151 | 34 / 95 | 0 / 0 | 0 / 0 | 7 / 15 | 0 / 275 |
| Sparta | 105 / 1257 | 89 / 219 | 0 / 0 | 1 / 3 | 12 / 37 | 2 / 20 |
| Athens | 27 / 604 | 167 / 502 | 0 / 0 | 0 / 0 | 23 / 86 | 8 / 344 |
| Aztecs | 44 / 701 | 125 / 419 | 0 / 0 | 0 / 4 | 16 / 101 | 0 / 311 |
| Egypt | 62 / 677 | 202 / 632 | 0 / 0 | 1 / 2 | 24 / 119 | 1 / 106 |
| Rome | 61 / 1413 | 11 / 27 | 0 / 0 | 0 / 0 | 5 / 16 | 0 / 80 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2112 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 32625/2112 | 15.447 | 2112/2112 (100.0%) |
| Peace offers | 216797/2112 | 102.650 | 2112/2112 (100.0%) |
| Peace agreements | 25912/2112 | 12.269 | 2111/2112 (100.0%) |
| Battles | 2302565/2112 | 1090.230 | 2112/2112 (100.0%) |
| City captures | 54652/2112 | 25.877 | 2112/2112 (100.0%) |
| Settler captures | 6959/2112 | 3.295 | 1957/2112 (92.7%) |
| Eliminations | 6874/2112 | 3.255 | 2091/2112 (99.0%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 12872/16896 | 12872/16896 | 6930/2112 |
| Faction goals | 8550/16896 | 8550/16896 | 3526/2112 |
| Era objectives | 28351/16896 | 28351/16896 | 9074/2112 |
| Capitals taken | 5251/16896 | 5251/16896 | 3232/2112 |
| Total VP | 55024/16896 | 55024/16896 | 22762/2112 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 168/1431 (11.7%) | 0 |
| Tied leaders (winner in set) | 455/681 (66.8%) | 0 |
| Any leader set | 623/2112 (29.5%) | 0 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15668/16896 | 5 | 20 | 29 | 33 | 277 | -2.0 (2112) |
| Medieval | 14809/16896 | 33 | 59 | 63 | 68 | 327 | -2.1 (2112) |
| Renaissance | 14653/16896 | 67 | 85 | 92 | 104 | 267 | -4.3 (2112) |
| Industrial | 13985/16896 | 87 | 113 | 123 | 144 | 256 | -7.5 (2112) |
| Machine Age | 12272/16896 | 112 | 142 | 156 | 182 | 300 | -9.9 (2112) |
| World War | 9659/16896 | 130 | 167 | 185 | 215 | 389 | -11.5 (2092) |
| Modern | 6617/16896 | 153 | 191 | 214 | 250 | 462 | -11.5 (1873) |
| Future | 3685/16896 | 179 | 216 | 245 | 277 | 454 | -9.7 (1363) |

Research idle turns (techs left, no research set): 15, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16824/16896 | 9 | 3173 BC | 6000 BC |
| Ancient | Bronze Working | 14920/16896 | 18 | 2242 BC | 3300 BC |
| Ancient | Masonry | 16893/16896 | 12 | 2863 BC | 3000 BC |
| Ancient | Currency | 15874/16896 | 27 | 1311 BC | 600 BC |
| Ancient | Writing | 15986/16896 | 24 | 1621 BC | 3200 BC |
| Classical | Mathematics | 14969/16896 | 45 | 251 BC | 300 BC |
| Classical | Engineering | 14868/16896 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15133/16896 | 39 | 551 BC | 1200 BC |
| Classical | Code of Laws | 14837/16896 | 60 | 500 AD | 1754 BC |
| Classical | Philosophy | 14811/16896 | 61 | 530 AD | 500 BC |
| Medieval | Feudalism | 14753/16896 | 76 | 980 AD | n/a |
| Medieval | Machinery | 14783/16896 | 71 | 830 AD | n/a |
| Medieval | Chivalry | 13394/16896 | 82 | 1160 AD | n/a |
| Medieval | Education | 14689/16896 | 88 | 1340 AD | 1088 AD |
| Medieval | Crop Rotation | 14660/16896 | 91 | 1410 AD | n/a |
| Renaissance | Gunpowder | 14577/16896 | 99 | 1490 AD | n/a |
| Renaissance | Metallurgy | 14373/16896 | 110 | 1600 AD | n/a |
| Renaissance | Military Engineering | 14441/16896 | 108 | 1580 AD | n/a |
| Renaissance | Banking | 14126/16896 | 120 | 1700 AD | 1397 AD |
| Renaissance | Printing Press | 14030/16896 | 122 | 1720 AD | 1440 AD |
| Industrial | Rifling | 12888/16896 | 145 | 1824 AD | n/a |
| Industrial | Military Science | 13321/16896 | 137 | 1794 AD | n/a |
| Industrial | Ballistics | 13083/16896 | 149 | 1839 AD | n/a |
| Industrial | Industrialization | 13691/16896 | 132 | 1776 AD | 1769 AD |
| Industrial | Railways | 12274/16896 | 156 | 1865 AD | 1825 AD |
| Machine Age | Replaceable Parts | 11078/16896 | 171 | 1892 AD | 1800 AD |
| Machine Age | Combustion | 11685/16896 | 165 | 1885 AD | 1876 AD |
| Machine Age | Steel | 11085/16896 | 169 | 1890 AD | 1856 AD |
| Machine Age | Flight | 10210/16896 | 180 | 1902 AD | 1903 AD |
| Machine Age | Electricity | 9727/16896 | 185 | 1908 AD | 1879 AD |
| World War | Mass Mobilisation | 8068/16896 | 199 | 1926 AD | n/a |
| World War | Rocketry | 7673/16896 | 204 | 1934 AD | 1926 AD |
| World War | Armoured Warfare | 7249/16896 | 209 | 1941 AD | 1916 AD |
| World War | Air Power | 6913/16896 | 212 | 1945 AD | n/a |
| World War | Electronics | 8942/16896 | 192 | 1916 AD | n/a |
| Modern | Mechanised Warfare | 5006/16896 | 229 | 1983 AD | n/a |
| Modern | Composite Armour | 4566/16896 | 233 | 1993 AD | n/a |
| Modern | Guided Missiles | 4311/16896 | 239 | 2007 AD | n/a |
| Modern | Jet Engines | 4134/16896 | 241 | 2011 AD | 1939 AD |
| Modern | Green Revolution | 5783/16896 | 223 | 1969 AD | n/a |
| Future | Autonomous Systems | 2567/16896 | 256 | 2032 AD | n/a |
| Future | Robotics | 2135/16896 | 261 | 2037 AD | n/a |
| Future | Fusion Power | 2089/16896 | 256 | 2032 AD | n/a |
| Future | Stealth Technology | 2945/16896 | 254 | 2030 AD | n/a |
| Future | Recursive AI | 1800/16896 | 257 | 2033 AD | n/a |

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
| 0 | 0.00 | 38.04 |
| 1 | 68.23 | 8.37 |
| 2 | 20.30 | 3.21 |
| 3 | 5.28 | 0.80 |
| 4 | 1.02 | 0.21 |
| 5 | 0.19 | 0.04 |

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
| 16 | 9411019 | 192 | 963 | 15 | 2 | 0 |
| 17 | 9411020 | 279 | 1036 | 25 | 4 | 6 |
| 18 | 9411021 | 213 | 938 | 26 | 2 | 5 |
| 19 | 9411022 | 271 | 1161 | 19 | 2 | 4 |
| 20 | 9411023 | 249 | 1348 | 29 | 3 | 4 |
| 21 | 9411024 | 301 | 1313 | 21 | 3 | 5 |
| 22 | 9411025 | 221 | 1216 | 16 | 5 | 2 |
| 23 | 9411026 | 222 | 1083 | 18 | 2 | 4 |
| 24 | 9411027 | 158 | 726 | 17 | 2 | 2 |
| 25 | 9411028 | 307 | 1069 | 35 | 4 | 5 |
| 26 | 9411029 | 215 | 797 | 20 | 3 | 1 |
| 27 | 9411030 | 418 | 1460 | 28 | 3 | 4 |
| 28 | 9411031 | 287 | 1497 | 32 | 3 | 3 |
| 29 | 9411032 | 272 | 924 | 25 | 3 | 5 |
| 30 | 9411033 | 317 | 1550 | 21 | 2 | 4 |
| 31 | 9411034 | 312 | 1577 | 34 | 6 | 1 |
| 32 | 9411035 | 292 | 1243 | 20 | 3 | 3 |
| 33 | 9411036 | 260 | 1393 | 16 | 4 | 5 |
| 34 | 9411037 | 253 | 1160 | 29 | 4 | 3 |
| 35 | 9411038 | 320 | 1073 | 27 | 4 | 2 |
| 36 | 9411039 | 243 | 1064 | 21 | 6 | 4 |
| 37 | 9411040 | 441 | 1360 | 33 | 0 | 6 |
| 38 | 9411041 | 237 | 904 | 24 | 2 | 4 |
| 39 | 9411042 | 266 | 1020 | 29 | 6 | 5 |
| 40 | 9411043 | 258 | 1405 | 40 | 4 | 4 |
| 41 | 9411044 | 215 | 851 | 22 | 5 | 2 |
| 42 | 9411045 | 251 | 1048 | 25 | 2 | 4 |
| 43 | 9411046 | 284 | 1238 | 29 | 4 | 4 |
| 44 | 9411047 | 240 | 872 | 23 | 5 | 4 |
| 45 | 9411048 | 219 | 882 | 19 | 1 | 3 |
| 46 | 9411049 | 290 | 1235 | 42 | 2 | 4 |
| 47 | 9411050 | 261 | 958 | 31 | 0 | 4 |
| 48 | 9411051 | 268 | 830 | 27 | 3 | 4 |
| 49 | 9411052 | 254 | 1082 | 21 | 7 | 3 |
| 50 | 9411053 | 283 | 1133 | 33 | 0 | 6 |
| 51 | 9411054 | 205 | 630 | 9 | 3 | 3 |
| 52 | 9411055 | 268 | 959 | 25 | 4 | 4 |
| 53 | 9411056 | 264 | 1076 | 36 | 9 | 6 |
| 54 | 9411057 | 226 | 973 | 32 | 1 | 3 |
| 55 | 9411058 | 174 | 553 | 14 | 2 | 2 |
| 56 | 9411059 | 354 | 1969 | 53 | 6 | 3 |
| 57 | 9411060 | 263 | 1057 | 18 | 5 | 4 |
| 58 | 9411061 | 236 | 1158 | 39 | 5 | 4 |
| 59 | 9411062 | 261 | 1032 | 29 | 5 | 2 |
| 60 | 9411063 | 252 | 921 | 31 | 3 | 2 |
| 61 | 9411064 | 213 | 928 | 21 | 3 | 2 |
| 62 | 9411065 | 266 | 1106 | 29 | 1 | 4 |
| 63 | 9411066 | 227 | 1017 | 26 | 3 | 3 |
| 64 | 9411067 | 260 | 1326 | 25 | 4 | 3 |
| 65 | 9411068 | 262 | 1123 | 23 | 7 | 3 |
| 66 | 9411069 | 239 | 1214 | 16 | 6 | 2 |
| 67 | 9411070 | 297 | 1546 | 35 | 4 | 2 |
| 68 | 9411071 | 262 | 1024 | 11 | 2 | 5 |
| 69 | 9411072 | 254 | 1232 | 28 | 1 | 1 |
| 70 | 9411073 | 269 | 1240 | 28 | 6 | 4 |
| 71 | 9411074 | 267 | 1309 | 26 | 5 | 2 |
| 72 | 9411075 | 245 | 1035 | 24 | 7 | 3 |
| 73 | 9411076 | 226 | 721 | 13 | 4 | 5 |
| 74 | 9411077 | 315 | 1214 | 39 | 6 | 3 |
| 75 | 9411078 | 192 | 885 | 16 | 6 | 1 |
| 76 | 9411079 | 293 | 1428 | 37 | 1 | 4 |
| 77 | 9411080 | 252 | 1140 | 19 | 2 | 4 |
| 78 | 9411081 | 285 | 1548 | 45 | 4 | 2 |
| 79 | 9411082 | 328 | 1427 | 30 | 1 | 5 |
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
| 104 | 9411107 | 250 | 824 | 27 | 8 | 6 |
| 105 | 9411108 | 210 | 778 | 20 | 9 | 2 |
| 106 | 9411109 | 276 | 888 | 40 | 2 | 5 |
| 107 | 9411110 | 205 | 948 | 18 | 0 | 3 |
| 108 | 9411111 | 260 | 1171 | 21 | 7 | 2 |
| 109 | 9411112 | 296 | 1349 | 31 | 3 | 5 |
| 110 | 9411113 | 320 | 1347 | 38 | 8 | 4 |
| 111 | 9411114 | 166 | 606 | 16 | 3 | 2 |
| 112 | 9411115 | 204 | 805 | 18 | 1 | 2 |
| 113 | 9411116 | 365 | 1837 | 40 | 2 | 4 |
| 114 | 9411117 | 279 | 1143 | 32 | 0 | 2 |
| 115 | 9411118 | 258 | 827 | 27 | 1 | 3 |
| 116 | 9411119 | 304 | 1203 | 42 | 1 | 5 |
| 117 | 9411120 | 177 | 561 | 19 | 7 | 4 |
| 118 | 9411121 | 248 | 692 | 23 | 6 | 3 |
| 119 | 9411122 | 289 | 1169 | 14 | 3 | 5 |
| 120 | 9411123 | 483 | 2164 | 49 | 5 | 4 |
| 121 | 9411124 | 362 | 1460 | 50 | 2 | 4 |
| 122 | 9411125 | 219 | 794 | 22 | 6 | 3 |
| 123 | 9411126 | 232 | 822 | 15 | 4 | 3 |
| 124 | 9411127 | 210 | 727 | 18 | 3 | 3 |
| 125 | 9411128 | 165 | 711 | 12 | 1 | 4 |
| 126 | 9411129 | 286 | 1213 | 20 | 5 | 3 |
| 127 | 9411130 | 307 | 1359 | 36 | 3 | 5 |
| 128 | 9411131 | 215 | 934 | 24 | 0 | 4 |
| 129 | 9411132 | 390 | 1899 | 41 | 3 | 3 |
| 130 | 9411133 | 268 | 1153 | 28 | 3 | 2 |
| 131 | 9411134 | 213 | 673 | 21 | 4 | 5 |
| 132 | 9411135 | 236 | 1167 | 29 | 1 | 4 |
| 133 | 9411136 | 233 | 1220 | 28 | 6 | 4 |
| 134 | 9411137 | 269 | 1042 | 31 | 1 | 4 |
| 135 | 9411138 | 222 | 958 | 26 | 1 | 1 |
| 136 | 9411139 | 286 | 1170 | 27 | 2 | 5 |
| 137 | 9411140 | 210 | 981 | 32 | 1 | 2 |
| 138 | 9411141 | 276 | 1168 | 38 | 1 | 4 |
| 139 | 9411142 | 173 | 757 | 17 | 3 | 2 |
| 140 | 9411143 | 195 | 837 | 14 | 3 | 3 |
| 141 | 9411144 | 259 | 1359 | 36 | 0 | 2 |
| 142 | 9411145 | 331 | 1624 | 36 | 6 | 1 |
| 143 | 9411146 | 204 | 692 | 17 | 5 | 4 |
| 144 | 9411147 | 345 | 1707 | 52 | 7 | 5 |
| 145 | 9411148 | 233 | 1233 | 26 | 1 | 3 |
| 146 | 9411149 | 216 | 873 | 33 | 2 | 3 |
| 147 | 9411150 | 270 | 1055 | 36 | 1 | 5 |
| 148 | 9411151 | 264 | 1196 | 34 | 7 | 3 |
| 149 | 9411152 | 233 | 822 | 14 | 2 | 1 |
| 150 | 9411153 | 259 | 1424 | 35 | 4 | 3 |
| 151 | 9411154 | 294 | 1174 | 45 | 4 | 3 |
| 152 | 9411155 | 338 | 1671 | 37 | 4 | 4 |
| 153 | 9411156 | 230 | 935 | 15 | 1 | 5 |
| 154 | 9411157 | 224 | 990 | 25 | 2 | 1 |
| 155 | 9411158 | 198 | 873 | 19 | 5 | 3 |
| 156 | 9411159 | 335 | 1301 | 45 | 2 | 6 |
| 157 | 9411160 | 211 | 881 | 27 | 3 | 4 |
| 158 | 9411161 | 190 | 781 | 11 | 4 | 1 |
| 159 | 9411162 | 294 | 1018 | 25 | 1 | 3 |
| 160 | 9411163 | 301 | 1699 | 41 | 3 | 5 |
| 161 | 9411164 | 229 | 982 | 21 | 4 | 3 |
| 162 | 9411165 | 214 | 1049 | 19 | 5 | 2 |
| 163 | 9411166 | 272 | 1328 | 28 | 2 | 3 |
| 164 | 9411167 | 456 | 2316 | 56 | 12 | 4 |
| 165 | 9411168 | 274 | 1099 | 27 | 11 | 3 |
| 166 | 9411169 | 338 | 1600 | 30 | 6 | 3 |
| 167 | 9411170 | 297 | 948 | 27 | 7 | 4 |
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
| 192 | 9411195 | 241 | 1110 | 22 | 4 | 3 |
| 193 | 9411196 | 249 | 1051 | 23 | 4 | 4 |
| 194 | 9411197 | 217 | 825 | 23 | 0 | 2 |
| 195 | 9411198 | 233 | 1095 | 33 | 5 | 3 |
| 196 | 9411199 | 278 | 1164 | 23 | 2 | 3 |
| 197 | 9411200 | 347 | 1206 | 32 | 5 | 5 |
| 198 | 9411201 | 223 | 1021 | 23 | 5 | 1 |
| 199 | 9411202 | 203 | 744 | 17 | 4 | 2 |
| 200 | 9411203 | 333 | 1335 | 17 | 5 | 5 |
| 201 | 9411204 | 273 | 975 | 21 | 2 | 5 |
| 202 | 9411205 | 254 | 1150 | 34 | 5 | 2 |
| 203 | 9411206 | 250 | 1033 | 31 | 4 | 4 |
| 204 | 9411207 | 325 | 1505 | 21 | 6 | 3 |
| 205 | 9411208 | 486 | 2277 | 54 | 1 | 4 |
| 206 | 9411209 | 214 | 895 | 7 | 9 | 2 |
| 207 | 9411210 | 231 | 1135 | 23 | 1 | 2 |
| 208 | 9411211 | 322 | 1489 | 21 | 6 | 3 |
| 209 | 9411212 | 257 | 1060 | 26 | 8 | 2 |
| 210 | 9411213 | 242 | 725 | 16 | 4 | 2 |
| 211 | 9411214 | 236 | 869 | 23 | 6 | 2 |
| 212 | 9411215 | 299 | 1037 | 12 | 3 | 3 |
| 213 | 9411216 | 334 | 1154 | 31 | 4 | 5 |
| 214 | 9411217 | 447 | 2293 | 49 | 1 | 5 |
| 215 | 9411218 | 238 | 1032 | 23 | 3 | 4 |
| 216 | 9411219 | 264 | 1218 | 31 | 1 | 3 |
| 217 | 9411220 | 233 | 1057 | 29 | 3 | 2 |
| 218 | 9411221 | 296 | 1208 | 26 | 2 | 5 |
| 219 | 9411222 | 200 | 793 | 18 | 4 | 3 |
| 220 | 9411223 | 278 | 1260 | 23 | 1 | 2 |
| 221 | 9411224 | 198 | 853 | 18 | 4 | 2 |
| 222 | 9411225 | 270 | 986 | 31 | 1 | 5 |
| 223 | 9411226 | 237 | 1036 | 26 | 0 | 3 |
| 224 | 9411227 | 173 | 802 | 22 | 3 | 1 |
| 225 | 9411228 | 263 | 832 | 31 | 1 | 5 |
| 226 | 9411229 | 183 | 800 | 14 | 2 | 1 |
| 227 | 9411230 | 230 | 723 | 25 | 3 | 5 |
| 228 | 9411231 | 208 | 985 | 21 | 3 | 2 |
| 229 | 9411232 | 287 | 1077 | 31 | 0 | 3 |
| 230 | 9411233 | 237 | 777 | 32 | 2 | 3 |
| 231 | 9411234 | 256 | 1200 | 31 | 2 | 4 |
| 232 | 9411235 | 224 | 1078 | 24 | 5 | 3 |
| 233 | 9411236 | 221 | 1069 | 28 | 2 | 3 |
| 234 | 9411237 | 299 | 1421 | 43 | 3 | 3 |
| 235 | 9411238 | 297 | 1380 | 32 | 5 | 4 |
| 236 | 9411239 | 181 | 768 | 17 | 3 | 2 |
| 237 | 9411240 | 195 | 999 | 23 | 2 | 1 |
| 238 | 9411241 | 316 | 1568 | 40 | 0 | 5 |
| 239 | 9411242 | 322 | 1600 | 42 | 6 | 1 |
| 240 | 9411243 | 224 | 779 | 21 | 5 | 4 |
| 241 | 9411244 | 233 | 1252 | 24 | 2 | 2 |
| 242 | 9411245 | 210 | 897 | 19 | 3 | 3 |
| 243 | 9411246 | 282 | 1075 | 31 | 3 | 5 |
| 244 | 9411247 | 219 | 930 | 23 | 1 | 3 |
| 245 | 9411248 | 209 | 1238 | 18 | 4 | 3 |
| 246 | 9411249 | 261 | 1034 | 31 | 3 | 4 |
| 247 | 9411250 | 203 | 1042 | 14 | 3 | 1 |
| 248 | 9411251 | 251 | 1179 | 24 | 1 | 4 |
| 249 | 9411252 | 343 | 1677 | 28 | 6 | 5 |
| 250 | 9411253 | 305 | 1092 | 36 | 7 | 3 |
| 251 | 9411254 | 309 | 1320 | 47 | 6 | 6 |
| 252 | 9411255 | 190 | 884 | 24 | 2 | 2 |
| 253 | 9411256 | 156 | 500 | 11 | 4 | 2 |
| 254 | 9411257 | 189 | 573 | 13 | 5 | 2 |
| 255 | 9411258 | 250 | 1276 | 27 | 1 | 3 |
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
| 280 | 9411283 | 240 | 1037 | 24 | 5 | 3 |
| 281 | 9411284 | 204 | 727 | 15 | 1 | 2 |
| 282 | 9411285 | 268 | 1042 | 24 | 4 | 4 |
| 283 | 9411286 | 372 | 1492 | 49 | 7 | 5 |
| 284 | 9411287 | 189 | 851 | 12 | 4 | 3 |
| 285 | 9411288 | 206 | 706 | 20 | 1 | 4 |
| 286 | 9411289 | 259 | 1264 | 44 | 3 | 2 |
| 287 | 9411290 | 213 | 899 | 21 | 3 | 2 |
| 288 | 9411291 | 306 | 1059 | 35 | 1 | 6 |
| 289 | 9411292 | 200 | 1040 | 14 | 4 | 3 |
| 290 | 9411293 | 289 | 1279 | 31 | 4 | 4 |
| 291 | 9411294 | 235 | 800 | 20 | 6 | 3 |
| 292 | 9411295 | 229 | 1083 | 22 | 5 | 3 |
| 293 | 9411296 | 228 | 1078 | 8 | 9 | 5 |
| 294 | 9411297 | 244 | 1034 | 27 | 5 | 4 |
| 295 | 9411298 | 259 | 1370 | 39 | 4 | 5 |
| 296 | 9411299 | 274 | 1519 | 35 | 0 | 4 |
| 297 | 9411300 | 280 | 1511 | 10 | 2 | 4 |
| 298 | 9411301 | 203 | 820 | 15 | 1 | 4 |
| 299 | 9411302 | 302 | 1286 | 20 | 0 | 4 |
| 300 | 9411303 | 334 | 1309 | 37 | 1 | 3 |
| 301 | 9411304 | 260 | 1064 | 9 | 6 | 4 |
| 302 | 9411305 | 265 | 1026 | 16 | 4 | 3 |
| 303 | 9411306 | 269 | 1054 | 29 | 4 | 4 |
| 304 | 9411307 | 184 | 833 | 15 | 2 | 2 |
| 305 | 9411308 | 500 | 1571 | 60 | 6 | 6 |
| 306 | 9411309 | 264 | 1322 | 27 | 0 | 3 |
| 307 | 9411310 | 205 | 800 | 19 | 1 | 3 |
| 308 | 9411311 | 270 | 869 | 32 | 4 | 6 |
| 309 | 9411312 | 226 | 1005 | 30 | 1 | 3 |
| 310 | 9411313 | 236 | 961 | 20 | 2 | 4 |
| 311 | 9411314 | 242 | 1165 | 24 | 1 | 1 |
| 312 | 9411315 | 239 | 933 | 25 | 2 | 3 |
| 313 | 9411316 | 297 | 859 | 36 | 1 | 5 |
| 314 | 9411317 | 322 | 1266 | 39 | 7 | 4 |
| 315 | 9411318 | 240 | 1056 | 25 | 4 | 3 |
| 316 | 9411319 | 287 | 1259 | 40 | 1 | 2 |
| 317 | 9411320 | 276 | 1162 | 38 | 2 | 5 |
| 318 | 9411321 | 265 | 1222 | 26 | 2 | 1 |
| 319 | 9411322 | 232 | 839 | 24 | 2 | 1 |
| 320 | 9411323 | 260 | 872 | 31 | 1 | 5 |
| 321 | 9411324 | 228 | 1127 | 37 | 2 | 3 |
| 322 | 9411325 | 239 | 1028 | 21 | 2 | 2 |
| 323 | 9411326 | 282 | 1189 | 32 | 3 | 3 |
| 324 | 9411327 | 181 | 776 | 18 | 3 | 1 |
| 325 | 9411328 | 193 | 853 | 23 | 2 | 1 |
| 326 | 9411329 | 262 | 1107 | 35 | 4 | 5 |
| 327 | 9411330 | 245 | 1154 | 28 | 3 | 2 |
| 328 | 9411331 | 232 | 982 | 22 | 4 | 3 |
| 329 | 9411332 | 218 | 1111 | 10 | 4 | 3 |
| 330 | 9411333 | 322 | 1360 | 34 | 7 | 4 |
| 331 | 9411334 | 254 | 1312 | 32 | 2 | 3 |
| 332 | 9411335 | 279 | 1262 | 26 | 12 | 5 |
| 333 | 9411336 | 206 | 888 | 18 | 2 | 2 |
| 334 | 9411337 | 251 | 1350 | 30 | 2 | 3 |
| 335 | 9411338 | 203 | 955 | 10 | 0 | 2 |
| 336 | 9411339 | 255 | 975 | 20 | 5 | 3 |
| 337 | 9411340 | 301 | 1529 | 32 | 5 | 4 |
| 338 | 9411341 | 270 | 1326 | 26 | 0 | 3 |
| 339 | 9411342 | 182 | 927 | 19 | 3 | 1 |
| 340 | 9411343 | 285 | 1111 | 34 | 1 | 4 |
| 341 | 9411344 | 237 | 859 | 23 | 8 | 3 |
| 342 | 9411345 | 277 | 1720 | 30 | 4 | 2 |
| 343 | 9411346 | 234 | 1111 | 34 | 3 | 3 |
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
| 368 | 9411371 | 204 | 1085 | 22 | 5 | 1 |
| 369 | 9411372 | 188 | 627 | 18 | 2 | 2 |
| 370 | 9411373 | 266 | 1184 | 19 | 3 | 4 |
| 371 | 9411374 | 257 | 1257 | 27 | 2 | 2 |
| 372 | 9411375 | 326 | 1499 | 22 | 9 | 5 |
| 373 | 9411376 | 194 | 732 | 18 | 3 | 4 |
| 374 | 9411377 | 255 | 1467 | 29 | 5 | 3 |
| 375 | 9411378 | 288 | 1251 | 34 | 4 | 3 |
| 376 | 9411379 | 313 | 1593 | 27 | 3 | 3 |
| 377 | 9411380 | 218 | 1055 | 10 | 3 | 4 |
| 378 | 9411381 | 199 | 727 | 15 | 0 | 2 |
| 379 | 9411382 | 254 | 1041 | 31 | 5 | 3 |
| 380 | 9411383 | 190 | 715 | 16 | 3 | 2 |
| 381 | 9411384 | 216 | 923 | 14 | 2 | 4 |
| 382 | 9411385 | 222 | 936 | 28 | 6 | 5 |
| 383 | 9411386 | 290 | 1520 | 23 | 3 | 3 |
| 384 | 9411387 | 317 | 1278 | 30 | 2 | 5 |
| 385 | 9411388 | 410 | 1323 | 34 | 3 | 3 |
| 386 | 9411389 | 252 | 1080 | 28 | 2 | 2 |
| 387 | 9411390 | 474 | 1886 | 26 | 2 | 2 |
| 388 | 9411391 | 446 | 1243 | 39 | 7 | 6 |
| 389 | 9411392 | 265 | 991 | 38 | 1 | 4 |
| 390 | 9411393 | 201 | 902 | 24 | 2 | 4 |
| 391 | 9411394 | 266 | 986 | 26 | 7 | 5 |
| 392 | 9411395 | 294 | 1104 | 22 | 0 | 4 |
| 393 | 9411396 | 298 | 806 | 25 | 3 | 3 |
| 394 | 9411397 | 232 | 1161 | 32 | 3 | 3 |
| 395 | 9411398 | 214 | 942 | 21 | 6 | 3 |
| 396 | 9411399 | 220 | 958 | 21 | 6 | 5 |
| 397 | 9411400 | 220 | 819 | 26 | 1 | 4 |
| 398 | 9411401 | 195 | 866 | 18 | 3 | 2 |
| 399 | 9411402 | 276 | 1037 | 25 | 1 | 4 |
| 400 | 9411403 | 223 | 909 | 26 | 0 | 4 |
| 401 | 9411404 | 229 | 960 | 28 | 3 | 3 |
| 402 | 9411405 | 218 | 933 | 30 | 5 | 4 |
| 403 | 9411406 | 292 | 1679 | 38 | 4 | 5 |
| 404 | 9411407 | 259 | 986 | 23 | 4 | 4 |
| 405 | 9411408 | 225 | 1143 | 30 | 1 | 3 |
| 406 | 9411409 | 242 | 895 | 32 | 3 | 1 |
| 407 | 9411410 | 350 | 1491 | 32 | 3 | 3 |
| 408 | 9411411 | 225 | 1075 | 24 | 6 | 2 |
| 409 | 9411412 | 275 | 1338 | 33 | 3 | 2 |
| 410 | 9411413 | 207 | 656 | 16 | 0 | 3 |
| 411 | 9411414 | 228 | 899 | 26 | 2 | 3 |
| 412 | 9411415 | 239 | 1134 | 26 | 2 | 1 |
| 413 | 9411416 | 266 | 1289 | 32 | 5 | 2 |
| 414 | 9411417 | 237 | 840 | 23 | 4 | 2 |
| 415 | 9411418 | 304 | 920 | 34 | 6 | 4 |
| 416 | 9411419 | 220 | 1121 | 22 | 2 | 2 |
| 417 | 9411420 | 195 | 824 | 16 | 4 | 2 |
| 418 | 9411421 | 246 | 1328 | 35 | 2 | 3 |
| 419 | 9411422 | 180 | 795 | 13 | 0 | 1 |
| 420 | 9411423 | 314 | 1528 | 31 | 3 | 3 |
| 421 | 9411424 | 242 | 1189 | 26 | 6 | 3 |
| 422 | 9411425 | 249 | 841 | 30 | 6 | 6 |
| 423 | 9411426 | 239 | 1067 | 20 | 4 | 3 |
| 424 | 9411427 | 237 | 886 | 19 | 2 | 1 |
| 425 | 9411428 | 242 | 1040 | 24 | 0 | 2 |
| 426 | 9411429 | 277 | 1090 | 26 | 5 | 3 |
| 427 | 9411430 | 262 | 1051 | 19 | 4 | 3 |
| 428 | 9411431 | 171 | 626 | 13 | 3 | 2 |
| 429 | 9411432 | 281 | 1564 | 26 | 5 | 3 |
| 430 | 9411433 | 239 | 1205 | 30 | 4 | 4 |
| 431 | 9411434 | 231 | 1035 | 20 | 3 | 3 |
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
| 456 | 9411459 | 214 | 1050 | 26 | 1 | 2 |
| 457 | 9411460 | 221 | 804 | 20 | 1 | 3 |
| 458 | 9411461 | 158 | 638 | 8 | 1 | 2 |
| 459 | 9411462 | 186 | 738 | 18 | 2 | 0 |
| 460 | 9411463 | 205 | 870 | 24 | 4 | 3 |
| 461 | 9411464 | 169 | 669 | 15 | 2 | 3 |
| 462 | 9411465 | 203 | 838 | 20 | 5 | 1 |
| 463 | 9411466 | 220 | 638 | 15 | 3 | 3 |
| 464 | 9411467 | 355 | 1171 | 34 | 1 | 2 |
| 465 | 9411468 | 347 | 1857 | 28 | 2 | 4 |
| 466 | 9411469 | 330 | 1201 | 22 | 1 | 5 |
| 467 | 9411470 | 206 | 823 | 22 | 0 | 5 |
| 468 | 9411471 | 218 | 961 | 13 | 4 | 3 |
| 469 | 9411472 | 258 | 1257 | 22 | 3 | 4 |
| 470 | 9411473 | 308 | 882 | 31 | 0 | 4 |
| 471 | 9411474 | 273 | 1241 | 20 | 3 | 4 |
| 472 | 9411475 | 367 | 1446 | 28 | 2 | 6 |
| 473 | 9411476 | 222 | 823 | 24 | 5 | 3 |
| 474 | 9411477 | 259 | 1350 | 16 | 4 | 3 |
| 475 | 9411478 | 241 | 955 | 13 | 2 | 3 |
| 476 | 9411479 | 250 | 1176 | 27 | 6 | 3 |
| 477 | 9411480 | 294 | 1212 | 27 | 1 | 4 |
| 478 | 9411481 | 500 | 1691 | 38 | 4 | 5 |
| 479 | 9411482 | 289 | 1113 | 33 | 2 | 5 |
| 480 | 9411483 | 240 | 1230 | 25 | 2 | 3 |
| 481 | 9411484 | 246 | 1112 | 16 | 2 | 1 |
| 482 | 9411485 | 208 | 1118 | 26 | 3 | 2 |
| 483 | 9411486 | 173 | 704 | 15 | 2 | 3 |
| 484 | 9411487 | 252 | 954 | 18 | 4 | 5 |
| 485 | 9411488 | 228 | 984 | 32 | 2 | 5 |
| 486 | 9411489 | 270 | 1582 | 34 | 3 | 3 |
| 487 | 9411490 | 290 | 1055 | 26 | 2 | 4 |
| 488 | 9411491 | 255 | 891 | 32 | 4 | 3 |
| 489 | 9411492 | 209 | 813 | 18 | 1 | 3 |
| 490 | 9411493 | 268 | 1154 | 23 | 2 | 4 |
| 491 | 9411494 | 272 | 1011 | 28 | 0 | 4 |
| 492 | 9411495 | 437 | 1715 | 56 | 4 | 4 |
| 493 | 9411496 | 194 | 741 | 22 | 3 | 3 |
| 494 | 9411497 | 239 | 955 | 37 | 4 | 5 |
| 495 | 9411498 | 261 | 1113 | 25 | 5 | 4 |
| 496 | 9411499 | 231 | 1061 | 25 | 0 | 2 |
| 497 | 9411500 | 194 | 862 | 26 | 2 | 2 |
| 498 | 9411501 | 208 | 1021 | 16 | 4 | 2 |
| 499 | 9411502 | 312 | 1073 | 37 | 2 | 6 |
| 500 | 9411503 | 175 | 803 | 17 | 3 | 1 |
| 501 | 9411504 | 179 | 798 | 22 | 7 | 2 |
| 502 | 9411505 | 227 | 1034 | 24 | 1 | 3 |
| 503 | 9411506 | 285 | 1375 | 25 | 0 | 2 |
| 504 | 9411507 | 231 | 1070 | 23 | 9 | 2 |
| 505 | 9411508 | 221 | 950 | 19 | 0 | 3 |
| 506 | 9411509 | 255 | 1275 | 33 | 6 | 3 |
| 507 | 9411510 | 216 | 987 | 26 | 0 | 2 |
| 508 | 9411511 | 238 | 1312 | 31 | 6 | 2 |
| 509 | 9411512 | 201 | 741 | 13 | 2 | 1 |
| 510 | 9411513 | 497 | 2149 | 55 | 0 | 6 |
| 511 | 9411514 | 237 | 870 | 19 | 1 | 3 |
| 512 | 9411515 | 229 | 1130 | 21 | 5 | 4 |
| 513 | 9411516 | 212 | 1033 | 18 | 4 | 0 |
| 514 | 9411517 | 289 | 1297 | 36 | 4 | 5 |
| 515 | 9411518 | 235 | 1116 | 36 | 2 | 2 |
| 516 | 9411519 | 275 | 1082 | 31 | 1 | 3 |
| 517 | 9411520 | 260 | 1091 | 40 | 1 | 4 |
| 518 | 9411521 | 302 | 1655 | 33 | 6 | 3 |
| 519 | 9411522 | 212 | 949 | 31 | 2 | 4 |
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
| 544 | 9411547 | 303 | 1568 | 29 | 3 | 3 |
| 545 | 9411548 | 266 | 1162 | 33 | 6 | 3 |
| 546 | 9411549 | 211 | 856 | 21 | 8 | 2 |
| 547 | 9411550 | 238 | 1018 | 27 | 8 | 3 |
| 548 | 9411551 | 210 | 699 | 15 | 3 | 2 |
| 549 | 9411552 | 286 | 1015 | 26 | 4 | 5 |
| 550 | 9411553 | 214 | 1044 | 18 | 12 | 3 |
| 551 | 9411554 | 253 | 1098 | 25 | 7 | 3 |
| 552 | 9411555 | 244 | 897 | 23 | 2 | 4 |
| 553 | 9411556 | 429 | 1722 | 46 | 9 | 4 |
| 554 | 9411557 | 290 | 1336 | 25 | 5 | 4 |
| 555 | 9411558 | 258 | 1343 | 25 | 2 | 2 |
| 556 | 9411559 | 279 | 1282 | 35 | 2 | 2 |
| 557 | 9411560 | 223 | 962 | 23 | 0 | 3 |
| 558 | 9411561 | 255 | 932 | 9 | 8 | 3 |
| 559 | 9411562 | 190 | 889 | 20 | 6 | 1 |
| 560 | 9411563 | 317 | 1313 | 30 | 11 | 2 |
| 561 | 9411564 | 273 | 991 | 21 | 2 | 4 |
| 562 | 9411565 | 213 | 708 | 15 | 2 | 3 |
| 563 | 9411566 | 350 | 1544 | 48 | 0 | 5 |
| 564 | 9411567 | 248 | 766 | 29 | 3 | 3 |
| 565 | 9411568 | 275 | 1128 | 28 | 3 | 2 |
| 566 | 9411569 | 270 | 1149 | 29 | 3 | 5 |
| 567 | 9411570 | 277 | 1289 | 30 | 0 | 3 |
| 568 | 9411571 | 323 | 1296 | 31 | 4 | 5 |
| 569 | 9411572 | 203 | 1024 | 25 | 0 | 4 |
| 570 | 9411573 | 258 | 1039 | 35 | 2 | 5 |
| 571 | 9411574 | 227 | 911 | 25 | 4 | 5 |
| 572 | 9411575 | 193 | 892 | 18 | 2 | 3 |
| 573 | 9411576 | 313 | 1401 | 39 | 5 | 4 |
| 574 | 9411577 | 237 | 961 | 27 | 1 | 6 |
| 575 | 9411578 | 171 | 575 | 17 | 5 | 3 |
| 576 | 9411579 | 371 | 1758 | 45 | 6 | 5 |
| 577 | 9411580 | 460 | 2210 | 69 | 0 | 6 |
| 578 | 9411581 | 225 | 1049 | 33 | 1 | 3 |
| 579 | 9411582 | 271 | 1113 | 32 | 2 | 5 |
| 580 | 9411583 | 271 | 1114 | 30 | 3 | 4 |
| 581 | 9411584 | 277 | 898 | 21 | 1 | 2 |
| 582 | 9411585 | 310 | 1458 | 36 | 3 | 5 |
| 583 | 9411586 | 345 | 1395 | 32 | 3 | 2 |
| 584 | 9411587 | 212 | 921 | 21 | 1 | 3 |
| 585 | 9411588 | 220 | 870 | 24 | 1 | 2 |
| 586 | 9411589 | 318 | 1462 | 53 | 0 | 4 |
| 587 | 9411590 | 244 | 1027 | 28 | 5 | 3 |
| 588 | 9411591 | 194 | 824 | 23 | 1 | 2 |
| 589 | 9411592 | 187 | 729 | 16 | 1 | 2 |
| 590 | 9411593 | 229 | 1126 | 42 | 1 | 2 |
| 591 | 9411594 | 290 | 1348 | 43 | 3 | 3 |
| 592 | 9411595 | 242 | 929 | 23 | 1 | 4 |
| 593 | 9411596 | 206 | 1053 | 21 | 2 | 3 |
| 594 | 9411597 | 340 | 1435 | 36 | 1 | 5 |
| 595 | 9411598 | 231 | 1183 | 24 | 2 | 4 |
| 596 | 9411599 | 196 | 859 | 12 | 2 | 4 |
| 597 | 9411600 | 206 | 1020 | 16 | 3 | 2 |
| 598 | 9411601 | 169 | 685 | 16 | 6 | 2 |
| 599 | 9411602 | 255 | 1301 | 23 | 1 | 4 |
| 600 | 9411603 | 207 | 836 | 15 | 3 | 4 |
| 601 | 9411604 | 269 | 1454 | 27 | 8 | 4 |
| 602 | 9411605 | 355 | 1691 | 44 | 6 | 5 |
| 603 | 9411606 | 298 | 1390 | 36 | 4 | 3 |
| 604 | 9411607 | 251 | 968 | 29 | 2 | 3 |
| 605 | 9411608 | 240 | 1361 | 26 | 5 | 2 |
| 606 | 9411609 | 240 | 1078 | 20 | 3 | 3 |
| 607 | 9411610 | 248 | 1098 | 18 | 1 | 5 |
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
| 632 | 9411635 | 191 | 829 | 21 | 4 | 2 |
| 633 | 9411636 | 224 | 947 | 29 | 4 | 2 |
| 634 | 9411637 | 312 | 1256 | 25 | 5 | 3 |
| 635 | 9411638 | 228 | 1287 | 29 | 0 | 2 |
| 636 | 9411639 | 225 | 798 | 19 | 4 | 2 |
| 637 | 9411640 | 193 | 791 | 7 | 2 | 1 |
| 638 | 9411641 | 266 | 1119 | 28 | 2 | 2 |
| 639 | 9411642 | 289 | 1201 | 29 | 8 | 3 |
| 640 | 9411643 | 219 | 1008 | 22 | 4 | 3 |
| 641 | 9411644 | 243 | 1008 | 16 | 1 | 2 |
| 642 | 9411645 | 226 | 882 | 23 | 3 | 3 |
| 643 | 9411646 | 406 | 1897 | 37 | 4 | 5 |
| 644 | 9411647 | 333 | 1314 | 19 | 4 | 5 |
| 645 | 9411648 | 263 | 986 | 22 | 0 | 5 |
| 646 | 9411649 | 195 | 867 | 17 | 4 | 3 |
| 647 | 9411650 | 190 | 722 | 17 | 0 | 3 |
| 648 | 9411651 | 213 | 909 | 24 | 1 | 3 |
| 649 | 9411652 | 262 | 956 | 15 | 2 | 3 |
| 650 | 9411653 | 279 | 1147 | 22 | 1 | 4 |
| 651 | 9411654 | 194 | 713 | 11 | 1 | 2 |
| 652 | 9411655 | 192 | 684 | 19 | 1 | 3 |
| 653 | 9411656 | 274 | 1268 | 35 | 4 | 4 |
| 654 | 9411657 | 228 | 911 | 8 | 1 | 5 |
| 655 | 9411658 | 310 | 1240 | 36 | 4 | 3 |
| 656 | 9411659 | 232 | 1098 | 21 | 3 | 2 |
| 657 | 9411660 | 394 | 1946 | 45 | 2 | 3 |
| 658 | 9411661 | 238 | 929 | 30 | 1 | 4 |
| 659 | 9411662 | 201 | 1095 | 20 | 1 | 2 |
| 660 | 9411663 | 208 | 1213 | 36 | 3 | 1 |
| 661 | 9411664 | 258 | 1118 | 26 | 2 | 4 |
| 662 | 9411665 | 246 | 1098 | 19 | 3 | 2 |
| 663 | 9411666 | 273 | 1262 | 38 | 4 | 3 |
| 664 | 9411667 | 303 | 1213 | 30 | 0 | 4 |
| 665 | 9411668 | 210 | 848 | 26 | 2 | 4 |
| 666 | 9411669 | 261 | 944 | 28 | 1 | 3 |
| 667 | 9411670 | 217 | 771 | 21 | 1 | 5 |
| 668 | 9411671 | 300 | 1223 | 40 | 6 | 4 |
| 669 | 9411672 | 274 | 1107 | 41 | 3 | 4 |
| 670 | 9411673 | 210 | 810 | 18 | 1 | 4 |
| 671 | 9411674 | 169 | 594 | 18 | 2 | 3 |
| 672 | 9411675 | 210 | 901 | 22 | 4 | 2 |
| 673 | 9411676 | 216 | 978 | 28 | 3 | 4 |
| 674 | 9411677 | 199 | 926 | 17 | 3 | 3 |
| 675 | 9411678 | 282 | 1189 | 33 | 5 | 3 |
| 676 | 9411679 | 281 | 1325 | 32 | 2 | 2 |
| 677 | 9411680 | 260 | 1282 | 28 | 6 | 3 |
| 678 | 9411681 | 213 | 761 | 23 | 3 | 4 |
| 679 | 9411682 | 233 | 1183 | 29 | 5 | 3 |
| 680 | 9411683 | 263 | 1339 | 28 | 2 | 2 |
| 681 | 9411684 | 223 | 1173 | 21 | 4 | 2 |
| 682 | 9411685 | 221 | 1172 | 31 | 1 | 3 |
| 683 | 9411686 | 207 | 1022 | 19 | 3 | 2 |
| 684 | 9411687 | 228 | 1071 | 22 | 3 | 4 |
| 685 | 9411688 | 276 | 1216 | 39 | 2 | 3 |
| 686 | 9411689 | 430 | 1612 | 27 | 1 | 4 |
| 687 | 9411690 | 189 | 1035 | 22 | 3 | 2 |
| 688 | 9411691 | 204 | 753 | 24 | 5 | 2 |
| 689 | 9411692 | 224 | 993 | 21 | 6 | 1 |
| 690 | 9411693 | 275 | 1000 | 28 | 4 | 3 |
| 691 | 9411694 | 227 | 1159 | 19 | 2 | 4 |
| 692 | 9411695 | 299 | 1407 | 40 | 2 | 4 |
| 693 | 9411696 | 255 | 1288 | 36 | 2 | 3 |
| 694 | 9411697 | 174 | 806 | 15 | 6 | 2 |
| 695 | 9411698 | 323 | 1481 | 27 | 0 | 3 |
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
| 720 | 9411723 | 260 | 1000 | 24 | 5 | 4 |
| 721 | 9411724 | 254 | 1064 | 14 | 3 | 3 |
| 722 | 9411725 | 189 | 727 | 19 | 0 | 3 |
| 723 | 9411726 | 247 | 945 | 12 | 5 | 4 |
| 724 | 9411727 | 190 | 434 | 16 | 5 | 3 |
| 725 | 9411728 | 227 | 1104 | 19 | 8 | 1 |
| 726 | 9411729 | 212 | 690 | 20 | 5 | 3 |
| 727 | 9411730 | 234 | 776 | 20 | 4 | 3 |
| 728 | 9411731 | 288 | 1179 | 35 | 2 | 2 |
| 729 | 9411732 | 246 | 1085 | 22 | 1 | 2 |
| 730 | 9411733 | 219 | 943 | 27 | 3 | 2 |
| 731 | 9411734 | 252 | 1167 | 22 | 5 | 2 |
| 732 | 9411735 | 175 | 702 | 13 | 0 | 2 |
| 733 | 9411736 | 263 | 1288 | 25 | 7 | 3 |
| 734 | 9411737 | 253 | 1155 | 15 | 6 | 3 |
| 735 | 9411738 | 218 | 970 | 14 | 4 | 3 |
| 736 | 9411739 | 360 | 1542 | 41 | 0 | 6 |
| 737 | 9411740 | 390 | 1679 | 27 | 2 | 4 |
| 738 | 9411741 | 368 | 1221 | 40 | 0 | 6 |
| 739 | 9411742 | 293 | 1235 | 26 | 0 | 4 |
| 740 | 9411743 | 235 | 951 | 24 | 0 | 2 |
| 741 | 9411744 | 226 | 914 | 24 | 7 | 4 |
| 742 | 9411745 | 284 | 1046 | 31 | 2 | 4 |
| 743 | 9411746 | 220 | 1011 | 17 | 4 | 3 |
| 744 | 9411747 | 241 | 1140 | 23 | 4 | 2 |
| 745 | 9411748 | 277 | 1041 | 32 | 4 | 4 |
| 746 | 9411749 | 231 | 704 | 21 | 1 | 4 |
| 747 | 9411750 | 236 | 1034 | 30 | 2 | 3 |
| 748 | 9411751 | 229 | 959 | 22 | 2 | 1 |
| 749 | 9411752 | 195 | 794 | 13 | 3 | 2 |
| 750 | 9411753 | 266 | 1243 | 29 | 3 | 3 |
| 751 | 9411754 | 362 | 1301 | 29 | 1 | 4 |
| 752 | 9411755 | 252 | 1052 | 21 | 1 | 2 |
| 753 | 9411756 | 227 | 869 | 15 | 1 | 2 |
| 754 | 9411757 | 272 | 1158 | 34 | 4 | 3 |
| 755 | 9411758 | 235 | 872 | 24 | 1 | 5 |
| 756 | 9411759 | 251 | 1106 | 25 | 2 | 3 |
| 757 | 9411760 | 294 | 1197 | 25 | 2 | 5 |
| 758 | 9411761 | 268 | 1275 | 35 | 4 | 3 |
| 759 | 9411762 | 328 | 1507 | 48 | 5 | 3 |
| 760 | 9411763 | 330 | 1525 | 36 | 2 | 3 |
| 761 | 9411764 | 241 | 1106 | 31 | 4 | 5 |
| 762 | 9411765 | 251 | 1125 | 29 | 4 | 3 |
| 763 | 9411766 | 226 | 1051 | 25 | 1 | 2 |
| 764 | 9411767 | 297 | 1253 | 52 | 7 | 6 |
| 765 | 9411768 | 234 | 1034 | 31 | 5 | 5 |
| 766 | 9411769 | 277 | 1257 | 39 | 5 | 1 |
| 767 | 9411770 | 308 | 1574 | 22 | 4 | 0 |
| 768 | 9411771 | 292 | 1605 | 32 | 3 | 3 |
| 769 | 9411772 | 348 | 1597 | 35 | 3 | 4 |
| 770 | 9411773 | 195 | 707 | 10 | 7 | 1 |
| 771 | 9411774 | 274 | 1090 | 25 | 2 | 4 |
| 772 | 9411775 | 177 | 559 | 15 | 7 | 2 |
| 773 | 9411776 | 265 | 1267 | 34 | 4 | 3 |
| 774 | 9411777 | 174 | 673 | 10 | 2 | 0 |
| 775 | 9411778 | 259 | 1180 | 30 | 5 | 2 |
| 776 | 9411779 | 219 | 779 | 21 | 1 | 2 |
| 777 | 9411780 | 305 | 1375 | 39 | 4 | 5 |
| 778 | 9411781 | 328 | 1479 | 39 | 3 | 4 |
| 779 | 9411782 | 207 | 826 | 23 | 1 | 4 |
| 780 | 9411783 | 236 | 881 | 24 | 4 | 2 |
| 781 | 9411784 | 255 | 1300 | 32 | 2 | 5 |
| 782 | 9411785 | 287 | 1549 | 13 | 4 | 1 |
| 783 | 9411786 | 248 | 1001 | 19 | 6 | 5 |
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
| 808 | 9411811 | 313 | 954 | 29 | 0 | 5 |
| 809 | 9411812 | 243 | 1282 | 18 | 7 | 2 |
| 810 | 9411813 | 236 | 801 | 23 | 3 | 2 |
| 811 | 9411814 | 229 | 1040 | 19 | 4 | 5 |
| 812 | 9411815 | 387 | 1893 | 42 | 1 | 5 |
| 813 | 9411816 | 234 | 1056 | 35 | 8 | 4 |
| 814 | 9411817 | 236 | 1030 | 22 | 4 | 4 |
| 815 | 9411818 | 278 | 1002 | 31 | 7 | 3 |
| 816 | 9411819 | 222 | 787 | 15 | 4 | 3 |
| 817 | 9411820 | 249 | 1133 | 30 | 1 | 3 |
| 818 | 9411821 | 310 | 1126 | 32 | 2 | 4 |
| 819 | 9411822 | 315 | 1163 | 24 | 2 | 5 |
| 820 | 9411823 | 272 | 1234 | 31 | 2 | 6 |
| 821 | 9411824 | 236 | 1082 | 22 | 1 | 1 |
| 822 | 9411825 | 302 | 1463 | 35 | 5 | 4 |
| 823 | 9411826 | 243 | 1090 | 25 | 1 | 3 |
| 824 | 9411827 | 310 | 1344 | 39 | 2 | 4 |
| 825 | 9411828 | 361 | 1483 | 48 | 4 | 3 |
| 826 | 9411829 | 256 | 996 | 24 | 1 | 6 |
| 827 | 9411830 | 295 | 1299 | 23 | 2 | 1 |
| 828 | 9411831 | 251 | 1132 | 23 | 0 | 4 |
| 829 | 9411832 | 263 | 1423 | 34 | 5 | 4 |
| 830 | 9411833 | 271 | 924 | 39 | 0 | 4 |
| 831 | 9411834 | 361 | 1975 | 48 | 6 | 4 |
| 832 | 9411835 | 299 | 1043 | 17 | 3 | 1 |
| 833 | 9411836 | 267 | 1200 | 25 | 1 | 2 |
| 834 | 9411837 | 269 | 1498 | 30 | 1 | 4 |
| 835 | 9411838 | 259 | 796 | 16 | 3 | 3 |
| 836 | 9411839 | 303 | 1520 | 32 | 5 | 4 |
| 837 | 9411840 | 217 | 814 | 11 | 1 | 1 |
| 838 | 9411841 | 261 | 948 | 28 | 2 | 2 |
| 839 | 9411842 | 286 | 1215 | 31 | 10 | 5 |
| 840 | 9411843 | 389 | 1802 | 44 | 0 | 5 |
| 841 | 9411844 | 232 | 1052 | 24 | 1 | 1 |
| 842 | 9411845 | 258 | 1152 | 40 | 5 | 4 |
| 843 | 9411846 | 402 | 1356 | 22 | 2 | 5 |
| 844 | 9411847 | 254 | 1113 | 41 | 1 | 5 |
| 845 | 9411848 | 243 | 836 | 21 | 0 | 4 |
| 846 | 9411849 | 241 | 984 | 30 | 2 | 4 |
| 847 | 9411850 | 182 | 591 | 26 | 2 | 3 |
| 848 | 9411851 | 179 | 835 | 23 | 5 | 2 |
| 849 | 9411852 | 217 | 914 | 23 | 2 | 3 |
| 850 | 9411853 | 261 | 1060 | 33 | 1 | 3 |
| 851 | 9411854 | 217 | 1030 | 26 | 6 | 3 |
| 852 | 9411855 | 261 | 1156 | 33 | 2 | 3 |
| 853 | 9411856 | 269 | 1340 | 45 | 5 | 3 |
| 854 | 9411857 | 240 | 1016 | 31 | 2 | 3 |
| 855 | 9411858 | 287 | 1247 | 31 | 4 | 4 |
| 856 | 9411859 | 272 | 1327 | 24 | 4 | 3 |
| 857 | 9411860 | 302 | 1465 | 35 | 2 | 1 |
| 858 | 9411861 | 225 | 1254 | 19 | 8 | 3 |
| 859 | 9411862 | 264 | 871 | 20 | 2 | 2 |
| 860 | 9411863 | 227 | 1229 | 22 | 3 | 3 |
| 861 | 9411864 | 377 | 1852 | 45 | 6 | 3 |
| 862 | 9411865 | 216 | 1047 | 25 | 4 | 3 |
| 863 | 9411866 | 180 | 811 | 17 | 3 | 1 |
| 864 | 9411867 | 277 | 1194 | 42 | 3 | 5 |
| 865 | 9411868 | 333 | 1456 | 34 | 4 | 4 |
| 866 | 9411869 | 500 | 2905 | 41 | 6 | 3 |
| 867 | 9411870 | 212 | 722 | 13 | 1 | 3 |
| 868 | 9411871 | 242 | 1276 | 28 | 4 | 3 |
| 869 | 9411872 | 210 | 1112 | 21 | 1 | 2 |
| 870 | 9411873 | 236 | 885 | 33 | 1 | 5 |
| 871 | 9411874 | 283 | 1271 | 41 | 3 | 3 |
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
| 896 | 9411899 | 292 | 1419 | 30 | 5 | 4 |
| 897 | 9411900 | 312 | 1288 | 34 | 4 | 5 |
| 898 | 9411901 | 439 | 2036 | 47 | 9 | 4 |
| 899 | 9411902 | 267 | 1135 | 34 | 6 | 4 |
| 900 | 9411903 | 202 | 1007 | 19 | 4 | 2 |
| 901 | 9411904 | 349 | 1356 | 42 | 4 | 3 |
| 902 | 9411905 | 219 | 783 | 20 | 3 | 3 |
| 903 | 9411906 | 201 | 924 | 19 | 2 | 2 |
| 904 | 9411907 | 220 | 612 | 14 | 4 | 2 |
| 905 | 9411908 | 176 | 662 | 15 | 4 | 4 |
| 906 | 9411909 | 254 | 1126 | 37 | 6 | 5 |
| 907 | 9411910 | 232 | 900 | 28 | 3 | 4 |
| 908 | 9411911 | 287 | 1367 | 26 | 0 | 3 |
| 909 | 9411912 | 270 | 1092 | 40 | 6 | 5 |
| 910 | 9411913 | 291 | 1232 | 13 | 3 | 3 |
| 911 | 9411914 | 258 | 1444 | 39 | 2 | 3 |
| 912 | 9411915 | 265 | 1088 | 42 | 2 | 5 |
| 913 | 9411916 | 312 | 1278 | 32 | 8 | 3 |
| 914 | 9411917 | 268 | 864 | 19 | 4 | 5 |
| 915 | 9411918 | 300 | 1085 | 38 | 2 | 6 |
| 916 | 9411919 | 219 | 756 | 15 | 2 | 3 |
| 917 | 9411920 | 267 | 1424 | 27 | 2 | 4 |
| 918 | 9411921 | 240 | 1020 | 21 | 1 | 3 |
| 919 | 9411922 | 294 | 1059 | 36 | 3 | 5 |
| 920 | 9411923 | 281 | 1119 | 39 | 0 | 3 |
| 921 | 9411924 | 235 | 801 | 20 | 1 | 2 |
| 922 | 9411925 | 311 | 1156 | 31 | 1 | 4 |
| 923 | 9411926 | 196 | 719 | 15 | 1 | 3 |
| 924 | 9411927 | 249 | 1022 | 27 | 5 | 2 |
| 925 | 9411928 | 192 | 857 | 16 | 0 | 1 |
| 926 | 9411929 | 260 | 1335 | 24 | 2 | 4 |
| 927 | 9411930 | 295 | 1221 | 41 | 3 | 3 |
| 928 | 9411931 | 401 | 2243 | 58 | 0 | 4 |
| 929 | 9411932 | 306 | 1164 | 32 | 2 | 5 |
| 930 | 9411933 | 222 | 879 | 15 | 1 | 1 |
| 931 | 9411934 | 192 | 852 | 18 | 5 | 3 |
| 932 | 9411935 | 263 | 962 | 33 | 1 | 3 |
| 933 | 9411936 | 382 | 1732 | 57 | 5 | 6 |
| 934 | 9411937 | 263 | 973 | 23 | 3 | 2 |
| 935 | 9411938 | 217 | 995 | 29 | 3 | 3 |
| 936 | 9411939 | 256 | 1010 | 21 | 6 | 3 |
| 937 | 9411940 | 228 | 1084 | 32 | 5 | 0 |
| 938 | 9411941 | 252 | 987 | 26 | 2 | 3 |
| 939 | 9411942 | 239 | 1124 | 31 | 3 | 2 |
| 940 | 9411943 | 193 | 809 | 18 | 3 | 3 |
| 941 | 9411944 | 224 | 1101 | 26 | 5 | 3 |
| 942 | 9411945 | 204 | 896 | 19 | 3 | 2 |
| 943 | 9411946 | 341 | 1776 | 46 | 5 | 3 |
| 944 | 9411947 | 252 | 1047 | 15 | 7 | 3 |
| 945 | 9411948 | 295 | 1137 | 29 | 8 | 3 |
| 946 | 9411949 | 190 | 812 | 20 | 2 | 2 |
| 947 | 9411950 | 227 | 993 | 14 | 2 | 3 |
| 948 | 9411951 | 288 | 1401 | 30 | 2 | 4 |
| 949 | 9411952 | 284 | 1427 | 31 | 4 | 3 |
| 950 | 9411953 | 243 | 987 | 35 | 4 | 3 |
| 951 | 9411954 | 249 | 1332 | 25 | 2 | 0 |
| 952 | 9411955 | 196 | 821 | 15 | 5 | 2 |
| 953 | 9411956 | 257 | 1171 | 34 | 2 | 5 |
| 954 | 9411957 | 221 | 1013 | 20 | 1 | 3 |
| 955 | 9411958 | 237 | 1037 | 26 | 6 | 3 |
| 956 | 9411959 | 207 | 943 | 18 | 5 | 5 |
| 957 | 9411960 | 262 | 1254 | 24 | 2 | 3 |
| 958 | 9411961 | 213 | 832 | 19 | 4 | 3 |
| 959 | 9411962 | 296 | 1246 | 38 | 6 | 3 |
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
| 984 | 9411987 | 247 | 1082 | 33 | 8 | 3 |
| 985 | 9411988 | 198 | 907 | 25 | 5 | 4 |
| 986 | 9411989 | 227 | 1065 | 19 | 5 | 5 |
| 987 | 9411990 | 191 | 599 | 16 | 4 | 3 |
| 988 | 9411991 | 300 | 1340 | 30 | 9 | 4 |
| 989 | 9411992 | 211 | 757 | 21 | 5 | 5 |
| 990 | 9411993 | 233 | 955 | 15 | 1 | 5 |
| 991 | 9411994 | 218 | 856 | 17 | 2 | 4 |
| 992 | 9411995 | 417 | 1771 | 39 | 5 | 4 |
| 993 | 9411996 | 297 | 1146 | 32 | 3 | 5 |
| 994 | 9411997 | 233 | 761 | 28 | 0 | 2 |
| 995 | 9411998 | 261 | 1213 | 33 | 6 | 4 |
| 996 | 9411999 | 235 | 1038 | 20 | 2 | 4 |
| 997 | 9412000 | 238 | 606 | 10 | 2 | 4 |
| 998 | 9412001 | 226 | 959 | 20 | 7 | 3 |
| 999 | 9412002 | 461 | 2333 | 44 | 2 | 4 |
| 1000 | 9412003 | 416 | 1597 | 34 | 6 | 4 |
| 1001 | 9412004 | 202 | 949 | 8 | 3 | 4 |
| 1002 | 9412005 | 335 | 1215 | 29 | 3 | 5 |
| 1003 | 9412006 | 263 | 1105 | 16 | 2 | 5 |
| 1004 | 9412007 | 281 | 828 | 33 | 2 | 5 |
| 1005 | 9412008 | 196 | 923 | 18 | 5 | 3 |
| 1006 | 9412009 | 312 | 1128 | 28 | 1 | 6 |
| 1007 | 9412010 | 175 | 605 | 16 | 5 | 2 |
| 1008 | 9412011 | 273 | 1310 | 26 | 4 | 2 |
| 1009 | 9412012 | 277 | 1044 | 28 | 1 | 3 |
| 1010 | 9412013 | 279 | 1244 | 36 | 2 | 4 |
| 1011 | 9412014 | 190 | 833 | 17 | 1 | 4 |
| 1012 | 9412015 | 339 | 1462 | 38 | 2 | 4 |
| 1013 | 9412016 | 305 | 1491 | 36 | 1 | 2 |
| 1014 | 9412017 | 239 | 1016 | 13 | 5 | 4 |
| 1015 | 9412018 | 201 | 763 | 20 | 2 | 5 |
| 1016 | 9412019 | 181 | 749 | 21 | 1 | 3 |
| 1017 | 9412020 | 256 | 1154 | 34 | 1 | 4 |
| 1018 | 9412021 | 226 | 949 | 23 | 2 | 2 |
| 1019 | 9412022 | 259 | 1569 | 23 | 1 | 0 |
| 1020 | 9412023 | 324 | 1277 | 41 | 1 | 5 |
| 1021 | 9412024 | 246 | 886 | 22 | 0 | 5 |
| 1022 | 9412025 | 209 | 929 | 23 | 2 | 2 |
| 1023 | 9412026 | 305 | 1182 | 41 | 2 | 4 |
| 1024 | 9412027 | 230 | 1102 | 29 | 4 | 3 |
| 1025 | 9412028 | 263 | 1173 | 36 | 5 | 5 |
| 1026 | 9412029 | 281 | 1319 | 34 | 6 | 3 |
| 1027 | 9412030 | 278 | 1041 | 22 | 3 | 2 |
| 1028 | 9412031 | 192 | 570 | 14 | 2 | 2 |
| 1029 | 9412032 | 259 | 1018 | 31 | 2 | 4 |
| 1030 | 9412033 | 232 | 1225 | 29 | 1 | 4 |
| 1031 | 9412034 | 239 | 1039 | 29 | 6 | 3 |
| 1032 | 9412035 | 224 | 934 | 16 | 4 | 4 |
| 1033 | 9412036 | 227 | 918 | 15 | 11 | 3 |
| 1034 | 9412037 | 330 | 1578 | 28 | 2 | 2 |
| 1035 | 9412038 | 323 | 1442 | 41 | 7 | 3 |
| 1036 | 9412039 | 237 | 1028 | 19 | 4 | 5 |
| 1037 | 9412040 | 223 | 1329 | 28 | 2 | 3 |
| 1038 | 9412041 | 245 | 1211 | 33 | 0 | 4 |
| 1039 | 9412042 | 393 | 1974 | 30 | 6 | 5 |
| 1040 | 9412043 | 278 | 1353 | 37 | 5 | 5 |
| 1041 | 9412044 | 291 | 1611 | 34 | 2 | 1 |
| 1042 | 9412045 | 215 | 1033 | 20 | 1 | 3 |
| 1043 | 9412046 | 251 | 1282 | 26 | 3 | 3 |
| 1044 | 9412047 | 335 | 1861 | 22 | 1 | 2 |
| 1045 | 9412048 | 289 | 1192 | 32 | 5 | 4 |
| 1046 | 9412049 | 352 | 1784 | 41 | 5 | 3 |
| 1047 | 9412050 | 260 | 1096 | 26 | 5 | 4 |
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
| 1072 | 9412075 | 319 | 1257 | 32 | 6 | 4 |
| 1073 | 9412076 | 303 | 994 | 43 | 3 | 4 |
| 1074 | 9412077 | 178 | 614 | 11 | 0 | 3 |
| 1075 | 9412078 | 301 | 1457 | 36 | 1 | 4 |
| 1076 | 9412079 | 206 | 756 | 16 | 7 | 2 |
| 1077 | 9412080 | 213 | 901 | 27 | 4 | 2 |
| 1078 | 9412081 | 250 | 788 | 14 | 2 | 2 |
| 1079 | 9412082 | 166 | 806 | 26 | 1 | 2 |
| 1080 | 9412083 | 194 | 775 | 17 | 4 | 1 |
| 1081 | 9412084 | 253 | 923 | 38 | 1 | 5 |
| 1082 | 9412085 | 258 | 938 | 12 | 6 | 3 |
| 1083 | 9412086 | 248 | 948 | 31 | 4 | 4 |
| 1084 | 9412087 | 184 | 648 | 20 | 2 | 4 |
| 1085 | 9412088 | 265 | 1096 | 29 | 5 | 5 |
| 1086 | 9412089 | 207 | 822 | 16 | 3 | 3 |
| 1087 | 9412090 | 291 | 1420 | 31 | 0 | 2 |
| 1088 | 9412091 | 246 | 921 | 30 | 3 | 4 |
| 1089 | 9412092 | 280 | 1190 | 28 | 3 | 4 |
| 1090 | 9412093 | 272 | 1276 | 17 | 7 | 3 |
| 1091 | 9412094 | 500 | 2014 | 47 | 2 | 6 |
| 1092 | 9412095 | 269 | 1235 | 46 | 1 | 4 |
| 1093 | 9412096 | 388 | 1652 | 50 | 0 | 4 |
| 1094 | 9412097 | 204 | 870 | 15 | 4 | 2 |
| 1095 | 9412098 | 255 | 1132 | 14 | 2 | 4 |
| 1096 | 9412099 | 230 | 810 | 27 | 0 | 5 |
| 1097 | 9412100 | 238 | 1330 | 27 | 4 | 2 |
| 1098 | 9412101 | 198 | 690 | 23 | 2 | 3 |
| 1099 | 9412102 | 270 | 1303 | 23 | 5 | 3 |
| 1100 | 9412103 | 209 | 735 | 20 | 1 | 4 |
| 1101 | 9412104 | 221 | 906 | 29 | 2 | 4 |
| 1102 | 9412105 | 263 | 1049 | 23 | 4 | 5 |
| 1103 | 9412106 | 253 | 1214 | 18 | 0 | 1 |
| 1104 | 9412107 | 283 | 1239 | 37 | 5 | 5 |
| 1105 | 9412108 | 249 | 1004 | 26 | 4 | 4 |
| 1106 | 9412109 | 195 | 840 | 14 | 1 | 1 |
| 1107 | 9412110 | 209 | 1148 | 14 | 8 | 2 |
| 1108 | 9412111 | 213 | 775 | 23 | 4 | 3 |
| 1109 | 9412112 | 209 | 1053 | 21 | 1 | 3 |
| 1110 | 9412113 | 259 | 1140 | 30 | 1 | 3 |
| 1111 | 9412114 | 300 | 918 | 33 | 2 | 5 |
| 1112 | 9412115 | 153 | 427 | 8 | 3 | 3 |
| 1113 | 9412116 | 223 | 896 | 24 | 1 | 3 |
| 1114 | 9412117 | 218 | 1022 | 24 | 1 | 3 |
| 1115 | 9412118 | 174 | 640 | 11 | 4 | 2 |
| 1116 | 9412119 | 250 | 1174 | 34 | 7 | 4 |
| 1117 | 9412120 | 205 | 893 | 15 | 7 | 3 |
| 1118 | 9412121 | 206 | 1147 | 25 | 5 | 2 |
| 1119 | 9412122 | 216 | 1022 | 34 | 3 | 4 |
| 1120 | 9412123 | 300 | 1604 | 27 | 7 | 1 |
| 1121 | 9412124 | 230 | 1078 | 32 | 3 | 3 |
| 1122 | 9412125 | 232 | 1156 | 16 | 3 | 2 |
| 1123 | 9412126 | 224 | 997 | 31 | 6 | 3 |
| 1124 | 9412127 | 325 | 1791 | 39 | 4 | 3 |
| 1125 | 9412128 | 232 | 1190 | 21 | 3 | 3 |
| 1126 | 9412129 | 208 | 986 | 18 | 3 | 3 |
| 1127 | 9412130 | 247 | 1387 | 28 | 3 | 1 |
| 1128 | 9412131 | 379 | 1868 | 44 | 3 | 4 |
| 1129 | 9412132 | 290 | 1345 | 30 | 4 | 3 |
| 1130 | 9412133 | 184 | 805 | 25 | 3 | 2 |
| 1131 | 9412134 | 328 | 1447 | 27 | 5 | 5 |
| 1132 | 9412135 | 235 | 1239 | 28 | 1 | 4 |
| 1133 | 9412136 | 213 | 822 | 13 | 1 | 2 |
| 1134 | 9412137 | 309 | 1290 | 39 | 2 | 2 |
| 1135 | 9412138 | 203 | 901 | 21 | 3 | 3 |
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
| 1160 | 9412163 | 182 | 771 | 21 | 6 | 3 |
| 1161 | 9412164 | 186 | 735 | 14 | 5 | 1 |
| 1162 | 9412165 | 203 | 867 | 11 | 4 | 2 |
| 1163 | 9412166 | 187 | 569 | 11 | 8 | 2 |
| 1164 | 9412167 | 160 | 670 | 16 | 2 | 3 |
| 1165 | 9412168 | 420 | 1780 | 55 | 9 | 5 |
| 1166 | 9412169 | 194 | 590 | 14 | 3 | 4 |
| 1167 | 9412170 | 494 | 1754 | 38 | 3 | 5 |
| 1168 | 9412171 | 305 | 1234 | 29 | 2 | 5 |
| 1169 | 9412172 | 201 | 733 | 18 | 2 | 5 |
| 1170 | 9412173 | 265 | 1169 | 24 | 2 | 3 |
| 1171 | 9412174 | 354 | 1519 | 45 | 2 | 5 |
| 1172 | 9412175 | 248 | 1088 | 34 | 0 | 3 |
| 1173 | 9412176 | 288 | 1101 | 26 | 4 | 2 |
| 1174 | 9412177 | 224 | 1046 | 19 | 3 | 2 |
| 1175 | 9412178 | 240 | 1038 | 25 | 1 | 4 |
| 1176 | 9412179 | 242 | 1129 | 16 | 2 | 3 |
| 1177 | 9412180 | 335 | 1322 | 28 | 4 | 5 |
| 1178 | 9412181 | 162 | 576 | 10 | 1 | 3 |
| 1179 | 9412182 | 207 | 712 | 16 | 5 | 3 |
| 1180 | 9412183 | 200 | 687 | 6 | 1 | 3 |
| 1181 | 9412184 | 237 | 793 | 33 | 1 | 3 |
| 1182 | 9412185 | 175 | 690 | 9 | 1 | 2 |
| 1183 | 9412186 | 259 | 1094 | 31 | 2 | 4 |
| 1184 | 9412187 | 173 | 693 | 13 | 3 | 2 |
| 1185 | 9412188 | 167 | 797 | 14 | 3 | 1 |
| 1186 | 9412189 | 307 | 1263 | 44 | 3 | 5 |
| 1187 | 9412190 | 294 | 1089 | 31 | 0 | 4 |
| 1188 | 9412191 | 237 | 916 | 20 | 2 | 3 |
| 1189 | 9412192 | 453 | 1511 | 43 | 3 | 7 |
| 1190 | 9412193 | 237 | 1082 | 34 | 8 | 3 |
| 1191 | 9412194 | 393 | 1435 | 41 | 1 | 5 |
| 1192 | 9412195 | 238 | 1325 | 38 | 2 | 2 |
| 1193 | 9412196 | 233 | 1032 | 30 | 2 | 1 |
| 1194 | 9412197 | 373 | 1405 | 34 | 2 | 4 |
| 1195 | 9412198 | 257 | 1263 | 24 | 3 | 1 |
| 1196 | 9412199 | 299 | 945 | 32 | 1 | 5 |
| 1197 | 9412200 | 272 | 1300 | 31 | 0 | 2 |
| 1198 | 9412201 | 299 | 1373 | 37 | 7 | 4 |
| 1199 | 9412202 | 278 | 1197 | 38 | 3 | 2 |
| 1200 | 9412203 | 255 | 1236 | 32 | 4 | 5 |
| 1201 | 9412204 | 258 | 1020 | 24 | 2 | 3 |
| 1202 | 9412205 | 304 | 1376 | 35 | 1 | 4 |
| 1203 | 9412206 | 208 | 863 | 21 | 4 | 1 |
| 1204 | 9412207 | 234 | 1079 | 26 | 5 | 1 |
| 1205 | 9412208 | 422 | 2143 | 65 | 9 | 4 |
| 1206 | 9412209 | 243 | 1298 | 27 | 2 | 3 |
| 1207 | 9412210 | 263 | 1390 | 44 | 3 | 6 |
| 1208 | 9412211 | 366 | 1840 | 38 | 4 | 3 |
| 1209 | 9412212 | 254 | 869 | 23 | 8 | 1 |
| 1210 | 9412213 | 184 | 903 | 18 | 2 | 3 |
| 1211 | 9412214 | 232 | 927 | 18 | 9 | 3 |
| 1212 | 9412215 | 305 | 1276 | 51 | 2 | 3 |
| 1213 | 9412216 | 295 | 1480 | 38 | 6 | 3 |
| 1214 | 9412217 | 311 | 1639 | 36 | 1 | 4 |
| 1215 | 9412218 | 240 | 1197 | 26 | 2 | 3 |
| 1216 | 9412219 | 238 | 1333 | 20 | 3 | 3 |
| 1217 | 9412220 | 297 | 1402 | 24 | 5 | 3 |
| 1218 | 9412221 | 188 | 813 | 11 | 5 | 2 |
| 1219 | 9412222 | 335 | 1618 | 36 | 2 | 3 |
| 1220 | 9412223 | 187 | 880 | 23 | 5 | 3 |
| 1221 | 9412224 | 231 | 696 | 18 | 0 | 4 |
| 1222 | 9412225 | 199 | 781 | 8 | 6 | 4 |
| 1223 | 9412226 | 273 | 1177 | 27 | 1 | 3 |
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
| 1248 | 9412251 | 275 | 1220 | 28 | 5 | 3 |
| 1249 | 9412252 | 300 | 1265 | 29 | 7 | 4 |
| 1250 | 9412253 | 266 | 1314 | 33 | 3 | 4 |
| 1251 | 9412254 | 231 | 1042 | 18 | 5 | 3 |
| 1252 | 9412255 | 327 | 1490 | 25 | 9 | 2 |
| 1253 | 9412256 | 199 | 684 | 11 | 3 | 2 |
| 1254 | 9412257 | 233 | 1121 | 27 | 5 | 3 |
| 1255 | 9412258 | 164 | 678 | 16 | 5 | 1 |
| 1256 | 9412259 | 230 | 915 | 24 | 1 | 3 |
| 1257 | 9412260 | 296 | 1488 | 32 | 1 | 5 |
| 1258 | 9412261 | 230 | 918 | 24 | 3 | 2 |
| 1259 | 9412262 | 352 | 1422 | 42 | 2 | 5 |
| 1260 | 9412263 | 270 | 1115 | 30 | 2 | 4 |
| 1261 | 9412264 | 335 | 1455 | 25 | 4 | 5 |
| 1262 | 9412265 | 284 | 1066 | 23 | 1 | 4 |
| 1263 | 9412266 | 228 | 744 | 23 | 1 | 3 |
| 1264 | 9412267 | 247 | 1219 | 14 | 1 | 3 |
| 1265 | 9412268 | 311 | 1140 | 30 | 1 | 3 |
| 1266 | 9412269 | 202 | 769 | 26 | 4 | 4 |
| 1267 | 9412270 | 276 | 1129 | 22 | 4 | 4 |
| 1268 | 9412271 | 272 | 1070 | 31 | 1 | 4 |
| 1269 | 9412272 | 212 | 803 | 17 | 8 | 2 |
| 1270 | 9412273 | 239 | 1249 | 19 | 8 | 4 |
| 1271 | 9412274 | 216 | 950 | 17 | 6 | 5 |
| 1272 | 9412275 | 309 | 1575 | 33 | 6 | 2 |
| 1273 | 9412276 | 252 | 1135 | 30 | 2 | 5 |
| 1274 | 9412277 | 223 | 1066 | 16 | 1 | 3 |
| 1275 | 9412278 | 202 | 742 | 21 | 2 | 3 |
| 1276 | 9412279 | 288 | 1138 | 36 | 9 | 3 |
| 1277 | 9412280 | 198 | 981 | 25 | 3 | 1 |
| 1278 | 9412281 | 230 | 1032 | 28 | 1 | 5 |
| 1279 | 9412282 | 233 | 946 | 24 | 4 | 2 |
| 1280 | 9412283 | 232 | 1002 | 21 | 3 | 3 |
| 1281 | 9412284 | 260 | 1270 | 30 | 5 | 4 |
| 1282 | 9412285 | 334 | 1258 | 37 | 3 | 4 |
| 1283 | 9412286 | 245 | 1071 | 25 | 3 | 5 |
| 1284 | 9412287 | 252 | 836 | 26 | 2 | 5 |
| 1285 | 9412288 | 200 | 973 | 24 | 2 | 3 |
| 1286 | 9412289 | 205 | 683 | 20 | 2 | 4 |
| 1287 | 9412290 | 214 | 688 | 14 | 1 | 4 |
| 1288 | 9412291 | 204 | 784 | 29 | 8 | 4 |
| 1289 | 9412292 | 195 | 1002 | 30 | 1 | 2 |
| 1290 | 9412293 | 222 | 1173 | 23 | 3 | 2 |
| 1291 | 9412294 | 254 | 1153 | 42 | 5 | 4 |
| 1292 | 9412295 | 282 | 1156 | 38 | 2 | 3 |
| 1293 | 9412296 | 219 | 1026 | 39 | 2 | 2 |
| 1294 | 9412297 | 268 | 1311 | 29 | 7 | 2 |
| 1295 | 9412298 | 225 | 940 | 20 | 3 | 3 |
| 1296 | 9412299 | 214 | 989 | 18 | 3 | 1 |
| 1297 | 9412300 | 181 | 886 | 25 | 2 | 0 |
| 1298 | 9412301 | 316 | 1333 | 26 | 4 | 2 |
| 1299 | 9412302 | 201 | 841 | 17 | 5 | 3 |
| 1300 | 9412303 | 232 | 1040 | 22 | 1 | 2 |
| 1301 | 9412304 | 274 | 1574 | 22 | 3 | 3 |
| 1302 | 9412305 | 225 | 1111 | 26 | 5 | 3 |
| 1303 | 9412306 | 248 | 1333 | 29 | 1 | 3 |
| 1304 | 9412307 | 288 | 1163 | 25 | 6 | 5 |
| 1305 | 9412308 | 274 | 1310 | 20 | 4 | 3 |
| 1306 | 9412309 | 284 | 1190 | 14 | 6 | 3 |
| 1307 | 9412310 | 268 | 1262 | 25 | 9 | 3 |
| 1308 | 9412311 | 256 | 1022 | 26 | 3 | 2 |
| 1309 | 9412312 | 198 | 813 | 9 | 4 | 3 |
| 1310 | 9412313 | 283 | 915 | 35 | 5 | 4 |
| 1311 | 9412314 | 289 | 1452 | 20 | 2 | 2 |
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
| 1336 | 9412339 | 226 | 1023 | 23 | 4 | 2 |
| 1337 | 9412340 | 354 | 1559 | 36 | 3 | 6 |
| 1338 | 9412341 | 265 | 1029 | 28 | 4 | 2 |
| 1339 | 9412342 | 194 | 595 | 21 | 4 | 3 |
| 1340 | 9412343 | 182 | 751 | 21 | 2 | 2 |
| 1341 | 9412344 | 228 | 1040 | 24 | 6 | 5 |
| 1342 | 9412345 | 261 | 987 | 32 | 5 | 3 |
| 1343 | 9412346 | 258 | 1265 | 29 | 3 | 4 |
| 1344 | 9412347 | 214 | 761 | 15 | 3 | 2 |
| 1345 | 9412348 | 214 | 857 | 27 | 0 | 4 |
| 1346 | 9412349 | 263 | 1016 | 24 | 1 | 4 |
| 1347 | 9412350 | 240 | 1049 | 23 | 4 | 3 |
| 1348 | 9412351 | 333 | 1371 | 21 | 2 | 5 |
| 1349 | 9412352 | 277 | 863 | 20 | 5 | 3 |
| 1350 | 9412353 | 242 | 938 | 29 | 3 | 4 |
| 1351 | 9412354 | 262 | 1098 | 26 | 7 | 2 |
| 1352 | 9412355 | 240 | 1099 | 32 | 4 | 4 |
| 1353 | 9412356 | 324 | 1114 | 21 | 2 | 3 |
| 1354 | 9412357 | 279 | 1191 | 28 | 1 | 5 |
| 1355 | 9412358 | 208 | 719 | 30 | 2 | 3 |
| 1356 | 9412359 | 211 | 839 | 23 | 3 | 4 |
| 1357 | 9412360 | 276 | 867 | 25 | 2 | 5 |
| 1358 | 9412361 | 310 | 1311 | 23 | 3 | 3 |
| 1359 | 9412362 | 287 | 1133 | 26 | 1 | 3 |
| 1360 | 9412363 | 195 | 846 | 20 | 2 | 4 |
| 1361 | 9412364 | 232 | 841 | 20 | 3 | 4 |
| 1362 | 9412365 | 374 | 1457 | 45 | 2 | 6 |
| 1363 | 9412366 | 217 | 787 | 14 | 2 | 5 |
| 1364 | 9412367 | 251 | 1150 | 23 | 4 | 1 |
| 1365 | 9412368 | 248 | 1223 | 22 | 0 | 2 |
| 1366 | 9412369 | 350 | 1598 | 39 | 8 | 4 |
| 1367 | 9412370 | 207 | 700 | 19 | 3 | 4 |
| 1368 | 9412371 | 215 | 932 | 17 | 2 | 3 |
| 1369 | 9412372 | 236 | 962 | 23 | 1 | 4 |
| 1370 | 9412373 | 220 | 906 | 25 | 2 | 3 |
| 1371 | 9412374 | 258 | 804 | 29 | 4 | 4 |
| 1372 | 9412375 | 160 | 449 | 11 | 0 | 2 |
| 1373 | 9412376 | 262 | 1100 | 33 | 5 | 4 |
| 1374 | 9412377 | 205 | 992 | 24 | 5 | 1 |
| 1375 | 9412378 | 253 | 1073 | 18 | 4 | 1 |
| 1376 | 9412379 | 280 | 1298 | 43 | 3 | 1 |
| 1377 | 9412380 | 290 | 1735 | 56 | 2 | 5 |
| 1378 | 9412381 | 442 | 1926 | 54 | 6 | 4 |
| 1379 | 9412382 | 344 | 1820 | 38 | 4 | 3 |
| 1380 | 9412383 | 261 | 1250 | 41 | 0 | 2 |
| 1381 | 9412384 | 266 | 929 | 27 | 4 | 3 |
| 1382 | 9412385 | 198 | 999 | 23 | 4 | 2 |
| 1383 | 9412386 | 250 | 1228 | 34 | 1 | 2 |
| 1384 | 9412387 | 265 | 1211 | 18 | 8 | 4 |
| 1385 | 9412388 | 320 | 1448 | 44 | 10 | 4 |
| 1386 | 9412389 | 206 | 881 | 16 | 5 | 3 |
| 1387 | 9412390 | 224 | 1000 | 19 | 2 | 3 |
| 1388 | 9412391 | 293 | 1295 | 23 | 4 | 1 |
| 1389 | 9412392 | 317 | 1527 | 41 | 7 | 5 |
| 1390 | 9412393 | 246 | 973 | 27 | 6 | 2 |
| 1391 | 9412394 | 201 | 1042 | 22 | 5 | 3 |
| 1392 | 9412395 | 217 | 858 | 17 | 3 | 4 |
| 1393 | 9412396 | 253 | 1289 | 23 | 2 | 1 |
| 1394 | 9412397 | 295 | 1424 | 33 | 0 | 3 |
| 1395 | 9412398 | 254 | 1389 | 23 | 5 | 2 |
| 1396 | 9412399 | 189 | 784 | 19 | 3 | 2 |
| 1397 | 9412400 | 220 | 1019 | 29 | 3 | 4 |
| 1398 | 9412401 | 161 | 653 | 11 | 3 | 2 |
| 1399 | 9412402 | 213 | 1058 | 29 | 4 | 2 |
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
| 1424 | 9412427 | 191 | 694 | 23 | 1 | 4 |
| 1425 | 9412428 | 265 | 1025 | 24 | 4 | 4 |
| 1426 | 9412429 | 261 | 798 | 19 | 4 | 4 |
| 1427 | 9412430 | 267 | 1014 | 24 | 3 | 5 |
| 1428 | 9412431 | 164 | 647 | 9 | 4 | 1 |
| 1429 | 9412432 | 270 | 1240 | 30 | 2 | 3 |
| 1430 | 9412433 | 334 | 1323 | 22 | 1 | 3 |
| 1431 | 9412434 | 261 | 1152 | 28 | 7 | 3 |
| 1432 | 9412435 | 309 | 1402 | 39 | 5 | 3 |
| 1433 | 9412436 | 264 | 1079 | 24 | 6 | 4 |
| 1434 | 9412437 | 267 | 912 | 29 | 5 | 3 |
| 1435 | 9412438 | 238 | 991 | 15 | 5 | 4 |
| 1436 | 9412439 | 205 | 834 | 22 | 0 | 4 |
| 1437 | 9412440 | 296 | 1037 | 26 | 2 | 4 |
| 1438 | 9412441 | 272 | 1125 | 9 | 7 | 5 |
| 1439 | 9412442 | 262 | 968 | 11 | 1 | 3 |
| 1440 | 9412443 | 271 | 906 | 24 | 2 | 4 |
| 1441 | 9412444 | 248 | 981 | 20 | 2 | 4 |
| 1442 | 9412445 | 329 | 1183 | 35 | 1 | 6 |
| 1443 | 9412446 | 259 | 940 | 25 | 3 | 5 |
| 1444 | 9412447 | 258 | 1095 | 32 | 3 | 5 |
| 1445 | 9412448 | 229 | 1059 | 25 | 1 | 1 |
| 1446 | 9412449 | 247 | 1087 | 32 | 2 | 4 |
| 1447 | 9412450 | 278 | 1091 | 33 | 3 | 3 |
| 1448 | 9412451 | 255 | 1360 | 32 | 2 | 3 |
| 1449 | 9412452 | 191 | 706 | 15 | 2 | 2 |
| 1450 | 9412453 | 308 | 1338 | 44 | 1 | 5 |
| 1451 | 9412454 | 380 | 1294 | 46 | 2 | 6 |
| 1452 | 9412455 | 261 | 956 | 26 | 1 | 6 |
| 1453 | 9412456 | 202 | 718 | 19 | 4 | 3 |
| 1454 | 9412457 | 292 | 1105 | 28 | 2 | 2 |
| 1455 | 9412458 | 222 | 1188 | 17 | 2 | 2 |
| 1456 | 9412459 | 217 | 986 | 24 | 3 | 4 |
| 1457 | 9412460 | 275 | 1044 | 36 | 2 | 3 |
| 1458 | 9412461 | 257 | 1282 | 30 | 1 | 5 |
| 1459 | 9412462 | 309 | 1356 | 35 | 0 | 4 |
| 1460 | 9412463 | 263 | 963 | 33 | 1 | 5 |
| 1461 | 9412464 | 258 | 1092 | 33 | 0 | 3 |
| 1462 | 9412465 | 263 | 1048 | 20 | 3 | 2 |
| 1463 | 9412466 | 257 | 1133 | 21 | 0 | 2 |
| 1464 | 9412467 | 208 | 999 | 31 | 3 | 2 |
| 1465 | 9412468 | 202 | 1060 | 25 | 1 | 2 |
| 1466 | 9412469 | 191 | 799 | 20 | 5 | 3 |
| 1467 | 9412470 | 187 | 729 | 19 | 3 | 1 |
| 1468 | 9412471 | 259 | 970 | 30 | 4 | 4 |
| 1469 | 9412472 | 260 | 1106 | 28 | 3 | 3 |
| 1470 | 9412473 | 226 | 1132 | 32 | 0 | 2 |
| 1471 | 9412474 | 280 | 1366 | 35 | 4 | 1 |
| 1472 | 9412475 | 252 | 861 | 17 | 7 | 3 |
| 1473 | 9412476 | 255 | 1411 | 28 | 1 | 3 |
| 1474 | 9412477 | 287 | 1230 | 43 | 4 | 4 |
| 1475 | 9412478 | 240 | 968 | 15 | 10 | 2 |
| 1476 | 9412479 | 186 | 901 | 22 | 0 | 1 |
| 1477 | 9412480 | 210 | 1202 | 20 | 2 | 2 |
| 1478 | 9412481 | 319 | 1302 | 25 | 4 | 4 |
| 1479 | 9412482 | 199 | 824 | 16 | 2 | 2 |
| 1480 | 9412483 | 183 | 751 | 14 | 1 | 1 |
| 1481 | 9412484 | 282 | 1304 | 32 | 3 | 3 |
| 1482 | 9412485 | 216 | 1172 | 33 | 5 | 5 |
| 1483 | 9412486 | 360 | 1970 | 35 | 7 | 3 |
| 1484 | 9412487 | 241 | 1325 | 35 | 0 | 4 |
| 1485 | 9412488 | 324 | 1439 | 48 | 0 | 4 |
| 1486 | 9412489 | 220 | 1068 | 25 | 3 | 2 |
| 1487 | 9412490 | 447 | 1615 | 57 | 11 | 6 |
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
| 1512 | 9412515 | 285 | 1182 | 33 | 11 | 5 |
| 1513 | 9412516 | 213 | 830 | 11 | 4 | 5 |
| 1514 | 9412517 | 248 | 1045 | 28 | 2 | 4 |
| 1515 | 9412518 | 222 | 818 | 18 | 1 | 4 |
| 1516 | 9412519 | 156 | 617 | 11 | 8 | 0 |
| 1517 | 9412520 | 195 | 808 | 17 | 1 | 2 |
| 1518 | 9412521 | 251 | 1082 | 24 | 6 | 4 |
| 1519 | 9412522 | 235 | 1268 | 22 | 3 | 2 |
| 1520 | 9412523 | 219 | 934 | 20 | 5 | 5 |
| 1521 | 9412524 | 248 | 941 | 27 | 1 | 5 |
| 1522 | 9412525 | 236 | 1019 | 21 | 2 | 4 |
| 1523 | 9412526 | 268 | 1194 | 32 | 5 | 3 |
| 1524 | 9412527 | 325 | 1626 | 17 | 8 | 2 |
| 1525 | 9412528 | 302 | 1151 | 30 | 2 | 4 |
| 1526 | 9412529 | 297 | 1157 | 21 | 5 | 5 |
| 1527 | 9412530 | 258 | 954 | 18 | 2 | 6 |
| 1528 | 9412531 | 235 | 1183 | 26 | 1 | 4 |
| 1529 | 9412532 | 287 | 1114 | 18 | 0 | 5 |
| 1530 | 9412533 | 259 | 1009 | 22 | 4 | 2 |
| 1531 | 9412534 | 271 | 1015 | 25 | 4 | 2 |
| 1532 | 9412535 | 330 | 1583 | 43 | 0 | 4 |
| 1533 | 9412536 | 251 | 925 | 15 | 4 | 2 |
| 1534 | 9412537 | 188 | 764 | 31 | 0 | 5 |
| 1535 | 9412538 | 285 | 1298 | 25 | 10 | 4 |
| 1536 | 9412539 | 246 | 758 | 23 | 2 | 5 |
| 1537 | 9412540 | 291 | 1178 | 27 | 2 | 2 |
| 1538 | 9412541 | 221 | 775 | 19 | 1 | 6 |
| 1539 | 9412542 | 201 | 907 | 27 | 2 | 3 |
| 1540 | 9412543 | 270 | 1076 | 29 | 0 | 4 |
| 1541 | 9412544 | 294 | 977 | 21 | 3 | 5 |
| 1542 | 9412545 | 200 | 822 | 19 | 1 | 2 |
| 1543 | 9412546 | 278 | 1280 | 32 | 3 | 5 |
| 1544 | 9412547 | 247 | 1060 | 35 | 1 | 4 |
| 1545 | 9412548 | 282 | 928 | 31 | 3 | 1 |
| 1546 | 9412549 | 192 | 845 | 23 | 3 | 4 |
| 1547 | 9412550 | 265 | 651 | 21 | 0 | 6 |
| 1548 | 9412551 | 327 | 1382 | 48 | 1 | 4 |
| 1549 | 9412552 | 200 | 745 | 22 | 3 | 3 |
| 1550 | 9412553 | 232 | 724 | 24 | 1 | 3 |
| 1551 | 9412554 | 255 | 1067 | 23 | 1 | 3 |
| 1552 | 9412555 | 238 | 985 | 28 | 2 | 4 |
| 1553 | 9412556 | 238 | 1169 | 34 | 4 | 3 |
| 1554 | 9412557 | 319 | 1028 | 35 | 2 | 2 |
| 1555 | 9412558 | 213 | 1054 | 18 | 2 | 2 |
| 1556 | 9412559 | 290 | 1415 | 48 | 5 | 4 |
| 1557 | 9412560 | 223 | 1064 | 24 | 1 | 2 |
| 1558 | 9412561 | 226 | 1054 | 33 | 0 | 2 |
| 1559 | 9412562 | 232 | 1012 | 28 | 2 | 3 |
| 1560 | 9412563 | 214 | 885 | 16 | 1 | 2 |
| 1561 | 9412564 | 273 | 1369 | 22 | 5 | 3 |
| 1562 | 9412565 | 252 | 1219 | 34 | 2 | 5 |
| 1563 | 9412566 | 236 | 815 | 20 | 0 | 1 |
| 1564 | 9412567 | 204 | 982 | 21 | 5 | 2 |
| 1565 | 9412568 | 232 | 1166 | 22 | 7 | 3 |
| 1566 | 9412569 | 211 | 1057 | 14 | 6 | 4 |
| 1567 | 9412570 | 279 | 1448 | 44 | 4 | 3 |
| 1568 | 9412571 | 216 | 863 | 10 | 6 | 4 |
| 1569 | 9412572 | 327 | 1469 | 29 | 16 | 3 |
| 1570 | 9412573 | 264 | 1027 | 25 | 2 | 4 |
| 1571 | 9412574 | 341 | 1774 | 48 | 4 | 3 |
| 1572 | 9412575 | 315 | 1479 | 32 | 1 | 3 |
| 1573 | 9412576 | 237 | 1117 | 27 | 2 | 4 |
| 1574 | 9412577 | 229 | 881 | 21 | 0 | 2 |
| 1575 | 9412578 | 249 | 1318 | 31 | 6 | 6 |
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
| 1600 | 9412603 | 179 | 663 | 17 | 3 | 3 |
| 1601 | 9412604 | 198 | 975 | 15 | 0 | 5 |
| 1602 | 9412605 | 251 | 1200 | 29 | 9 | 2 |
| 1603 | 9412606 | 233 | 903 | 21 | 5 | 2 |
| 1604 | 9412607 | 288 | 1011 | 20 | 2 | 4 |
| 1605 | 9412608 | 255 | 1158 | 18 | 6 | 3 |
| 1606 | 9412609 | 305 | 1424 | 34 | 4 | 4 |
| 1607 | 9412610 | 350 | 1494 | 34 | 6 | 5 |
| 1608 | 9412611 | 212 | 1096 | 20 | 4 | 3 |
| 1609 | 9412612 | 295 | 1115 | 25 | 4 | 4 |
| 1610 | 9412613 | 379 | 1588 | 36 | 1 | 6 |
| 1611 | 9412614 | 267 | 1164 | 26 | 7 | 3 |
| 1612 | 9412615 | 177 | 667 | 10 | 4 | 1 |
| 1613 | 9412616 | 270 | 1091 | 20 | 2 | 4 |
| 1614 | 9412617 | 215 | 1049 | 16 | 2 | 2 |
| 1615 | 9412618 | 193 | 824 | 26 | 1 | 2 |
| 1616 | 9412619 | 256 | 837 | 23 | 2 | 4 |
| 1617 | 9412620 | 278 | 1142 | 19 | 2 | 3 |
| 1618 | 9412621 | 177 | 746 | 11 | 3 | 1 |
| 1619 | 9412622 | 291 | 1058 | 33 | 0 | 6 |
| 1620 | 9412623 | 306 | 1367 | 39 | 0 | 5 |
| 1621 | 9412624 | 222 | 1019 | 13 | 0 | 3 |
| 1622 | 9412625 | 259 | 1417 | 29 | 11 | 2 |
| 1623 | 9412626 | 225 | 865 | 15 | 1 | 4 |
| 1624 | 9412627 | 263 | 952 | 34 | 2 | 4 |
| 1625 | 9412628 | 207 | 814 | 19 | 2 | 2 |
| 1626 | 9412629 | 241 | 927 | 24 | 4 | 2 |
| 1627 | 9412630 | 197 | 781 | 18 | 2 | 4 |
| 1628 | 9412631 | 305 | 1397 | 45 | 1 | 5 |
| 1629 | 9412632 | 227 | 1109 | 29 | 5 | 2 |
| 1630 | 9412633 | 264 | 1035 | 24 | 1 | 4 |
| 1631 | 9412634 | 237 | 1085 | 24 | 4 | 3 |
| 1632 | 9412635 | 242 | 959 | 31 | 2 | 4 |
| 1633 | 9412636 | 180 | 654 | 17 | 0 | 4 |
| 1634 | 9412637 | 235 | 1345 | 26 | 4 | 3 |
| 1635 | 9412638 | 243 | 928 | 38 | 2 | 5 |
| 1636 | 9412639 | 212 | 982 | 25 | 3 | 2 |
| 1637 | 9412640 | 197 | 797 | 28 | 4 | 4 |
| 1638 | 9412641 | 282 | 1237 | 49 | 8 | 4 |
| 1639 | 9412642 | 298 | 1217 | 31 | 0 | 5 |
| 1640 | 9412643 | 237 | 972 | 25 | 1 | 3 |
| 1641 | 9412644 | 218 | 915 | 17 | 3 | 1 |
| 1642 | 9412645 | 249 | 1237 | 24 | 1 | 3 |
| 1643 | 9412646 | 215 | 867 | 23 | 4 | 2 |
| 1644 | 9412647 | 245 | 1031 | 23 | 1 | 2 |
| 1645 | 9412648 | 232 | 1029 | 28 | 3 | 2 |
| 1646 | 9412649 | 208 | 747 | 25 | 5 | 4 |
| 1647 | 9412650 | 235 | 1239 | 27 | 4 | 3 |
| 1648 | 9412651 | 231 | 1088 | 29 | 2 | 3 |
| 1649 | 9412652 | 221 | 1175 | 20 | 4 | 3 |
| 1650 | 9412653 | 307 | 1474 | 46 | 7 | 3 |
| 1651 | 9412654 | 221 | 888 | 21 | 2 | 2 |
| 1652 | 9412655 | 194 | 940 | 21 | 2 | 2 |
| 1653 | 9412656 | 228 | 1149 | 25 | 2 | 3 |
| 1654 | 9412657 | 310 | 1324 | 25 | 3 | 5 |
| 1655 | 9412658 | 232 | 1032 | 21 | 0 | 3 |
| 1656 | 9412659 | 184 | 1039 | 10 | 3 | 3 |
| 1657 | 9412660 | 230 | 1079 | 17 | 2 | 2 |
| 1658 | 9412661 | 224 | 893 | 24 | 2 | 4 |
| 1659 | 9412662 | 324 | 1450 | 40 | 0 | 3 |
| 1660 | 9412663 | 238 | 1061 | 21 | 4 | 4 |
| 1661 | 9412664 | 180 | 628 | 17 | 1 | 2 |
| 1662 | 9412665 | 297 | 1521 | 23 | 1 | 5 |
| 1663 | 9412666 | 206 | 1106 | 19 | 4 | 3 |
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
| 1688 | 9412691 | 294 | 1400 | 34 | 3 | 5 |
| 1689 | 9412692 | 213 | 1059 | 25 | 3 | 2 |
| 1690 | 9412693 | 257 | 839 | 19 | 2 | 3 |
| 1691 | 9412694 | 190 | 798 | 10 | 3 | 1 |
| 1692 | 9412695 | 240 | 1133 | 31 | 2 | 3 |
| 1693 | 9412696 | 285 | 1267 | 30 | 10 | 4 |
| 1694 | 9412697 | 290 | 1151 | 33 | 3 | 6 |
| 1695 | 9412698 | 263 | 1225 | 29 | 8 | 3 |
| 1696 | 9412699 | 260 | 1217 | 30 | 2 | 4 |
| 1697 | 9412700 | 465 | 1708 | 52 | 3 | 5 |
| 1698 | 9412701 | 235 | 960 | 25 | 0 | 2 |
| 1699 | 9412702 | 298 | 1446 | 36 | 1 | 3 |
| 1700 | 9412703 | 251 | 668 | 25 | 4 | 2 |
| 1701 | 9412704 | 243 | 955 | 21 | 8 | 3 |
| 1702 | 9412705 | 286 | 1190 | 13 | 3 | 5 |
| 1703 | 9412706 | 237 | 876 | 23 | 5 | 3 |
| 1704 | 9412707 | 257 | 1052 | 27 | 7 | 4 |
| 1705 | 9412708 | 248 | 955 | 15 | 1 | 4 |
| 1706 | 9412709 | 304 | 1435 | 32 | 0 | 4 |
| 1707 | 9412710 | 210 | 828 | 20 | 2 | 4 |
| 1708 | 9412711 | 265 | 1139 | 39 | 6 | 4 |
| 1709 | 9412712 | 292 | 1618 | 21 | 4 | 5 |
| 1710 | 9412713 | 218 | 991 | 10 | 4 | 2 |
| 1711 | 9412714 | 240 | 894 | 22 | 3 | 4 |
| 1712 | 9412715 | 267 | 1015 | 27 | 2 | 5 |
| 1713 | 9412716 | 242 | 760 | 19 | 4 | 4 |
| 1714 | 9412717 | 272 | 1005 | 33 | 1 | 4 |
| 1715 | 9412718 | 296 | 1438 | 33 | 3 | 3 |
| 1716 | 9412719 | 236 | 857 | 33 | 3 | 4 |
| 1717 | 9412720 | 244 | 1075 | 30 | 2 | 2 |
| 1718 | 9412721 | 275 | 1145 | 33 | 0 | 1 |
| 1719 | 9412722 | 278 | 1254 | 30 | 1 | 4 |
| 1720 | 9412723 | 391 | 1842 | 39 | 6 | 3 |
| 1721 | 9412724 | 167 | 555 | 7 | 2 | 1 |
| 1722 | 9412725 | 230 | 1082 | 26 | 0 | 3 |
| 1723 | 9412726 | 225 | 749 | 26 | 1 | 5 |
| 1724 | 9412727 | 204 | 1014 | 35 | 5 | 3 |
| 1725 | 9412728 | 278 | 1075 | 22 | 2 | 2 |
| 1726 | 9412729 | 250 | 966 | 19 | 3 | 5 |
| 1727 | 9412730 | 244 | 1030 | 37 | 3 | 3 |
| 1728 | 9412731 | 222 | 1038 | 29 | 1 | 2 |
| 1729 | 9412732 | 213 | 958 | 23 | 1 | 2 |
| 1730 | 9412733 | 304 | 1491 | 42 | 1 | 1 |
| 1731 | 9412734 | 316 | 1111 | 32 | 5 | 3 |
| 1732 | 9412735 | 222 | 871 | 20 | 3 | 3 |
| 1733 | 9412736 | 255 | 1331 | 22 | 4 | 2 |
| 1734 | 9412737 | 252 | 1269 | 34 | 3 | 3 |
| 1735 | 9412738 | 304 | 1700 | 30 | 4 | 3 |
| 1736 | 9412739 | 275 | 1330 | 16 | 4 | 4 |
| 1737 | 9412740 | 280 | 1053 | 30 | 4 | 5 |
| 1738 | 9412741 | 234 | 1089 | 29 | 1 | 3 |
| 1739 | 9412742 | 239 | 1127 | 12 | 5 | 5 |
| 1740 | 9412743 | 213 | 875 | 27 | 15 | 4 |
| 1741 | 9412744 | 237 | 1183 | 25 | 8 | 3 |
| 1742 | 9412745 | 211 | 1030 | 33 | 1 | 3 |
| 1743 | 9412746 | 266 | 1236 | 25 | 3 | 4 |
| 1744 | 9412747 | 254 | 1112 | 29 | 6 | 2 |
| 1745 | 9412748 | 280 | 1495 | 20 | 2 | 3 |
| 1746 | 9412749 | 297 | 1301 | 34 | 1 | 4 |
| 1747 | 9412750 | 336 | 1391 | 33 | 3 | 3 |
| 1748 | 9412751 | 221 | 1039 | 25 | 8 | 2 |
| 1749 | 9412752 | 277 | 1321 | 40 | 1 | 3 |
| 1750 | 9412753 | 228 | 1051 | 25 | 3 | 3 |
| 1751 | 9412754 | 222 | 930 | 17 | 3 | 4 |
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
| 1776 | 9412779 | 271 | 1204 | 38 | 4 | 3 |
| 1777 | 9412780 | 252 | 707 | 13 | 4 | 2 |
| 1778 | 9412781 | 267 | 1032 | 28 | 1 | 4 |
| 1779 | 9412782 | 211 | 705 | 20 | 2 | 4 |
| 1780 | 9412783 | 230 | 860 | 17 | 3 | 3 |
| 1781 | 9412784 | 270 | 1471 | 34 | 6 | 4 |
| 1782 | 9412785 | 271 | 1168 | 27 | 2 | 3 |
| 1783 | 9412786 | 235 | 1090 | 24 | 2 | 3 |
| 1784 | 9412787 | 428 | 1975 | 49 | 0 | 5 |
| 1785 | 9412788 | 241 | 1142 | 38 | 6 | 4 |
| 1786 | 9412789 | 247 | 810 | 15 | 4 | 3 |
| 1787 | 9412790 | 219 | 793 | 11 | 2 | 1 |
| 1788 | 9412791 | 327 | 1100 | 31 | 2 | 4 |
| 1789 | 9412792 | 247 | 1113 | 30 | 7 | 4 |
| 1790 | 9412793 | 265 | 1079 | 27 | 7 | 4 |
| 1791 | 9412794 | 244 | 1097 | 27 | 2 | 2 |
| 1792 | 9412795 | 272 | 900 | 29 | 1 | 6 |
| 1793 | 9412796 | 347 | 1237 | 25 | 1 | 3 |
| 1794 | 9412797 | 262 | 987 | 28 | 4 | 3 |
| 1795 | 9412798 | 349 | 1516 | 41 | 2 | 5 |
| 1796 | 9412799 | 211 | 863 | 25 | 3 | 4 |
| 1797 | 9412800 | 266 | 1231 | 38 | 0 | 3 |
| 1798 | 9412801 | 341 | 1041 | 22 | 0 | 3 |
| 1799 | 9412802 | 223 | 981 | 29 | 2 | 1 |
| 1800 | 9412803 | 253 | 993 | 37 | 4 | 3 |
| 1801 | 9412804 | 205 | 982 | 19 | 1 | 5 |
| 1802 | 9412805 | 399 | 2656 | 36 | 1 | 2 |
| 1803 | 9412806 | 251 | 696 | 26 | 0 | 4 |
| 1804 | 9412807 | 232 | 1125 | 22 | 0 | 3 |
| 1805 | 9412808 | 240 | 1009 | 35 | 2 | 5 |
| 1806 | 9412809 | 263 | 724 | 26 | 3 | 4 |
| 1807 | 9412810 | 177 | 911 | 15 | 2 | 3 |
| 1808 | 9412811 | 314 | 1434 | 38 | 4 | 5 |
| 1809 | 9412812 | 206 | 931 | 13 | 3 | 3 |
| 1810 | 9412813 | 204 | 921 | 22 | 2 | 2 |
| 1811 | 9412814 | 235 | 795 | 30 | 2 | 5 |
| 1812 | 9412815 | 167 | 580 | 12 | 2 | 4 |
| 1813 | 9412816 | 290 | 1163 | 38 | 0 | 3 |
| 1814 | 9412817 | 232 | 995 | 27 | 2 | 3 |
| 1815 | 9412818 | 281 | 1163 | 32 | 0 | 3 |
| 1816 | 9412819 | 308 | 1456 | 43 | 4 | 5 |
| 1817 | 9412820 | 384 | 1843 | 48 | 3 | 6 |
| 1818 | 9412821 | 257 | 1377 | 40 | 5 | 3 |
| 1819 | 9412822 | 241 | 1005 | 20 | 4 | 2 |
| 1820 | 9412823 | 229 | 1218 | 26 | 5 | 3 |
| 1821 | 9412824 | 215 | 972 | 26 | 1 | 3 |
| 1822 | 9412825 | 248 | 1311 | 28 | 5 | 3 |
| 1823 | 9412826 | 247 | 1109 | 29 | 4 | 3 |
| 1824 | 9412827 | 216 | 1002 | 18 | 7 | 1 |
| 1825 | 9412828 | 231 | 1161 | 21 | 2 | 1 |
| 1826 | 9412829 | 188 | 816 | 15 | 3 | 1 |
| 1827 | 9412830 | 205 | 726 | 21 | 3 | 3 |
| 1828 | 9412831 | 420 | 2222 | 49 | 4 | 3 |
| 1829 | 9412832 | 273 | 1425 | 29 | 1 | 4 |
| 1830 | 9412833 | 341 | 1729 | 37 | 2 | 4 |
| 1831 | 9412834 | 277 | 1257 | 40 | 6 | 6 |
| 1832 | 9412835 | 251 | 1074 | 14 | 7 | 4 |
| 1833 | 9412836 | 347 | 1786 | 39 | 2 | 2 |
| 1834 | 9412837 | 238 | 1007 | 16 | 14 | 2 |
| 1835 | 9412838 | 184 | 721 | 23 | 5 | 4 |
| 1836 | 9412839 | 273 | 930 | 24 | 4 | 4 |
| 1837 | 9412840 | 189 | 647 | 18 | 3 | 1 |
| 1838 | 9412841 | 225 | 1149 | 31 | 4 | 2 |
| 1839 | 9412842 | 226 | 1274 | 22 | 4 | 2 |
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
| 1864 | 9412867 | 183 | 962 | 16 | 4 | 2 |
| 1865 | 9412868 | 208 | 1101 | 16 | 5 | 1 |
| 1866 | 9412869 | 291 | 1265 | 35 | 8 | 3 |
| 1867 | 9412870 | 203 | 855 | 14 | 8 | 4 |
| 1868 | 9412871 | 265 | 1154 | 32 | 2 | 3 |
| 1869 | 9412872 | 240 | 1275 | 22 | 5 | 2 |
| 1870 | 9412873 | 242 | 1028 | 27 | 5 | 2 |
| 1871 | 9412874 | 251 | 919 | 26 | 7 | 4 |
| 1872 | 9412875 | 255 | 1305 | 20 | 3 | 3 |
| 1873 | 9412876 | 237 | 975 | 19 | 3 | 4 |
| 1874 | 9412877 | 256 | 884 | 18 | 1 | 4 |
| 1875 | 9412878 | 320 | 1173 | 34 | 2 | 4 |
| 1876 | 9412879 | 212 | 924 | 14 | 1 | 2 |
| 1877 | 9412880 | 239 | 1148 | 27 | 2 | 4 |
| 1878 | 9412881 | 306 | 1281 | 26 | 2 | 3 |
| 1879 | 9412882 | 273 | 1448 | 36 | 8 | 1 |
| 1880 | 9412883 | 311 | 1283 | 22 | 1 | 5 |
| 1881 | 9412884 | 335 | 1475 | 19 | 2 | 4 |
| 1882 | 9412885 | 265 | 1303 | 28 | 2 | 2 |
| 1883 | 9412886 | 227 | 1060 | 25 | 2 | 5 |
| 1884 | 9412887 | 335 | 1472 | 45 | 0 | 3 |
| 1885 | 9412888 | 200 | 896 | 19 | 5 | 2 |
| 1886 | 9412889 | 485 | 1826 | 49 | 3 | 4 |
| 1887 | 9412890 | 352 | 1471 | 46 | 2 | 5 |
| 1888 | 9412891 | 206 | 896 | 20 | 3 | 5 |
| 1889 | 9412892 | 230 | 1049 | 24 | 4 | 3 |
| 1890 | 9412893 | 254 | 1330 | 27 | 1 | 4 |
| 1891 | 9412894 | 242 | 838 | 28 | 4 | 3 |
| 1892 | 9412895 | 240 | 1124 | 24 | 2 | 4 |
| 1893 | 9412896 | 280 | 1465 | 45 | 4 | 3 |
| 1894 | 9412897 | 330 | 1381 | 36 | 2 | 4 |
| 1895 | 9412898 | 179 | 588 | 13 | 0 | 4 |
| 1896 | 9412899 | 297 | 1164 | 36 | 2 | 5 |
| 1897 | 9412900 | 342 | 1016 | 34 | 12 | 4 |
| 1898 | 9412901 | 224 | 1004 | 11 | 1 | 3 |
| 1899 | 9412902 | 230 | 880 | 24 | 2 | 3 |
| 1900 | 9412903 | 267 | 1066 | 28 | 2 | 4 |
| 1901 | 9412904 | 169 | 623 | 9 | 1 | 2 |
| 1902 | 9412905 | 263 | 1184 | 37 | 3 | 3 |
| 1903 | 9412906 | 346 | 1631 | 37 | 3 | 4 |
| 1904 | 9412907 | 280 | 1229 | 39 | 4 | 3 |
| 1905 | 9412908 | 187 | 655 | 17 | 1 | 2 |
| 1906 | 9412909 | 214 | 898 | 19 | 2 | 1 |
| 1907 | 9412910 | 271 | 1375 | 23 | 7 | 2 |
| 1908 | 9412911 | 234 | 1263 | 27 | 4 | 2 |
| 1909 | 9412912 | 231 | 929 | 16 | 1 | 2 |
| 1910 | 9412913 | 232 | 992 | 18 | 1 | 2 |
| 1911 | 9412914 | 219 | 949 | 23 | 3 | 3 |
| 1912 | 9412915 | 227 | 1230 | 24 | 3 | 1 |
| 1913 | 9412916 | 171 | 778 | 8 | 4 | 1 |
| 1914 | 9412917 | 500 | 2525 | 48 | 3 | 3 |
| 1915 | 9412918 | 233 | 1030 | 33 | 1 | 3 |
| 1916 | 9412919 | 196 | 821 | 23 | 4 | 4 |
| 1917 | 9412920 | 500 | 2485 | 36 | 8 | 3 |
| 1918 | 9412921 | 432 | 2437 | 37 | 10 | 4 |
| 1919 | 9412922 | 215 | 749 | 14 | 1 | 3 |
| 1920 | 9412923 | 247 | 1208 | 32 | 2 | 3 |
| 1921 | 9412924 | 172 | 681 | 13 | 5 | 1 |
| 1922 | 9412925 | 362 | 1622 | 29 | 3 | 1 |
| 1923 | 9412926 | 241 | 1120 | 25 | 4 | 4 |
| 1924 | 9412927 | 185 | 784 | 21 | 1 | 3 |
| 1925 | 9412928 | 200 | 835 | 25 | 3 | 2 |
| 1926 | 9412929 | 206 | 718 | 26 | 1 | 5 |
| 1927 | 9412930 | 318 | 1472 | 37 | 0 | 6 |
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
| 1952 | 9412955 | 238 | 991 | 21 | 1 | 3 |
| 1953 | 9412956 | 313 | 1304 | 37 | 6 | 4 |
| 1954 | 9412957 | 241 | 1194 | 27 | 1 | 3 |
| 1955 | 9412958 | 258 | 1126 | 28 | 2 | 3 |
| 1956 | 9412959 | 192 | 1030 | 24 | 4 | 3 |
| 1957 | 9412960 | 244 | 894 | 12 | 6 | 4 |
| 1958 | 9412961 | 289 | 1080 | 25 | 1 | 4 |
| 1959 | 9412962 | 233 | 1097 | 19 | 4 | 4 |
| 1960 | 9412963 | 195 | 754 | 26 | 3 | 3 |
| 1961 | 9412964 | 239 | 987 | 17 | 1 | 5 |
| 1962 | 9412965 | 276 | 1303 | 36 | 5 | 5 |
| 1963 | 9412966 | 236 | 855 | 16 | 2 | 4 |
| 1964 | 9412967 | 239 | 1151 | 31 | 5 | 3 |
| 1965 | 9412968 | 254 | 963 | 21 | 2 | 4 |
| 1966 | 9412969 | 241 | 981 | 23 | 2 | 2 |
| 1967 | 9412970 | 245 | 1088 | 23 | 5 | 3 |
| 1968 | 9412971 | 319 | 1173 | 49 | 4 | 4 |
| 1969 | 9412972 | 302 | 1403 | 26 | 2 | 3 |
| 1970 | 9412973 | 256 | 1161 | 26 | 5 | 5 |
| 1971 | 9412974 | 321 | 1418 | 42 | 6 | 3 |
| 1972 | 9412975 | 210 | 818 | 18 | 2 | 2 |
| 1973 | 9412976 | 243 | 597 | 13 | 1 | 5 |
| 1974 | 9412977 | 321 | 1442 | 37 | 4 | 3 |
| 1975 | 9412978 | 260 | 1159 | 33 | 2 | 4 |
| 1976 | 9412979 | 345 | 1422 | 47 | 2 | 2 |
| 1977 | 9412980 | 241 | 766 | 24 | 3 | 3 |
| 1978 | 9412981 | 168 | 679 | 13 | 3 | 0 |
| 1979 | 9412982 | 338 | 1354 | 43 | 5 | 5 |
| 1980 | 9412983 | 344 | 1332 | 25 | 0 | 3 |
| 1981 | 9412984 | 216 | 1060 | 39 | 4 | 4 |
| 1982 | 9412985 | 301 | 1378 | 31 | 5 | 2 |
| 1983 | 9412986 | 240 | 1192 | 23 | 3 | 1 |
| 1984 | 9412987 | 254 | 999 | 38 | 6 | 4 |
| 1985 | 9412988 | 262 | 1164 | 32 | 3 | 6 |
| 1986 | 9412989 | 254 | 1262 | 33 | 1 | 5 |
| 1987 | 9412990 | 224 | 871 | 21 | 5 | 3 |
| 1988 | 9412991 | 249 | 1026 | 47 | 6 | 5 |
| 1989 | 9412992 | 222 | 907 | 19 | 0 | 1 |
| 1990 | 9412993 | 237 | 1084 | 38 | 3 | 3 |
| 1991 | 9412994 | 176 | 552 | 10 | 1 | 2 |
| 1992 | 9412995 | 272 | 1320 | 39 | 1 | 1 |
| 1993 | 9412996 | 235 | 1136 | 25 | 4 | 3 |
| 1994 | 9412997 | 283 | 1386 | 29 | 8 | 1 |
| 1995 | 9412998 | 234 | 844 | 26 | 9 | 3 |
| 1996 | 9412999 | 276 | 1152 | 25 | 2 | 1 |
| 1997 | 9413000 | 497 | 2285 | 64 | 0 | 3 |
| 1998 | 9413001 | 284 | 1232 | 26 | 3 | 3 |
| 1999 | 9413002 | 275 | 1339 | 37 | 10 | 1 |
| 2000 | 9413003 | 290 | 1371 | 21 | 5 | 4 |
| 2001 | 9413004 | 183 | 830 | 17 | 5 | 3 |
| 2002 | 9413005 | 225 | 1063 | 25 | 5 | 3 |
| 2003 | 9413006 | 268 | 1328 | 31 | 4 | 2 |
| 2004 | 9413007 | 313 | 1234 | 36 | 2 | 2 |
| 2005 | 9413008 | 218 | 1077 | 25 | 5 | 3 |
| 2006 | 9413009 | 326 | 1496 | 43 | 4 | 2 |
| 2007 | 9413010 | 243 | 1125 | 33 | 3 | 2 |
| 2008 | 9413011 | 415 | 1951 | 63 | 3 | 4 |
| 2009 | 9413012 | 245 | 1043 | 18 | 3 | 4 |
| 2010 | 9413013 | 262 | 1256 | 35 | 9 | 2 |
| 2011 | 9413014 | 247 | 1130 | 32 | 1 | 5 |
| 2012 | 9413015 | 201 | 844 | 23 | 4 | 2 |
| 2013 | 9413016 | 276 | 1248 | 34 | 4 | 5 |
| 2014 | 9413017 | 287 | 1350 | 26 | 1 | 4 |
| 2015 | 9413018 | 213 | 996 | 27 | 3 | 3 |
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
| 2040 | 9413043 | 265 | 1222 | 27 | 5 | 2 |
| 2041 | 9413044 | 234 | 1052 | 25 | 1 | 0 |
| 2042 | 9413045 | 224 | 975 | 23 | 10 | 2 |
| 2043 | 9413046 | 363 | 1303 | 29 | 3 | 3 |
| 2044 | 9413047 | 226 | 1059 | 23 | 3 | 3 |
| 2045 | 9413048 | 266 | 1153 | 33 | 3 | 3 |
| 2046 | 9413049 | 247 | 1135 | 25 | 4 | 3 |
| 2047 | 9413050 | 171 | 563 | 9 | 3 | 3 |
| 2048 | 9413051 | 433 | 1798 | 51 | 4 | 4 |
| 2049 | 9413052 | 273 | 916 | 31 | 7 | 2 |
| 2050 | 9413053 | 369 | 1435 | 40 | 2 | 3 |
| 2051 | 9413054 | 255 | 1030 | 27 | 3 | 3 |
| 2052 | 9413055 | 278 | 1281 | 32 | 3 | 5 |
| 2053 | 9413056 | 316 | 1318 | 32 | 1 | 5 |
| 2054 | 9413057 | 297 | 1281 | 32 | 3 | 2 |
| 2055 | 9413058 | 380 | 992 | 16 | 0 | 5 |
| 2056 | 9413059 | 267 | 1198 | 31 | 2 | 1 |
| 2057 | 9413060 | 174 | 633 | 12 | 3 | 4 |
| 2058 | 9413061 | 272 | 947 | 28 | 2 | 4 |
| 2059 | 9413062 | 203 | 979 | 18 | 6 | 1 |
| 2060 | 9413063 | 261 | 1017 | 32 | 3 | 5 |
| 2061 | 9413064 | 319 | 1719 | 27 | 4 | 4 |
| 2062 | 9413065 | 280 | 1154 | 31 | 2 | 3 |
| 2063 | 9413066 | 296 | 1338 | 25 | 2 | 4 |
| 2064 | 9413067 | 232 | 854 | 20 | 2 | 5 |
| 2065 | 9413068 | 219 | 604 | 20 | 5 | 4 |
| 2066 | 9413069 | 247 | 1038 | 33 | 7 | 4 |
| 2067 | 9413070 | 201 | 801 | 19 | 5 | 1 |
| 2068 | 9413071 | 366 | 1480 | 48 | 0 | 5 |
| 2069 | 9413072 | 263 | 1109 | 35 | 5 | 4 |
| 2070 | 9413073 | 290 | 1378 | 32 | 3 | 5 |
| 2071 | 9413074 | 306 | 1168 | 36 | 1 | 4 |
| 2072 | 9413075 | 278 | 1035 | 33 | 2 | 4 |
| 2073 | 9413076 | 204 | 775 | 16 | 5 | 1 |
| 2074 | 9413077 | 318 | 1101 | 21 | 4 | 1 |
| 2075 | 9413078 | 217 | 1030 | 20 | 5 | 2 |
| 2076 | 9413079 | 221 | 937 | 27 | 3 | 4 |
| 2077 | 9413080 | 314 | 1335 | 26 | 0 | 4 |
| 2078 | 9413081 | 223 | 734 | 12 | 4 | 1 |
| 2079 | 9413082 | 198 | 892 | 18 | 3 | 0 |
| 2080 | 9413083 | 448 | 2211 | 42 | 2 | 3 |
| 2081 | 9413084 | 225 | 1082 | 21 | 7 | 1 |
| 2082 | 9413085 | 213 | 879 | 22 | 1 | 2 |
| 2083 | 9413086 | 212 | 943 | 33 | 4 | 4 |
| 2084 | 9413087 | 295 | 1443 | 38 | 11 | 3 |
| 2085 | 9413088 | 354 | 1763 | 45 | 3 | 5 |
| 2086 | 9413089 | 227 | 993 | 27 | 2 | 1 |
| 2087 | 9413090 | 239 | 851 | 24 | 3 | 3 |
| 2088 | 9413091 | 242 | 1134 | 12 | 7 | 1 |
| 2089 | 9413092 | 177 | 611 | 15 | 1 | 2 |
| 2090 | 9413093 | 252 | 1149 | 22 | 5 | 2 |
| 2091 | 9413094 | 223 | 1026 | 34 | 1 | 3 |
| 2092 | 9413095 | 292 | 1405 | 31 | 2 | 4 |
| 2093 | 9413096 | 359 | 1608 | 45 | 3 | 5 |
| 2094 | 9413097 | 236 | 1112 | 17 | 5 | 5 |
| 2095 | 9413098 | 268 | 1205 | 34 | 1 | 5 |
| 2096 | 9413099 | 269 | 1288 | 16 | 0 | 3 |
| 2097 | 9413100 | 218 | 834 | 15 | 8 | 2 |
| 2098 | 9413101 | 339 | 1687 | 29 | 2 | 3 |
| 2099 | 9413102 | 248 | 1084 | 20 | 2 | 2 |
| 2100 | 9413103 | 282 | 1435 | 28 | 3 | 3 |
| 2101 | 9413104 | 316 | 1281 | 23 | 6 | 3 |
| 2102 | 9413105 | 253 | 1077 | 34 | 9 | 4 |
| 2103 | 9413106 | 263 | 1181 | 21 | 7 | 2 |
| 2104 | 9413107 | 359 | 1487 | 51 | 5 | 5 |
| 2105 | 9413108 | 254 | 1071 | 19 | 1 | 3 |
| 2106 | 9413109 | 243 | 1085 | 16 | 5 | 3 |
| 2107 | 9413110 | 320 | 1477 | 34 | 0 | 5 |
| 2108 | 9413111 | 197 | 810 | 17 | 0 | 1 |
| 2109 | 9413112 | 218 | 809 | 11 | 1 | 3 |
| 2110 | 9413113 | 222 | 881 | 11 | 8 | 3 |
| 2111 | 9413114 | 247 | 1325 | 8 | 5 | 5 |

## Throughput

- Turns simulated: 541899 (first play of each game)
- Aggregate: 289.6 turns/s over 1871.1s wall
- Per game thread: 36.3 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
