# Simulation: census-nile175-main (2026-11-28)

2112 games, first seed 9311003, brain `scripted`, turn limit off, safety cap 1200, 8 threads, started 2026-11-28T20:28:49Z. Wall time 1851.5s.

Source checkout at run start: `0d54a50ebb189896772be9a15db1a278ed20db2e`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["/home/ubuntu/runs/census/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9311003","--threads","8","--label","census-nile175-main","--out-dir","/home/ubuntu/runs/census/out","--rules-experiment","egypt-nile-food=175"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 257.0 / 249 / 144-500 |
| Win reason mix | VP hold 92.1%, Conquest 0.0%, Capitals 7.3%, Turn limit 0.4%, Draw 0.1% |
| Median end turn | 249 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 7.3% / 92.1% / 0.4% / 0.1% |
| Games reaching the World War era (any empire) | 2100 of 2112 (99.4%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 2881 / 803 / 1947 / 131 |
| Hold break rate | 27.9% of started; 29.2% of resolved (broken / (broken + completed)) |
| Hold wins | 1946 |
| First reach to win, turns (mean / median / min-max) | 13.2 / 9 / 9-191 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 287 |
| Wins by a team another team beat to its target | 143 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1946 | 252.2 / 245 / 144-490 |
| Conquest | 1 | 284.0 / 284 / 284-284 |
| Capitals | 155 | 302.4 / 291 / 210-496 |
| Turn limit | 8 | 500.0 / 500 / 500-500 |
| Draw | 2 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 193 | 9.1% |
| India | 167 | 7.9% |
| Byzantium | 204 | 9.7% |
| Germany | 241 | 11.4% |
| Celts | 291 | 13.8% |
| Mongols | 85 | 4.0% |
| Sparta | 210 | 10.0% |
| Athens | 238 | 11.3% |
| Aztecs | 171 | 8.1% |
| Egypt | 243 | 11.5% |
| Rome | 67 | 3.2% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1946 | 92.1% |
| Conquest | 1 | 0.0% |
| Capitals | 155 | 7.3% |
| Turn limit | 8 | 0.4% |
| Draw | 2 | 0.1% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 193 | 12.6% |
| India | 1536 | 167 | 10.9% |
| Byzantium | 1536 | 204 | 13.3% |
| Germany | 1536 | 241 | 15.7% |
| Celts | 1536 | 291 | 18.9% |
| Mongols | 1536 | 85 | 5.5% |
| Sparta | 1536 | 210 | 13.7% |
| Athens | 1536 | 238 | 15.5% |
| Aztecs | 1536 | 171 | 11.1% |
| Egypt | 1536 | 243 | 15.8% |
| Rome | 1536 | 67 | 4.4% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2110 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 193 | 12.6% |
| India | Hard | 1536 | 167 | 10.9% |
| Byzantium | Hard | 1536 | 204 | 13.3% |
| Germany | Hard | 1536 | 241 | 15.7% |
| Celts | Hard | 1536 | 291 | 18.9% |
| Mongols | Hard | 1536 | 85 | 5.5% |
| Sparta | Hard | 1536 | 210 | 13.7% |
| Athens | Hard | 1536 | 238 | 15.5% |
| Aztecs | Hard | 1536 | 171 | 11.1% |
| Egypt | Hard | 1536 | 243 | 15.8% |
| Rome | Hard | 1536 | 67 | 4.4% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 149 | 9.7% | 129 | 162 | 205 | 315 | 469 |
| India | 1536 | 555 | 36.1% | 48 | 88 | 123 | 228 | 387 |
| Byzantium | 1536 | 851 | 55.4% | 70 | 87 | 119 | 179 | 341 |
| Germany | 1536 | 451 | 29.4% | 105 | 134 | 178 | 247 | 432 |
| Celts | 1536 | 1069 | 69.6% | 27 | 186 | 210 | 210 | 284 |
| Mongols | 1536 | 135 | 8.8% | 140 | 175 | 215 | 290 | 406 |
| Sparta | 1536 | 213 | 13.9% | 137 | 177 | 224 | 300 | 447 |
| Athens | 1536 | 625 | 40.7% | 147 | 190 | 255 | 255 | 255 |
| Aztecs | 1536 | 510 | 33.2% | 103 | 196 | 225 | 245 | 411 |
| Egypt | 1536 | 699 | 45.5% | 109 | 194 | 215 | 284 | 454 |
| Rome | 1536 | 44 | 2.9% | 128 | 171 | 223 | 301 | 460 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 635 | 217 | 635 | 410 | 150 | 207 | 0 | - | - | 920 | 198 | 12.9 | 0.7 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 1 | 279 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 144 | 199 | 249 | 324 | 500 |
| Winning team VP | 2 | 10 | 10 | 12 | 18 |
| First Soldier completed (turn, per empire) | 6 | 8 | 13 | 54 | 340 |
| First Settler completed (turn, per empire) | 2 | 11 | 16 | 29 | 226 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 5 | 16 | 23 | 51 | 272 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16126 | 770 |
| First Settler completed | 14635 | 2261 |
| First city founded | 16896 | 0 |
| Second city founded | 15623 | 1273 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 5254 |
| 1 | 2574 |
| 2 | 1820 |
| 3 | 1347 |
| 4 | 1046 |
| 5 | 863 |
| 6 | 659 |
| 7 | 555 |
| 8 | 361 |
| 9 | 283 |
| 10 | 1052 |
| 11 | 572 |
| 12 | 294 |
| 13 | 124 |
| 14 | 58 |
| 15 | 20 |
| 16 | 7 |
| 17 | 5 |
| 18 | 2 |

## End state

- Average game length: 257.0 turns
- Average cities per empire: 4.13
- Average techs per empire: 29.39
- Average eliminations per game: 3.25

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2110 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4742** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 9118 | 615 | 6.7% | 54.0% | 29.1% |
| Wide | 4278 | 1345 | 31.4% | 25.3% | 63.7% |
| Science | 0 | 0 | n/a | 0.0% | 0.0% |
| Turtle/Wonder | 14 | 2 | 14.3% | 0.1% | 0.1% |
| Economic | 751 | 143 | 19.0% | 4.4% | 6.8% |
| Generalist | 2735 | 5 | 0.2% | 16.2% | 0.2% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 18.3% / 2.5% (1950) | n/a / n/a (0) | 32.5% / 5.4% (14) | 22.6% / 4.7% (628) | 85.9% / 1.2% (1748) |
| Wide | 79.1% / 2.5% (1950) | — | n/a / n/a (0) | 59.2% / 0.0% (12) | 56.8% / 3.2% (563) | 96.3% / 0.6% (1614) |
| Science | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) |
| Turtle/Wonder | 62.1% / 5.4% (14) | 40.8% / 0.0% (12) | n/a / n/a (0) | — | 0.0% / 0.0% (1) | 100.0% / 0.0% (11) |
| Economic | 72.7% / 4.7% (628) | 40.1% / 3.2% (563) | n/a / n/a (0) | 100.0% / 0.0% (1) | — | 94.8% / 1.6% (493) |
| Generalist | 12.8% / 1.2% (1748) | 3.1% / 0.6% (1614) | n/a / n/a (0) | 0.0% / 0.0% (11) | 3.5% / 1.6% (493) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 16 / 583 | 150 / 500 | 0 / 0 | 0 / 1 | 27 / 154 | 0 / 298 |
| India | 80 / 896 | 86 / 315 | 0 / 0 | 0 / 0 | 0 / 5 | 1 / 320 |
| Byzantium | 63 / 687 | 120 / 426 | 0 / 0 | 0 / 3 | 21 / 122 | 0 / 298 |
| Germany | 47 / 608 | 177 / 522 | 0 / 0 | 0 / 3 | 16 / 65 | 1 / 338 |
| Celts | 51 / 592 | 232 / 593 | 0 / 0 | 0 / 1 | 8 / 76 | 0 / 274 |
| Mongols | 54 / 1178 | 29 / 97 | 0 / 0 | 0 / 0 | 2 / 7 | 0 / 254 |
| Sparta | 135 / 1262 | 58 / 215 | 0 / 0 | 1 / 3 | 14 / 38 | 2 / 18 |
| Athens | 33 / 562 | 181 / 502 | 0 / 0 | 0 / 1 | 23 / 99 | 1 / 372 |
| Aztecs | 40 / 674 | 120 / 418 | 0 / 0 | 0 / 1 | 11 / 76 | 0 / 367 |
| Egypt | 41 / 647 | 186 / 673 | 0 / 0 | 1 / 1 | 15 / 91 | 0 / 124 |
| Rome | 55 / 1429 | 6 / 17 | 0 / 0 | 0 / 0 | 6 / 18 | 0 / 72 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Science. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2110 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 33020/2112 | 15.634 | 2112/2112 (100.0%) |
| Peace offers | 216836/2112 | 102.669 | 2112/2112 (100.0%) |
| Peace agreements | 26403/2112 | 12.501 | 2111/2112 (100.0%) |
| Battles | 2311258/2112 | 1094.346 | 2112/2112 (100.0%) |
| City captures | 55476/2112 | 26.267 | 2112/2112 (100.0%) |
| Settler captures | 7047/2112 | 3.337 | 1957/2112 (92.7%) |
| Eliminations | 6874/2112 | 3.255 | 2099/2112 (99.4%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 12732/16896 | 12732/16896 | 6738/2110 |
| Faction goals | 8636/16896 | 8636/16896 | 3652/2110 |
| Era objectives | 28664/16896 | 28664/16896 | 9138/2110 |
| Capitals taken | 5293/16896 | 5293/16896 | 3230/2110 |
| Total VP | 55325/16896 | 55325/16896 | 22758/2110 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 157/1426 (11.0%) | 1 |
| Tied leaders (winner in set) | 436/686 (63.6%) | 1 |
| Any leader set | 593/2112 (28.1%) | 2 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15715/16896 | 5 | 21 | 29 | 33 | 256 | -2.1 (2110) |
| Medieval | 14865/16896 | 36 | 59 | 63 | 68 | 282 | -2.2 (2110) |
| Renaissance | 14680/16896 | 67 | 85 | 92 | 104 | 188 | -4.3 (2110) |
| Industrial | 13980/16896 | 92 | 113 | 123 | 144 | 275 | -7.4 (2110) |
| Machine Age | 12302/16896 | 118 | 143 | 156 | 181 | 375 | -9.9 (2110) |
| World War | 9696/16896 | 135 | 167 | 185 | 216 | 362 | -11.7 (2095) |
| Modern | 6568/16896 | 152 | 191 | 215 | 251 | 436 | -11.3 (1868) |
| Future | 3753/16896 | 177 | 216 | 246 | 275 | 420 | -9.2 (1366) |

Research idle turns (techs left, no research set): 7, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16817/16896 | 9 | 3173 BC | 6000 BC |
| Ancient | Bronze Working | 14954/16896 | 18 | 2242 BC | 3300 BC |
| Ancient | Masonry | 16893/16896 | 12 | 2863 BC | 3000 BC |
| Ancient | Currency | 15925/16896 | 27 | 1311 BC | 600 BC |
| Ancient | Writing | 16015/16896 | 24 | 1621 BC | 3200 BC |
| Classical | Mathematics | 15034/16896 | 45 | 251 BC | 300 BC |
| Classical | Engineering | 14930/16896 | 51 | 50 AD | n/a |
| Classical | Iron Working | 15194/16896 | 39 | 551 BC | 1200 BC |
| Classical | Code of Laws | 14887/16896 | 60 | 500 AD | 1754 BC |
| Classical | Philosophy | 14871/16896 | 61 | 530 AD | 500 BC |
| Medieval | Feudalism | 14805/16896 | 76 | 980 AD | n/a |
| Medieval | Machinery | 14832/16896 | 71 | 830 AD | n/a |
| Medieval | Chivalry | 13445/16896 | 82 | 1160 AD | n/a |
| Medieval | Education | 14720/16896 | 88 | 1340 AD | 1088 AD |
| Medieval | Crop Rotation | 14692/16896 | 91 | 1410 AD | n/a |
| Renaissance | Gunpowder | 14628/16896 | 99 | 1490 AD | n/a |
| Renaissance | Metallurgy | 14415/16896 | 110 | 1600 AD | n/a |
| Renaissance | Military Engineering | 14477/16896 | 107 | 1570 AD | n/a |
| Renaissance | Banking | 14137/16896 | 120 | 1700 AD | 1397 AD |
| Renaissance | Printing Press | 14020/16896 | 122 | 1720 AD | 1440 AD |
| Industrial | Rifling | 12911/16896 | 145 | 1824 AD | n/a |
| Industrial | Military Science | 13338/16896 | 137 | 1794 AD | n/a |
| Industrial | Ballistics | 13083/16896 | 149 | 1839 AD | n/a |
| Industrial | Industrialization | 13689/16896 | 132 | 1776 AD | 1769 AD |
| Industrial | Railways | 12309/16896 | 156 | 1865 AD | 1825 AD |
| Machine Age | Replaceable Parts | 11135/16896 | 171 | 1892 AD | 1800 AD |
| Machine Age | Combustion | 11685/16896 | 165 | 1885 AD | 1876 AD |
| Machine Age | Steel | 11100/16896 | 170 | 1891 AD | 1856 AD |
| Machine Age | Flight | 10270/16896 | 180 | 1902 AD | 1903 AD |
| Machine Age | Electricity | 9754/16896 | 185 | 1908 AD | 1879 AD |
| World War | Mass Mobilisation | 8071/16896 | 200 | 1928 AD | n/a |
| World War | Rocketry | 7625/16896 | 204 | 1934 AD | 1926 AD |
| World War | Armoured Warfare | 7250/16896 | 209 | 1941 AD | 1916 AD |
| World War | Air Power | 6899/16896 | 213 | 1947 AD | n/a |
| World War | Electronics | 9001/16896 | 192 | 1916 AD | n/a |
| Modern | Mechanised Warfare | 5002/16896 | 229 | 1983 AD | n/a |
| Modern | Composite Armour | 4576/16896 | 234 | 1995 AD | n/a |
| Modern | Guided Missiles | 4302/16896 | 239 | 2007 AD | n/a |
| Modern | Jet Engines | 4193/16896 | 243 | 2014 AD | 1939 AD |
| Modern | Green Revolution | 5741/16896 | 223 | 1969 AD | n/a |
| Future | Autonomous Systems | 2613/16896 | 256 | 2032 AD | n/a |
| Future | Robotics | 2219/16896 | 264 | 2040 AD | n/a |
| Future | Fusion Power | 2093/16896 | 257 | 2033 AD | n/a |
| Future | Stealth Technology | 3031/16896 | 256 | 2032 AD | n/a |
| Future | Recursive AI | 1853/16896 | 257 | 2033 AD | n/a |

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
| 0 | 0.00 | 37.88 |
| 1 | 68.69 | 8.20 |
| 2 | 20.40 | 3.28 |
| 3 | 5.27 | 0.79 |
| 4 | 1.04 | 0.19 |
| 5 | 0.19 | 0.05 |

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
| 16 | 9311019 | 271 | 872 | 27 | 1 | 3 |
| 17 | 9311020 | 339 | 1253 | 46 | 10 | 4 |
| 18 | 9311021 | 205 | 859 | 23 | 3 | 2 |
| 19 | 9311022 | 279 | 1166 | 24 | 1 | 3 |
| 20 | 9311023 | 244 | 1064 | 24 | 5 | 2 |
| 21 | 9311024 | 314 | 1441 | 33 | 2 | 4 |
| 22 | 9311025 | 274 | 721 | 20 | 1 | 2 |
| 23 | 9311026 | 213 | 813 | 21 | 1 | 2 |
| 24 | 9311027 | 291 | 1436 | 25 | 3 | 6 |
| 25 | 9311028 | 186 | 920 | 20 | 1 | 3 |
| 26 | 9311029 | 274 | 1338 | 25 | 5 | 5 |
| 27 | 9311030 | 194 | 691 | 16 | 4 | 3 |
| 28 | 9311031 | 254 | 1060 | 23 | 5 | 2 |
| 29 | 9311032 | 301 | 1278 | 31 | 3 | 2 |
| 30 | 9311033 | 281 | 1053 | 22 | 1 | 3 |
| 31 | 9311034 | 261 | 936 | 16 | 7 | 4 |
| 32 | 9311035 | 243 | 1327 | 25 | 1 | 3 |
| 33 | 9311036 | 229 | 937 | 27 | 6 | 3 |
| 34 | 9311037 | 307 | 1328 | 28 | 4 | 6 |
| 35 | 9311038 | 293 | 1002 | 17 | 1 | 3 |
| 36 | 9311039 | 238 | 902 | 25 | 2 | 5 |
| 37 | 9311040 | 212 | 754 | 18 | 3 | 4 |
| 38 | 9311041 | 222 | 789 | 17 | 2 | 2 |
| 39 | 9311042 | 233 | 931 | 17 | 1 | 4 |
| 40 | 9311043 | 268 | 1103 | 38 | 2 | 2 |
| 41 | 9311044 | 326 | 1303 | 28 | 1 | 3 |
| 42 | 9311045 | 286 | 1157 | 43 | 5 | 5 |
| 43 | 9311046 | 251 | 1007 | 38 | 1 | 4 |
| 44 | 9311047 | 247 | 906 | 22 | 1 | 3 |
| 45 | 9311048 | 270 | 892 | 20 | 3 | 3 |
| 46 | 9311049 | 254 | 854 | 29 | 2 | 2 |
| 47 | 9311050 | 222 | 992 | 24 | 2 | 3 |
| 48 | 9311051 | 209 | 963 | 24 | 0 | 3 |
| 49 | 9311052 | 280 | 1039 | 30 | 1 | 5 |
| 50 | 9311053 | 201 | 1028 | 25 | 5 | 2 |
| 51 | 9311054 | 343 | 1332 | 26 | 0 | 3 |
| 52 | 9311055 | 243 | 1074 | 35 | 5 | 4 |
| 53 | 9311056 | 230 | 946 | 24 | 5 | 3 |
| 54 | 9311057 | 199 | 942 | 25 | 5 | 3 |
| 55 | 9311058 | 222 | 1076 | 27 | 3 | 4 |
| 56 | 9311059 | 319 | 1552 | 34 | 2 | 3 |
| 57 | 9311060 | 223 | 1014 | 30 | 4 | 1 |
| 58 | 9311061 | 255 | 994 | 23 | 2 | 2 |
| 59 | 9311062 | 229 | 1035 | 28 | 2 | 3 |
| 60 | 9311063 | 214 | 648 | 22 | 5 | 1 |
| 61 | 9311064 | 275 | 1017 | 32 | 9 | 4 |
| 62 | 9311065 | 211 | 836 | 17 | 0 | 3 |
| 63 | 9311066 | 203 | 867 | 21 | 1 | 3 |
| 64 | 9311067 | 238 | 1174 | 18 | 4 | 2 |
| 65 | 9311068 | 233 | 1051 | 24 | 2 | 3 |
| 66 | 9311069 | 215 | 884 | 19 | 2 | 2 |
| 67 | 9311070 | 254 | 1102 | 47 | 3 | 4 |
| 68 | 9311071 | 218 | 1160 | 29 | 1 | 3 |
| 69 | 9311072 | 348 | 1600 | 22 | 4 | 4 |
| 70 | 9311073 | 264 | 1099 | 22 | 2 | 2 |
| 71 | 9311074 | 289 | 1594 | 23 | 4 | 3 |
| 72 | 9311075 | 298 | 1294 | 32 | 7 | 4 |
| 73 | 9311076 | 268 | 1038 | 22 | 12 | 3 |
| 74 | 9311077 | 209 | 1099 | 20 | 1 | 1 |
| 75 | 9311078 | 270 | 1189 | 51 | 8 | 5 |
| 76 | 9311079 | 348 | 1557 | 29 | 10 | 6 |
| 77 | 9311080 | 312 | 1383 | 45 | 1 | 6 |
| 78 | 9311081 | 261 | 1176 | 33 | 3 | 3 |
| 79 | 9311082 | 269 | 1386 | 11 | 3 | 4 |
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
| 104 | 9311107 | 273 | 1192 | 36 | 3 | 5 |
| 105 | 9311108 | 233 | 894 | 14 | 3 | 3 |
| 106 | 9311109 | 223 | 770 | 33 | 3 | 3 |
| 107 | 9311110 | 211 | 967 | 32 | 6 | 1 |
| 108 | 9311111 | 250 | 993 | 25 | 3 | 5 |
| 109 | 9311112 | 236 | 1033 | 27 | 3 | 1 |
| 110 | 9311113 | 223 | 779 | 17 | 2 | 1 |
| 111 | 9311114 | 327 | 1291 | 31 | 6 | 4 |
| 112 | 9311115 | 274 | 1237 | 37 | 2 | 3 |
| 113 | 9311116 | 287 | 1330 | 34 | 4 | 4 |
| 114 | 9311117 | 176 | 759 | 9 | 2 | 2 |
| 115 | 9311118 | 280 | 1255 | 25 | 5 | 5 |
| 116 | 9311119 | 194 | 978 | 24 | 5 | 2 |
| 117 | 9311120 | 337 | 1708 | 36 | 1 | 2 |
| 118 | 9311121 | 229 | 865 | 21 | 5 | 3 |
| 119 | 9311122 | 234 | 766 | 19 | 0 | 4 |
| 120 | 9311123 | 221 | 1034 | 21 | 1 | 3 |
| 121 | 9311124 | 294 | 1171 | 31 | 8 | 3 |
| 122 | 9311125 | 227 | 779 | 21 | 2 | 4 |
| 123 | 9311126 | 328 | 1667 | 38 | 0 | 1 |
| 124 | 9311127 | 268 | 992 | 26 | 1 | 4 |
| 125 | 9311128 | 274 | 1134 | 22 | 0 | 3 |
| 126 | 9311129 | 500 | 1360 | 32 | 3 | 5 |
| 127 | 9311130 | 385 | 1665 | 33 | 4 | 2 |
| 128 | 9311131 | 308 | 1066 | 23 | 5 | 4 |
| 129 | 9311132 | 233 | 838 | 27 | 1 | 5 |
| 130 | 9311133 | 176 | 690 | 14 | 0 | 2 |
| 131 | 9311134 | 235 | 979 | 23 | 4 | 3 |
| 132 | 9311135 | 347 | 1560 | 41 | 1 | 4 |
| 133 | 9311136 | 357 | 1220 | 33 | 5 | 6 |
| 134 | 9311137 | 218 | 793 | 21 | 2 | 1 |
| 135 | 9311138 | 293 | 1556 | 30 | 6 | 1 |
| 136 | 9311139 | 328 | 1342 | 44 | 3 | 4 |
| 137 | 9311140 | 323 | 1076 | 24 | 2 | 4 |
| 138 | 9311141 | 247 | 1191 | 40 | 3 | 3 |
| 139 | 9311142 | 263 | 1320 | 34 | 2 | 5 |
| 140 | 9311143 | 305 | 1248 | 36 | 2 | 5 |
| 141 | 9311144 | 289 | 1218 | 33 | 0 | 4 |
| 142 | 9311145 | 279 | 1250 | 25 | 2 | 5 |
| 143 | 9311146 | 241 | 1063 | 19 | 6 | 2 |
| 144 | 9311147 | 286 | 1362 | 42 | 5 | 2 |
| 145 | 9311148 | 258 | 1101 | 27 | 8 | 3 |
| 146 | 9311149 | 290 | 1440 | 34 | 4 | 3 |
| 147 | 9311150 | 256 | 1005 | 28 | 8 | 3 |
| 148 | 9311151 | 282 | 1108 | 37 | 4 | 3 |
| 149 | 9311152 | 262 | 1174 | 34 | 0 | 4 |
| 150 | 9311153 | 256 | 1151 | 26 | 0 | 2 |
| 151 | 9311154 | 219 | 1065 | 24 | 3 | 2 |
| 152 | 9311155 | 209 | 1009 | 21 | 3 | 2 |
| 153 | 9311156 | 201 | 966 | 19 | 2 | 2 |
| 154 | 9311157 | 312 | 1545 | 37 | 4 | 3 |
| 155 | 9311158 | 235 | 1116 | 34 | 4 | 3 |
| 156 | 9311159 | 186 | 854 | 12 | 3 | 3 |
| 157 | 9311160 | 296 | 1328 | 20 | 4 | 5 |
| 158 | 9311161 | 189 | 758 | 13 | 5 | 2 |
| 159 | 9311162 | 201 | 913 | 10 | 3 | 3 |
| 160 | 9311163 | 217 | 887 | 27 | 3 | 4 |
| 161 | 9311164 | 500 | 2061 | 50 | 4 | 4 |
| 162 | 9311165 | 306 | 1485 | 37 | 8 | 4 |
| 163 | 9311166 | 287 | 1134 | 30 | 2 | 3 |
| 164 | 9311167 | 401 | 1972 | 53 | 4 | 4 |
| 165 | 9311168 | 261 | 1267 | 15 | 5 | 4 |
| 166 | 9311169 | 264 | 1417 | 34 | 9 | 3 |
| 167 | 9311170 | 229 | 663 | 30 | 10 | 5 |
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
| 192 | 9311195 | 313 | 1252 | 46 | 0 | 4 |
| 193 | 9311196 | 258 | 1021 | 37 | 2 | 3 |
| 194 | 9311197 | 249 | 1102 | 12 | 6 | 4 |
| 195 | 9311198 | 273 | 1240 | 38 | 9 | 4 |
| 196 | 9311199 | 193 | 607 | 18 | 6 | 4 |
| 197 | 9311200 | 270 | 1198 | 28 | 6 | 2 |
| 198 | 9311201 | 296 | 1208 | 25 | 9 | 1 |
| 199 | 9311202 | 220 | 906 | 14 | 5 | 2 |
| 200 | 9311203 | 249 | 1182 | 26 | 0 | 3 |
| 201 | 9311204 | 247 | 1181 | 18 | 5 | 2 |
| 202 | 9311205 | 288 | 1086 | 35 | 2 | 4 |
| 203 | 9311206 | 238 | 950 | 19 | 4 | 3 |
| 204 | 9311207 | 267 | 1043 | 25 | 7 | 4 |
| 205 | 9311208 | 229 | 1009 | 24 | 0 | 3 |
| 206 | 9311209 | 192 | 614 | 18 | 1 | 4 |
| 207 | 9311210 | 224 | 896 | 23 | 4 | 4 |
| 208 | 9311211 | 240 | 1088 | 39 | 4 | 3 |
| 209 | 9311212 | 323 | 1188 | 31 | 2 | 2 |
| 210 | 9311213 | 258 | 1179 | 25 | 1 | 3 |
| 211 | 9311214 | 271 | 1285 | 27 | 1 | 5 |
| 212 | 9311215 | 254 | 1129 | 21 | 6 | 5 |
| 213 | 9311216 | 287 | 1035 | 26 | 5 | 3 |
| 214 | 9311217 | 325 | 1352 | 37 | 3 | 5 |
| 215 | 9311218 | 204 | 926 | 19 | 5 | 2 |
| 216 | 9311219 | 286 | 1422 | 44 | 2 | 5 |
| 217 | 9311220 | 270 | 1354 | 37 | 4 | 5 |
| 218 | 9311221 | 220 | 687 | 17 | 3 | 3 |
| 219 | 9311222 | 265 | 1286 | 22 | 2 | 4 |
| 220 | 9311223 | 279 | 1143 | 31 | 5 | 3 |
| 221 | 9311224 | 276 | 1017 | 30 | 3 | 3 |
| 222 | 9311225 | 277 | 1043 | 31 | 1 | 3 |
| 223 | 9311226 | 252 | 1155 | 38 | 2 | 5 |
| 224 | 9311227 | 201 | 817 | 17 | 4 | 3 |
| 225 | 9311228 | 226 | 831 | 20 | 0 | 3 |
| 226 | 9311229 | 215 | 1036 | 22 | 7 | 3 |
| 227 | 9311230 | 334 | 1405 | 40 | 4 | 4 |
| 228 | 9311231 | 253 | 1090 | 26 | 3 | 3 |
| 229 | 9311232 | 196 | 900 | 16 | 3 | 2 |
| 230 | 9311233 | 269 | 1140 | 33 | 1 | 5 |
| 231 | 9311234 | 224 | 971 | 16 | 1 | 3 |
| 232 | 9311235 | 210 | 961 | 22 | 2 | 3 |
| 233 | 9311236 | 288 | 1303 | 39 | 7 | 4 |
| 234 | 9311237 | 231 | 1100 | 30 | 5 | 3 |
| 235 | 9311238 | 329 | 1841 | 46 | 6 | 3 |
| 236 | 9311239 | 257 | 1000 | 27 | 3 | 2 |
| 237 | 9311240 | 351 | 1555 | 26 | 7 | 3 |
| 238 | 9311241 | 212 | 1064 | 29 | 4 | 2 |
| 239 | 9311242 | 224 | 1006 | 26 | 7 | 2 |
| 240 | 9311243 | 210 | 967 | 25 | 1 | 0 |
| 241 | 9311244 | 274 | 1116 | 24 | 3 | 5 |
| 242 | 9311245 | 202 | 870 | 10 | 1 | 3 |
| 243 | 9311246 | 293 | 1496 | 36 | 5 | 3 |
| 244 | 9311247 | 282 | 1253 | 27 | 3 | 4 |
| 245 | 9311248 | 212 | 1180 | 18 | 6 | 3 |
| 246 | 9311249 | 297 | 1411 | 33 | 7 | 3 |
| 247 | 9311250 | 220 | 1002 | 23 | 6 | 2 |
| 248 | 9311251 | 250 | 1270 | 38 | 2 | 3 |
| 249 | 9311252 | 201 | 421 | 11 | 5 | 1 |
| 250 | 9311253 | 266 | 1123 | 21 | 1 | 3 |
| 251 | 9311254 | 224 | 1148 | 14 | 8 | 5 |
| 252 | 9311255 | 292 | 1321 | 44 | 4 | 3 |
| 253 | 9311256 | 206 | 1063 | 23 | 2 | 3 |
| 254 | 9311257 | 200 | 795 | 19 | 5 | 3 |
| 255 | 9311258 | 224 | 960 | 17 | 5 | 3 |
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
| 280 | 9311283 | 411 | 1748 | 40 | 9 | 5 |
| 281 | 9311284 | 201 | 869 | 11 | 4 | 4 |
| 282 | 9311285 | 202 | 994 | 14 | 1 | 3 |
| 283 | 9311286 | 230 | 912 | 27 | 9 | 4 |
| 284 | 9311287 | 301 | 1180 | 30 | 7 | 4 |
| 285 | 9311288 | 278 | 1096 | 31 | 6 | 3 |
| 286 | 9311289 | 233 | 806 | 16 | 3 | 2 |
| 287 | 9311290 | 207 | 952 | 19 | 3 | 2 |
| 288 | 9311291 | 276 | 1316 | 24 | 0 | 2 |
| 289 | 9311292 | 241 | 842 | 25 | 4 | 5 |
| 290 | 9311293 | 315 | 1112 | 46 | 3 | 6 |
| 291 | 9311294 | 224 | 931 | 28 | 5 | 4 |
| 292 | 9311295 | 236 | 946 | 11 | 2 | 2 |
| 293 | 9311296 | 335 | 1460 | 22 | 2 | 4 |
| 294 | 9311297 | 250 | 1204 | 32 | 1 | 5 |
| 295 | 9311298 | 253 | 1075 | 21 | 2 | 2 |
| 296 | 9311299 | 292 | 1218 | 38 | 0 | 4 |
| 297 | 9311300 | 456 | 1970 | 49 | 4 | 4 |
| 298 | 9311301 | 245 | 1100 | 19 | 6 | 3 |
| 299 | 9311302 | 500 | 1806 | 41 | 4 | 4 |
| 300 | 9311303 | 247 | 1003 | 18 | 4 | 2 |
| 301 | 9311304 | 245 | 767 | 24 | 2 | 2 |
| 302 | 9311305 | 355 | 1492 | 31 | 4 | 3 |
| 303 | 9311306 | 254 | 1221 | 28 | 3 | 5 |
| 304 | 9311307 | 174 | 503 | 11 | 1 | 3 |
| 305 | 9311308 | 204 | 915 | 24 | 1 | 5 |
| 306 | 9311309 | 230 | 778 | 24 | 2 | 2 |
| 307 | 9311310 | 318 | 1164 | 22 | 3 | 4 |
| 308 | 9311311 | 198 | 905 | 20 | 0 | 2 |
| 309 | 9311312 | 227 | 951 | 24 | 0 | 3 |
| 310 | 9311313 | 258 | 914 | 21 | 2 | 3 |
| 311 | 9311314 | 319 | 1142 | 29 | 3 | 5 |
| 312 | 9311315 | 315 | 1683 | 46 | 4 | 4 |
| 313 | 9311316 | 256 | 1233 | 31 | 3 | 5 |
| 314 | 9311317 | 245 | 999 | 25 | 0 | 4 |
| 315 | 9311318 | 201 | 896 | 21 | 3 | 4 |
| 316 | 9311319 | 240 | 1009 | 34 | 0 | 4 |
| 317 | 9311320 | 290 | 1147 | 34 | 4 | 3 |
| 318 | 9311321 | 256 | 943 | 18 | 1 | 4 |
| 319 | 9311322 | 331 | 1398 | 41 | 2 | 4 |
| 320 | 9311323 | 351 | 1599 | 25 | 4 | 2 |
| 321 | 9311324 | 250 | 945 | 31 | 2 | 4 |
| 322 | 9311325 | 233 | 1115 | 32 | 2 | 4 |
| 323 | 9311326 | 243 | 1237 | 23 | 0 | 2 |
| 324 | 9311327 | 205 | 1022 | 18 | 2 | 4 |
| 325 | 9311328 | 327 | 1470 | 48 | 2 | 2 |
| 326 | 9311329 | 295 | 1359 | 40 | 5 | 3 |
| 327 | 9311330 | 231 | 861 | 25 | 4 | 3 |
| 328 | 9311331 | 294 | 1325 | 25 | 3 | 3 |
| 329 | 9311332 | 223 | 1051 | 26 | 7 | 2 |
| 330 | 9311333 | 264 | 1163 | 31 | 2 | 4 |
| 331 | 9311334 | 232 | 1268 | 16 | 3 | 2 |
| 332 | 9311335 | 323 | 1446 | 26 | 1 | 2 |
| 333 | 9311336 | 332 | 1566 | 28 | 3 | 6 |
| 334 | 9311337 | 233 | 886 | 24 | 5 | 4 |
| 335 | 9311338 | 231 | 934 | 26 | 2 | 4 |
| 336 | 9311339 | 254 | 1160 | 29 | 5 | 2 |
| 337 | 9311340 | 274 | 1462 | 37 | 0 | 2 |
| 338 | 9311341 | 202 | 1042 | 19 | 2 | 1 |
| 339 | 9311342 | 233 | 1173 | 29 | 3 | 3 |
| 340 | 9311343 | 250 | 1226 | 31 | 4 | 2 |
| 341 | 9311344 | 225 | 1248 | 28 | 1 | 2 |
| 342 | 9311345 | 330 | 1822 | 50 | 5 | 5 |
| 343 | 9311346 | 302 | 1315 | 28 | 2 | 4 |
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
| 368 | 9311371 | 177 | 805 | 20 | 8 | 3 |
| 369 | 9311372 | 308 | 1409 | 38 | 3 | 3 |
| 370 | 9311373 | 263 | 1157 | 16 | 3 | 3 |
| 371 | 9311374 | 307 | 1444 | 36 | 5 | 4 |
| 372 | 9311375 | 220 | 1132 | 20 | 3 | 1 |
| 373 | 9311376 | 250 | 1153 | 36 | 3 | 3 |
| 374 | 9311377 | 283 | 1372 | 30 | 7 | 3 |
| 375 | 9311378 | 197 | 885 | 24 | 1 | 3 |
| 376 | 9311379 | 230 | 908 | 27 | 6 | 4 |
| 377 | 9311380 | 275 | 1155 | 24 | 2 | 6 |
| 378 | 9311381 | 227 | 1074 | 25 | 2 | 3 |
| 379 | 9311382 | 282 | 938 | 31 | 4 | 4 |
| 380 | 9311383 | 351 | 1548 | 29 | 3 | 3 |
| 381 | 9311384 | 303 | 1342 | 32 | 1 | 3 |
| 382 | 9311385 | 248 | 823 | 16 | 1 | 3 |
| 383 | 9311386 | 211 | 886 | 8 | 2 | 4 |
| 384 | 9311387 | 231 | 1209 | 20 | 3 | 4 |
| 385 | 9311388 | 225 | 764 | 22 | 3 | 4 |
| 386 | 9311389 | 215 | 1021 | 13 | 2 | 4 |
| 387 | 9311390 | 261 | 857 | 24 | 2 | 5 |
| 388 | 9311391 | 290 | 1105 | 34 | 4 | 4 |
| 389 | 9311392 | 219 | 866 | 22 | 2 | 4 |
| 390 | 9311393 | 319 | 1354 | 40 | 5 | 4 |
| 391 | 9311394 | 234 | 840 | 21 | 5 | 5 |
| 392 | 9311395 | 227 | 966 | 27 | 4 | 4 |
| 393 | 9311396 | 216 | 919 | 19 | 3 | 3 |
| 394 | 9311397 | 231 | 1057 | 28 | 2 | 2 |
| 395 | 9311398 | 212 | 756 | 21 | 1 | 3 |
| 396 | 9311399 | 228 | 795 | 16 | 4 | 1 |
| 397 | 9311400 | 229 | 1074 | 21 | 2 | 3 |
| 398 | 9311401 | 258 | 1120 | 33 | 0 | 4 |
| 399 | 9311402 | 286 | 1111 | 29 | 1 | 4 |
| 400 | 9311403 | 212 | 870 | 27 | 7 | 2 |
| 401 | 9311404 | 241 | 888 | 23 | 1 | 3 |
| 402 | 9311405 | 246 | 1038 | 25 | 1 | 3 |
| 403 | 9311406 | 237 | 1080 | 27 | 1 | 4 |
| 404 | 9311407 | 216 | 667 | 19 | 2 | 2 |
| 405 | 9311408 | 244 | 910 | 22 | 3 | 4 |
| 406 | 9311409 | 500 | 1777 | 47 | 4 | 6 |
| 407 | 9311410 | 217 | 874 | 16 | 5 | 4 |
| 408 | 9311411 | 243 | 1190 | 32 | 4 | 4 |
| 409 | 9311412 | 193 | 1120 | 25 | 1 | 1 |
| 410 | 9311413 | 286 | 1085 | 36 | 5 | 3 |
| 411 | 9311414 | 194 | 780 | 20 | 3 | 1 |
| 412 | 9311415 | 273 | 1088 | 41 | 5 | 3 |
| 413 | 9311416 | 195 | 692 | 15 | 4 | 1 |
| 414 | 9311417 | 226 | 1068 | 26 | 5 | 2 |
| 415 | 9311418 | 176 | 648 | 16 | 3 | 2 |
| 416 | 9311419 | 266 | 1392 | 24 | 2 | 4 |
| 417 | 9311420 | 238 | 1043 | 29 | 1 | 4 |
| 418 | 9311421 | 230 | 1068 | 21 | 6 | 3 |
| 419 | 9311422 | 184 | 854 | 12 | 4 | 1 |
| 420 | 9311423 | 313 | 1592 | 29 | 0 | 2 |
| 421 | 9311424 | 262 | 1518 | 24 | 5 | 3 |
| 422 | 9311425 | 342 | 1827 | 51 | 8 | 3 |
| 423 | 9311426 | 220 | 793 | 23 | 9 | 3 |
| 424 | 9311427 | 256 | 1147 | 25 | 6 | 2 |
| 425 | 9311428 | 199 | 706 | 17 | 6 | 3 |
| 426 | 9311429 | 340 | 1530 | 43 | 5 | 4 |
| 427 | 9311430 | 427 | 1432 | 46 | 2 | 3 |
| 428 | 9311431 | 255 | 1468 | 35 | 3 | 3 |
| 429 | 9311432 | 235 | 1132 | 21 | 1 | 3 |
| 430 | 9311433 | 196 | 1115 | 22 | 3 | 1 |
| 431 | 9311434 | 333 | 1468 | 32 | 7 | 4 |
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
| 456 | 9311459 | 200 | 829 | 26 | 5 | 1 |
| 457 | 9311460 | 232 | 991 | 18 | 3 | 4 |
| 458 | 9311461 | 193 | 719 | 17 | 5 | 2 |
| 459 | 9311462 | 206 | 660 | 11 | 7 | 4 |
| 460 | 9311463 | 255 | 1022 | 32 | 1 | 4 |
| 461 | 9311464 | 238 | 828 | 22 | 4 | 4 |
| 462 | 9311465 | 228 | 1135 | 11 | 6 | 3 |
| 463 | 9311466 | 257 | 1179 | 30 | 3 | 4 |
| 464 | 9311467 | 316 | 1189 | 29 | 3 | 5 |
| 465 | 9311468 | 268 | 1309 | 22 | 1 | 1 |
| 466 | 9311469 | 235 | 879 | 15 | 5 | 2 |
| 467 | 9311470 | 319 | 1184 | 26 | 2 | 3 |
| 468 | 9311471 | 291 | 1430 | 40 | 5 | 4 |
| 469 | 9311472 | 211 | 871 | 25 | 1 | 2 |
| 470 | 9311473 | 268 | 903 | 19 | 5 | 5 |
| 471 | 9311474 | 380 | 1502 | 33 | 2 | 5 |
| 472 | 9311475 | 257 | 716 | 29 | 2 | 5 |
| 473 | 9311476 | 278 | 1310 | 21 | 2 | 4 |
| 474 | 9311477 | 166 | 675 | 24 | 3 | 3 |
| 475 | 9311478 | 183 | 824 | 15 | 6 | 5 |
| 476 | 9311479 | 276 | 1197 | 33 | 3 | 3 |
| 477 | 9311480 | 201 | 917 | 26 | 3 | 3 |
| 478 | 9311481 | 263 | 1069 | 37 | 1 | 4 |
| 479 | 9311482 | 207 | 748 | 15 | 1 | 1 |
| 480 | 9311483 | 268 | 1215 | 29 | 3 | 1 |
| 481 | 9311484 | 229 | 1016 | 30 | 2 | 4 |
| 482 | 9311485 | 256 | 1031 | 44 | 2 | 3 |
| 483 | 9311486 | 213 | 966 | 26 | 2 | 4 |
| 484 | 9311487 | 290 | 1136 | 35 | 2 | 5 |
| 485 | 9311488 | 323 | 1360 | 28 | 1 | 4 |
| 486 | 9311489 | 189 | 901 | 16 | 4 | 1 |
| 487 | 9311490 | 369 | 1696 | 56 | 5 | 4 |
| 488 | 9311491 | 258 | 1006 | 31 | 2 | 4 |
| 489 | 9311492 | 315 | 1427 | 34 | 1 | 1 |
| 490 | 9311493 | 192 | 716 | 24 | 2 | 5 |
| 491 | 9311494 | 287 | 1448 | 39 | 2 | 3 |
| 492 | 9311495 | 178 | 687 | 13 | 0 | 2 |
| 493 | 9311496 | 174 | 686 | 14 | 0 | 3 |
| 494 | 9311497 | 227 | 1060 | 25 | 1 | 1 |
| 495 | 9311498 | 254 | 1221 | 17 | 3 | 1 |
| 496 | 9311499 | 336 | 1604 | 53 | 0 | 5 |
| 497 | 9311500 | 233 | 901 | 23 | 4 | 1 |
| 498 | 9311501 | 274 | 1023 | 34 | 1 | 3 |
| 499 | 9311502 | 197 | 901 | 18 | 6 | 2 |
| 500 | 9311503 | 296 | 1346 | 38 | 3 | 5 |
| 501 | 9311504 | 268 | 1180 | 30 | 6 | 3 |
| 502 | 9311505 | 214 | 1044 | 32 | 1 | 3 |
| 503 | 9311506 | 216 | 842 | 15 | 3 | 1 |
| 504 | 9311507 | 219 | 1023 | 29 | 3 | 2 |
| 505 | 9311508 | 291 | 1248 | 38 | 6 | 2 |
| 506 | 9311509 | 174 | 574 | 11 | 3 | 1 |
| 507 | 9311510 | 306 | 1410 | 39 | 1 | 4 |
| 508 | 9311511 | 257 | 1209 | 42 | 0 | 3 |
| 509 | 9311512 | 213 | 878 | 33 | 3 | 1 |
| 510 | 9311513 | 246 | 1064 | 17 | 2 | 4 |
| 511 | 9311514 | 225 | 905 | 15 | 3 | 2 |
| 512 | 9311515 | 260 | 1178 | 17 | 8 | 3 |
| 513 | 9311516 | 274 | 1220 | 36 | 8 | 4 |
| 514 | 9311517 | 222 | 1222 | 23 | 3 | 4 |
| 515 | 9311518 | 252 | 921 | 24 | 3 | 5 |
| 516 | 9311519 | 224 | 1064 | 25 | 3 | 3 |
| 517 | 9311520 | 310 | 1364 | 31 | 2 | 4 |
| 518 | 9311521 | 278 | 1431 | 23 | 4 | 4 |
| 519 | 9311522 | 353 | 1540 | 45 | 7 | 5 |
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
| 544 | 9311547 | 277 | 1131 | 30 | 1 | 2 |
| 545 | 9311548 | 333 | 1710 | 31 | 2 | 4 |
| 546 | 9311549 | 299 | 1511 | 30 | 10 | 3 |
| 547 | 9311550 | 267 | 1355 | 28 | 1 | 3 |
| 548 | 9311551 | 178 | 698 | 15 | 0 | 3 |
| 549 | 9311552 | 255 | 1198 | 20 | 1 | 2 |
| 550 | 9311553 | 301 | 1435 | 33 | 7 | 3 |
| 551 | 9311554 | 242 | 977 | 30 | 1 | 2 |
| 552 | 9311555 | 364 | 1539 | 34 | 5 | 2 |
| 553 | 9311556 | 298 | 1317 | 36 | 5 | 4 |
| 554 | 9311557 | 225 | 884 | 22 | 3 | 3 |
| 555 | 9311558 | 319 | 1639 | 40 | 0 | 4 |
| 556 | 9311559 | 276 | 1166 | 39 | 2 | 3 |
| 557 | 9311560 | 272 | 956 | 35 | 3 | 4 |
| 558 | 9311561 | 244 | 1202 | 23 | 1 | 3 |
| 559 | 9311562 | 259 | 865 | 15 | 1 | 4 |
| 560 | 9311563 | 272 | 1248 | 27 | 2 | 3 |
| 561 | 9311564 | 294 | 910 | 21 | 2 | 5 |
| 562 | 9311565 | 228 | 923 | 23 | 5 | 3 |
| 563 | 9311566 | 296 | 1391 | 30 | 4 | 5 |
| 564 | 9311567 | 365 | 1268 | 25 | 6 | 3 |
| 565 | 9311568 | 248 | 896 | 20 | 6 | 5 |
| 566 | 9311569 | 360 | 2008 | 26 | 2 | 5 |
| 567 | 9311570 | 239 | 861 | 14 | 1 | 1 |
| 568 | 9311571 | 258 | 993 | 31 | 3 | 5 |
| 569 | 9311572 | 195 | 608 | 10 | 6 | 2 |
| 570 | 9311573 | 314 | 1209 | 28 | 2 | 5 |
| 571 | 9311574 | 263 | 1134 | 29 | 1 | 3 |
| 572 | 9311575 | 292 | 1159 | 39 | 2 | 5 |
| 573 | 9311576 | 220 | 1077 | 24 | 3 | 3 |
| 574 | 9311577 | 249 | 1293 | 34 | 1 | 3 |
| 575 | 9311578 | 238 | 1200 | 27 | 6 | 2 |
| 576 | 9311579 | 187 | 691 | 21 | 5 | 4 |
| 577 | 9311580 | 452 | 2235 | 41 | 0 | 4 |
| 578 | 9311581 | 234 | 1230 | 32 | 2 | 4 |
| 579 | 9311582 | 301 | 1203 | 42 | 2 | 4 |
| 580 | 9311583 | 247 | 912 | 23 | 4 | 3 |
| 581 | 9311584 | 221 | 1040 | 26 | 2 | 2 |
| 582 | 9311585 | 199 | 1016 | 27 | 11 | 3 |
| 583 | 9311586 | 159 | 584 | 15 | 0 | 3 |
| 584 | 9311587 | 401 | 1925 | 51 | 5 | 4 |
| 585 | 9311588 | 281 | 1071 | 32 | 1 | 4 |
| 586 | 9311589 | 201 | 860 | 13 | 7 | 3 |
| 587 | 9311590 | 160 | 515 | 11 | 8 | 1 |
| 588 | 9311591 | 248 | 1073 | 32 | 2 | 4 |
| 589 | 9311592 | 230 | 892 | 32 | 6 | 3 |
| 590 | 9311593 | 223 | 993 | 24 | 4 | 2 |
| 591 | 9311594 | 234 | 1161 | 35 | 2 | 5 |
| 592 | 9311595 | 196 | 813 | 11 | 5 | 4 |
| 593 | 9311596 | 289 | 1475 | 23 | 0 | 4 |
| 594 | 9311597 | 248 | 1249 | 26 | 3 | 4 |
| 595 | 9311598 | 159 | 565 | 13 | 4 | 1 |
| 596 | 9311599 | 191 | 818 | 19 | 1 | 2 |
| 597 | 9311600 | 194 | 979 | 12 | 3 | 0 |
| 598 | 9311601 | 224 | 978 | 23 | 6 | 3 |
| 599 | 9311602 | 316 | 1693 | 28 | 1 | 4 |
| 600 | 9311603 | 216 | 1065 | 28 | 7 | 4 |
| 601 | 9311604 | 249 | 1186 | 24 | 5 | 4 |
| 602 | 9311605 | 261 | 1374 | 18 | 11 | 2 |
| 603 | 9311606 | 219 | 1052 | 19 | 5 | 4 |
| 604 | 9311607 | 263 | 1058 | 25 | 2 | 2 |
| 605 | 9311608 | 206 | 798 | 25 | 6 | 4 |
| 606 | 9311609 | 212 | 1084 | 18 | 2 | 1 |
| 607 | 9311610 | 320 | 1554 | 46 | 5 | 3 |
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
| 632 | 9311635 | 331 | 1546 | 29 | 4 | 2 |
| 633 | 9311636 | 188 | 955 | 18 | 3 | 4 |
| 634 | 9311637 | 289 | 863 | 34 | 5 | 4 |
| 635 | 9311638 | 280 | 1021 | 21 | 1 | 3 |
| 636 | 9311639 | 210 | 1031 | 20 | 6 | 3 |
| 637 | 9311640 | 176 | 689 | 14 | 6 | 2 |
| 638 | 9311641 | 195 | 680 | 25 | 1 | 3 |
| 639 | 9311642 | 215 | 676 | 27 | 2 | 4 |
| 640 | 9311643 | 245 | 1037 | 23 | 2 | 4 |
| 641 | 9311644 | 343 | 1302 | 30 | 7 | 4 |
| 642 | 9311645 | 242 | 635 | 19 | 3 | 5 |
| 643 | 9311646 | 270 | 1107 | 15 | 8 | 3 |
| 644 | 9311647 | 213 | 900 | 14 | 2 | 4 |
| 645 | 9311648 | 282 | 1174 | 42 | 3 | 5 |
| 646 | 9311649 | 196 | 743 | 21 | 1 | 3 |
| 647 | 9311650 | 289 | 1080 | 24 | 11 | 1 |
| 648 | 9311651 | 262 | 1515 | 35 | 1 | 2 |
| 649 | 9311652 | 210 | 831 | 20 | 3 | 3 |
| 650 | 9311653 | 254 | 1225 | 26 | 6 | 3 |
| 651 | 9311654 | 321 | 922 | 33 | 5 | 5 |
| 652 | 9311655 | 275 | 873 | 16 | 4 | 4 |
| 653 | 9311656 | 241 | 934 | 16 | 1 | 3 |
| 654 | 9311657 | 233 | 754 | 34 | 4 | 4 |
| 655 | 9311658 | 258 | 910 | 11 | 9 | 6 |
| 656 | 9311659 | 297 | 1455 | 30 | 5 | 3 |
| 657 | 9311660 | 303 | 1276 | 29 | 1 | 3 |
| 658 | 9311661 | 246 | 969 | 27 | 2 | 4 |
| 659 | 9311662 | 281 | 1408 | 43 | 5 | 4 |
| 660 | 9311663 | 286 | 1282 | 29 | 4 | 3 |
| 661 | 9311664 | 225 | 891 | 19 | 2 | 4 |
| 662 | 9311665 | 164 | 473 | 15 | 2 | 2 |
| 663 | 9311666 | 224 | 993 | 28 | 3 | 4 |
| 664 | 9311667 | 179 | 523 | 20 | 4 | 4 |
| 665 | 9311668 | 178 | 660 | 22 | 0 | 2 |
| 666 | 9311669 | 208 | 906 | 21 | 1 | 4 |
| 667 | 9311670 | 324 | 1471 | 45 | 1 | 3 |
| 668 | 9311671 | 258 | 948 | 19 | 3 | 4 |
| 669 | 9311672 | 223 | 748 | 24 | 3 | 3 |
| 670 | 9311673 | 186 | 692 | 16 | 2 | 1 |
| 671 | 9311674 | 242 | 932 | 39 | 5 | 4 |
| 672 | 9311675 | 255 | 1278 | 26 | 0 | 3 |
| 673 | 9311676 | 230 | 1127 | 38 | 1 | 3 |
| 674 | 9311677 | 233 | 1045 | 17 | 1 | 4 |
| 675 | 9311678 | 186 | 875 | 31 | 1 | 3 |
| 676 | 9311679 | 212 | 755 | 16 | 4 | 2 |
| 677 | 9311680 | 189 | 964 | 33 | 2 | 1 |
| 678 | 9311681 | 273 | 1382 | 37 | 3 | 2 |
| 679 | 9311682 | 188 | 773 | 19 | 2 | 2 |
| 680 | 9311683 | 193 | 919 | 11 | 4 | 1 |
| 681 | 9311684 | 265 | 1139 | 35 | 3 | 2 |
| 682 | 9311685 | 189 | 766 | 17 | 4 | 3 |
| 683 | 9311686 | 316 | 1566 | 29 | 1 | 3 |
| 684 | 9311687 | 236 | 1056 | 18 | 4 | 1 |
| 685 | 9311688 | 408 | 1876 | 42 | 7 | 4 |
| 686 | 9311689 | 200 | 866 | 12 | 1 | 2 |
| 687 | 9311690 | 186 | 888 | 13 | 6 | 3 |
| 688 | 9311691 | 220 | 1032 | 26 | 6 | 1 |
| 689 | 9311692 | 222 | 1091 | 27 | 6 | 2 |
| 690 | 9311693 | 236 | 1205 | 24 | 2 | 2 |
| 691 | 9311694 | 200 | 1028 | 14 | 4 | 3 |
| 692 | 9311695 | 231 | 1129 | 25 | 1 | 4 |
| 693 | 9311696 | 261 | 1137 | 33 | 3 | 4 |
| 694 | 9311697 | 202 | 772 | 18 | 4 | 2 |
| 695 | 9311698 | 236 | 930 | 21 | 1 | 3 |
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
| 720 | 9311723 | 340 | 1675 | 34 | 7 | 5 |
| 721 | 9311724 | 199 | 934 | 12 | 1 | 2 |
| 722 | 9311725 | 230 | 913 | 8 | 0 | 5 |
| 723 | 9311726 | 255 | 1239 | 24 | 4 | 6 |
| 724 | 9311727 | 295 | 1077 | 44 | 2 | 5 |
| 725 | 9311728 | 212 | 892 | 10 | 4 | 1 |
| 726 | 9311729 | 229 | 916 | 18 | 2 | 4 |
| 727 | 9311730 | 156 | 568 | 12 | 5 | 3 |
| 728 | 9311731 | 261 | 1052 | 18 | 3 | 5 |
| 729 | 9311732 | 185 | 673 | 14 | 2 | 1 |
| 730 | 9311733 | 233 | 1015 | 15 | 8 | 5 |
| 731 | 9311734 | 207 | 678 | 20 | 9 | 2 |
| 732 | 9311735 | 272 | 1224 | 29 | 3 | 3 |
| 733 | 9311736 | 215 | 852 | 19 | 3 | 3 |
| 734 | 9311737 | 303 | 1166 | 27 | 4 | 5 |
| 735 | 9311738 | 237 | 1366 | 15 | 4 | 3 |
| 736 | 9311739 | 251 | 682 | 14 | 4 | 4 |
| 737 | 9311740 | 223 | 877 | 18 | 4 | 4 |
| 738 | 9311741 | 196 | 932 | 19 | 2 | 4 |
| 739 | 9311742 | 348 | 1405 | 34 | 4 | 4 |
| 740 | 9311743 | 235 | 987 | 12 | 2 | 3 |
| 741 | 9311744 | 336 | 1450 | 37 | 3 | 4 |
| 742 | 9311745 | 177 | 787 | 17 | 5 | 3 |
| 743 | 9311746 | 340 | 1144 | 38 | 4 | 2 |
| 744 | 9311747 | 180 | 786 | 14 | 1 | 5 |
| 745 | 9311748 | 444 | 1895 | 45 | 1 | 4 |
| 746 | 9311749 | 258 | 1057 | 23 | 2 | 4 |
| 747 | 9311750 | 213 | 874 | 29 | 3 | 2 |
| 748 | 9311751 | 244 | 1105 | 28 | 4 | 3 |
| 749 | 9311752 | 271 | 1026 | 31 | 1 | 3 |
| 750 | 9311753 | 320 | 1289 | 34 | 4 | 5 |
| 751 | 9311754 | 242 | 900 | 30 | 4 | 4 |
| 752 | 9311755 | 248 | 1302 | 30 | 7 | 2 |
| 753 | 9311756 | 264 | 1146 | 21 | 1 | 3 |
| 754 | 9311757 | 284 | 1331 | 25 | 6 | 2 |
| 755 | 9311758 | 236 | 906 | 30 | 3 | 2 |
| 756 | 9311759 | 351 | 1736 | 41 | 6 | 1 |
| 757 | 9311760 | 256 | 897 | 30 | 2 | 5 |
| 758 | 9311761 | 201 | 892 | 19 | 3 | 2 |
| 759 | 9311762 | 242 | 1058 | 24 | 1 | 4 |
| 760 | 9311763 | 228 | 753 | 15 | 5 | 1 |
| 761 | 9311764 | 251 | 1082 | 28 | 14 | 2 |
| 762 | 9311765 | 203 | 710 | 20 | 7 | 4 |
| 763 | 9311766 | 408 | 2151 | 38 | 3 | 3 |
| 764 | 9311767 | 383 | 2152 | 64 | 3 | 3 |
| 765 | 9311768 | 375 | 1768 | 42 | 7 | 3 |
| 766 | 9311769 | 252 | 1135 | 41 | 2 | 3 |
| 767 | 9311770 | 257 | 1155 | 35 | 2 | 2 |
| 768 | 9311771 | 355 | 1491 | 40 | 10 | 3 |
| 769 | 9311772 | 491 | 2381 | 52 | 7 | 3 |
| 770 | 9311773 | 332 | 1577 | 42 | 3 | 2 |
| 771 | 9311774 | 187 | 778 | 18 | 4 | 4 |
| 772 | 9311775 | 264 | 1203 | 22 | 7 | 1 |
| 773 | 9311776 | 279 | 1176 | 27 | 7 | 4 |
| 774 | 9311777 | 242 | 1132 | 20 | 1 | 4 |
| 775 | 9311778 | 235 | 707 | 22 | 2 | 3 |
| 776 | 9311779 | 230 | 886 | 16 | 5 | 5 |
| 777 | 9311780 | 219 | 961 | 17 | 5 | 3 |
| 778 | 9311781 | 227 | 986 | 20 | 0 | 2 |
| 779 | 9311782 | 237 | 1013 | 17 | 5 | 3 |
| 780 | 9311783 | 249 | 1209 | 31 | 4 | 5 |
| 781 | 9311784 | 182 | 913 | 5 | 4 | 2 |
| 782 | 9311785 | 239 | 969 | 34 | 4 | 5 |
| 783 | 9311786 | 208 | 894 | 21 | 4 | 3 |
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
| 808 | 9311811 | 267 | 1060 | 24 | 6 | 2 |
| 809 | 9311812 | 207 | 1072 | 22 | 7 | 4 |
| 810 | 9311813 | 236 | 847 | 24 | 2 | 2 |
| 811 | 9311814 | 324 | 1245 | 37 | 6 | 5 |
| 812 | 9311815 | 216 | 1107 | 22 | 2 | 2 |
| 813 | 9311816 | 303 | 1321 | 49 | 7 | 4 |
| 814 | 9311817 | 258 | 1366 | 19 | 9 | 4 |
| 815 | 9311818 | 227 | 921 | 21 | 3 | 3 |
| 816 | 9311819 | 213 | 760 | 25 | 2 | 3 |
| 817 | 9311820 | 234 | 933 | 19 | 0 | 4 |
| 818 | 9311821 | 358 | 1789 | 39 | 3 | 5 |
| 819 | 9311822 | 231 | 858 | 24 | 0 | 6 |
| 820 | 9311823 | 201 | 718 | 18 | 4 | 3 |
| 821 | 9311824 | 279 | 1103 | 22 | 3 | 6 |
| 822 | 9311825 | 265 | 1112 | 21 | 3 | 3 |
| 823 | 9311826 | 281 | 1188 | 30 | 4 | 2 |
| 824 | 9311827 | 228 | 983 | 23 | 6 | 4 |
| 825 | 9311828 | 201 | 778 | 22 | 4 | 1 |
| 826 | 9311829 | 500 | 2575 | 57 | 6 | 4 |
| 827 | 9311830 | 352 | 1865 | 33 | 4 | 5 |
| 828 | 9311831 | 322 | 1328 | 24 | 2 | 2 |
| 829 | 9311832 | 307 | 1458 | 19 | 1 | 5 |
| 830 | 9311833 | 246 | 1077 | 15 | 5 | 4 |
| 831 | 9311834 | 317 | 1529 | 36 | 2 | 3 |
| 832 | 9311835 | 237 | 899 | 19 | 2 | 4 |
| 833 | 9311836 | 226 | 812 | 16 | 4 | 2 |
| 834 | 9311837 | 195 | 912 | 22 | 4 | 3 |
| 835 | 9311838 | 241 | 1379 | 30 | 5 | 2 |
| 836 | 9311839 | 282 | 1464 | 39 | 3 | 1 |
| 837 | 9311840 | 210 | 883 | 25 | 0 | 4 |
| 838 | 9311841 | 286 | 1530 | 38 | 1 | 5 |
| 839 | 9311842 | 326 | 1546 | 50 | 7 | 4 |
| 840 | 9311843 | 206 | 1072 | 20 | 0 | 2 |
| 841 | 9311844 | 254 | 1199 | 25 | 1 | 3 |
| 842 | 9311845 | 221 | 824 | 24 | 0 | 4 |
| 843 | 9311846 | 270 | 1220 | 37 | 2 | 3 |
| 844 | 9311847 | 186 | 751 | 22 | 6 | 1 |
| 845 | 9311848 | 260 | 993 | 31 | 8 | 3 |
| 846 | 9311849 | 221 | 913 | 26 | 4 | 1 |
| 847 | 9311850 | 356 | 1360 | 46 | 6 | 3 |
| 848 | 9311851 | 170 | 654 | 15 | 4 | 1 |
| 849 | 9311852 | 267 | 1215 | 32 | 3 | 5 |
| 850 | 9311853 | 383 | 1324 | 51 | 2 | 4 |
| 851 | 9311854 | 253 | 1013 | 30 | 5 | 3 |
| 852 | 9311855 | 205 | 1044 | 25 | 6 | 2 |
| 853 | 9311856 | 314 | 1470 | 29 | 3 | 3 |
| 854 | 9311857 | 202 | 1133 | 20 | 1 | 1 |
| 855 | 9311858 | 191 | 935 | 22 | 3 | 1 |
| 856 | 9311859 | 273 | 1090 | 30 | 3 | 3 |
| 857 | 9311860 | 274 | 1413 | 31 | 3 | 4 |
| 858 | 9311861 | 218 | 840 | 27 | 4 | 2 |
| 859 | 9311862 | 246 | 1051 | 29 | 7 | 2 |
| 860 | 9311863 | 229 | 1103 | 36 | 5 | 3 |
| 861 | 9311864 | 255 | 1183 | 30 | 5 | 2 |
| 862 | 9311865 | 240 | 1026 | 25 | 3 | 2 |
| 863 | 9311866 | 375 | 1724 | 45 | 1 | 4 |
| 864 | 9311867 | 311 | 1754 | 36 | 6 | 3 |
| 865 | 9311868 | 257 | 1323 | 33 | 4 | 4 |
| 866 | 9311869 | 239 | 996 | 25 | 3 | 4 |
| 867 | 9311870 | 293 | 1154 | 31 | 2 | 3 |
| 868 | 9311871 | 285 | 1274 | 21 | 4 | 3 |
| 869 | 9311872 | 496 | 2700 | 28 | 7 | 4 |
| 870 | 9311873 | 263 | 980 | 21 | 3 | 4 |
| 871 | 9311874 | 500 | 2003 | 39 | 4 | 5 |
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
| 896 | 9311899 | 231 | 969 | 25 | 6 | 3 |
| 897 | 9311900 | 256 | 1077 | 32 | 3 | 4 |
| 898 | 9311901 | 192 | 731 | 18 | 5 | 4 |
| 899 | 9311902 | 262 | 1146 | 20 | 5 | 5 |
| 900 | 9311903 | 196 | 878 | 24 | 2 | 2 |
| 901 | 9311904 | 245 | 1071 | 25 | 3 | 4 |
| 902 | 9311905 | 360 | 1442 | 29 | 4 | 5 |
| 903 | 9311906 | 315 | 1262 | 23 | 6 | 4 |
| 904 | 9311907 | 259 | 1147 | 36 | 7 | 5 |
| 905 | 9311908 | 242 | 1083 | 26 | 3 | 3 |
| 906 | 9311909 | 249 | 1153 | 15 | 2 | 6 |
| 907 | 9311910 | 220 | 910 | 12 | 3 | 4 |
| 908 | 9311911 | 225 | 1122 | 22 | 3 | 4 |
| 909 | 9311912 | 246 | 1146 | 26 | 1 | 2 |
| 910 | 9311913 | 209 | 835 | 27 | 3 | 3 |
| 911 | 9311914 | 245 | 1034 | 27 | 0 | 3 |
| 912 | 9311915 | 316 | 1207 | 29 | 4 | 4 |
| 913 | 9311916 | 245 | 1121 | 32 | 0 | 4 |
| 914 | 9311917 | 239 | 1179 | 16 | 3 | 4 |
| 915 | 9311918 | 249 | 1110 | 35 | 3 | 5 |
| 916 | 9311919 | 207 | 653 | 19 | 4 | 3 |
| 917 | 9311920 | 261 | 1053 | 36 | 1 | 3 |
| 918 | 9311921 | 323 | 1418 | 14 | 5 | 4 |
| 919 | 9311922 | 222 | 1013 | 17 | 0 | 3 |
| 920 | 9311923 | 197 | 996 | 23 | 2 | 4 |
| 921 | 9311924 | 361 | 1436 | 46 | 3 | 4 |
| 922 | 9311925 | 500 | 2710 | 62 | 4 | 4 |
| 923 | 9311926 | 304 | 1057 | 32 | 0 | 4 |
| 924 | 9311927 | 220 | 721 | 13 | 5 | 4 |
| 925 | 9311928 | 249 | 1004 | 20 | 1 | 4 |
| 926 | 9311929 | 208 | 967 | 19 | 4 | 2 |
| 927 | 9311930 | 241 | 1177 | 26 | 3 | 3 |
| 928 | 9311931 | 182 | 628 | 17 | 1 | 3 |
| 929 | 9311932 | 386 | 1454 | 39 | 4 | 4 |
| 930 | 9311933 | 294 | 916 | 23 | 5 | 5 |
| 931 | 9311934 | 212 | 962 | 22 | 1 | 3 |
| 932 | 9311935 | 185 | 739 | 16 | 4 | 2 |
| 933 | 9311936 | 348 | 1658 | 34 | 2 | 2 |
| 934 | 9311937 | 317 | 1220 | 43 | 3 | 5 |
| 935 | 9311938 | 256 | 1197 | 27 | 0 | 2 |
| 936 | 9311939 | 234 | 870 | 31 | 1 | 2 |
| 937 | 9311940 | 191 | 874 | 19 | 4 | 0 |
| 938 | 9311941 | 255 | 1353 | 30 | 1 | 2 |
| 939 | 9311942 | 211 | 860 | 25 | 2 | 2 |
| 940 | 9311943 | 270 | 881 | 28 | 4 | 4 |
| 941 | 9311944 | 193 | 787 | 21 | 9 | 1 |
| 942 | 9311945 | 180 | 894 | 14 | 2 | 2 |
| 943 | 9311946 | 259 | 1360 | 26 | 2 | 2 |
| 944 | 9311947 | 233 | 841 | 23 | 1 | 2 |
| 945 | 9311948 | 222 | 1170 | 25 | 1 | 2 |
| 946 | 9311949 | 306 | 1205 | 29 | 4 | 4 |
| 947 | 9311950 | 354 | 1301 | 18 | 8 | 2 |
| 948 | 9311951 | 263 | 1261 | 12 | 5 | 2 |
| 949 | 9311952 | 212 | 867 | 26 | 1 | 4 |
| 950 | 9311953 | 181 | 725 | 10 | 1 | 2 |
| 951 | 9311954 | 387 | 1780 | 36 | 2 | 3 |
| 952 | 9311955 | 199 | 811 | 30 | 4 | 5 |
| 953 | 9311956 | 231 | 955 | 23 | 3 | 4 |
| 954 | 9311957 | 250 | 1224 | 26 | 3 | 2 |
| 955 | 9311958 | 247 | 1254 | 17 | 2 | 5 |
| 956 | 9311959 | 285 | 1241 | 31 | 7 | 4 |
| 957 | 9311960 | 204 | 989 | 21 | 5 | 3 |
| 958 | 9311961 | 285 | 1124 | 19 | 4 | 2 |
| 959 | 9311962 | 312 | 1543 | 43 | 4 | 2 |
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
| 984 | 9311987 | 205 | 734 | 22 | 8 | 5 |
| 985 | 9311988 | 217 | 766 | 22 | 4 | 3 |
| 986 | 9311989 | 323 | 1375 | 30 | 11 | 5 |
| 987 | 9311990 | 241 | 1072 | 23 | 1 | 4 |
| 988 | 9311991 | 245 | 1187 | 22 | 10 | 1 |
| 989 | 9311992 | 305 | 1301 | 21 | 3 | 4 |
| 990 | 9311993 | 225 | 990 | 15 | 1 | 4 |
| 991 | 9311994 | 375 | 1328 | 38 | 9 | 5 |
| 992 | 9311995 | 230 | 898 | 32 | 2 | 6 |
| 993 | 9311996 | 219 | 878 | 14 | 1 | 4 |
| 994 | 9311997 | 271 | 938 | 27 | 4 | 2 |
| 995 | 9311998 | 272 | 1196 | 23 | 4 | 5 |
| 996 | 9311999 | 309 | 1323 | 23 | 5 | 4 |
| 997 | 9312000 | 264 | 1045 | 11 | 1 | 6 |
| 998 | 9312001 | 302 | 1304 | 45 | 3 | 4 |
| 999 | 9312002 | 278 | 980 | 28 | 5 | 6 |
| 1000 | 9312003 | 269 | 997 | 23 | 5 | 4 |
| 1001 | 9312004 | 284 | 1111 | 36 | 2 | 3 |
| 1002 | 9312005 | 196 | 870 | 12 | 1 | 5 |
| 1003 | 9312006 | 220 | 732 | 25 | 2 | 4 |
| 1004 | 9312007 | 340 | 1538 | 39 | 3 | 4 |
| 1005 | 9312008 | 210 | 959 | 16 | 2 | 4 |
| 1006 | 9312009 | 249 | 1148 | 24 | 3 | 5 |
| 1007 | 9312010 | 272 | 1082 | 22 | 2 | 2 |
| 1008 | 9312011 | 341 | 1214 | 35 | 2 | 4 |
| 1009 | 9312012 | 286 | 1245 | 44 | 3 | 3 |
| 1010 | 9312013 | 310 | 1408 | 37 | 1 | 5 |
| 1011 | 9312014 | 347 | 1590 | 44 | 1 | 5 |
| 1012 | 9312015 | 295 | 1257 | 38 | 3 | 4 |
| 1013 | 9312016 | 358 | 1417 | 40 | 3 | 4 |
| 1014 | 9312017 | 214 | 1022 | 22 | 3 | 1 |
| 1015 | 9312018 | 432 | 2109 | 50 | 4 | 4 |
| 1016 | 9312019 | 207 | 909 | 28 | 4 | 3 |
| 1017 | 9312020 | 168 | 724 | 13 | 0 | 2 |
| 1018 | 9312021 | 253 | 1197 | 32 | 1 | 5 |
| 1019 | 9312022 | 258 | 1102 | 23 | 4 | 2 |
| 1020 | 9312023 | 172 | 586 | 15 | 0 | 4 |
| 1021 | 9312024 | 298 | 1349 | 48 | 2 | 3 |
| 1022 | 9312025 | 246 | 1122 | 22 | 0 | 4 |
| 1023 | 9312026 | 215 | 946 | 23 | 4 | 2 |
| 1024 | 9312027 | 234 | 1021 | 27 | 2 | 2 |
| 1025 | 9312028 | 174 | 789 | 13 | 2 | 2 |
| 1026 | 9312029 | 247 | 1358 | 35 | 2 | 2 |
| 1027 | 9312030 | 266 | 1177 | 23 | 2 | 1 |
| 1028 | 9312031 | 191 | 737 | 18 | 4 | 3 |
| 1029 | 9312032 | 197 | 1113 | 20 | 4 | 1 |
| 1030 | 9312033 | 196 | 479 | 6 | 5 | 1 |
| 1031 | 9312034 | 276 | 1296 | 38 | 3 | 4 |
| 1032 | 9312035 | 226 | 925 | 29 | 2 | 3 |
| 1033 | 9312036 | 263 | 1170 | 38 | 1 | 3 |
| 1034 | 9312037 | 290 | 1402 | 35 | 2 | 1 |
| 1035 | 9312038 | 344 | 1731 | 48 | 4 | 4 |
| 1036 | 9312039 | 193 | 1007 | 24 | 5 | 3 |
| 1037 | 9312040 | 255 | 1028 | 18 | 2 | 3 |
| 1038 | 9312041 | 218 | 940 | 13 | 6 | 2 |
| 1039 | 9312042 | 337 | 1860 | 32 | 2 | 4 |
| 1040 | 9312043 | 204 | 1014 | 24 | 7 | 5 |
| 1041 | 9312044 | 333 | 1688 | 35 | 4 | 2 |
| 1042 | 9312045 | 171 | 675 | 16 | 1 | 2 |
| 1043 | 9312046 | 379 | 1867 | 35 | 1 | 4 |
| 1044 | 9312047 | 239 | 1142 | 49 | 8 | 3 |
| 1045 | 9312048 | 252 | 1192 | 35 | 4 | 4 |
| 1046 | 9312049 | 463 | 2076 | 44 | 3 | 5 |
| 1047 | 9312050 | 275 | 958 | 32 | 5 | 6 |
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
| 1072 | 9312075 | 224 | 903 | 20 | 6 | 3 |
| 1073 | 9312076 | 239 | 892 | 30 | 4 | 3 |
| 1074 | 9312077 | 242 | 1143 | 17 | 3 | 2 |
| 1075 | 9312078 | 354 | 1549 | 46 | 3 | 4 |
| 1076 | 9312079 | 231 | 813 | 28 | 2 | 4 |
| 1077 | 9312080 | 216 | 703 | 13 | 5 | 1 |
| 1078 | 9312081 | 257 | 1213 | 34 | 4 | 5 |
| 1079 | 9312082 | 230 | 815 | 23 | 1 | 5 |
| 1080 | 9312083 | 206 | 685 | 14 | 2 | 4 |
| 1081 | 9312084 | 259 | 874 | 27 | 9 | 4 |
| 1082 | 9312085 | 221 | 936 | 21 | 3 | 5 |
| 1083 | 9312086 | 263 | 1102 | 33 | 0 | 4 |
| 1084 | 9312087 | 238 | 1149 | 24 | 1 | 3 |
| 1085 | 9312088 | 234 | 1085 | 32 | 2 | 4 |
| 1086 | 9312089 | 255 | 997 | 26 | 2 | 5 |
| 1087 | 9312090 | 203 | 941 | 19 | 3 | 0 |
| 1088 | 9312091 | 342 | 1647 | 31 | 3 | 4 |
| 1089 | 9312092 | 360 | 1707 | 51 | 1 | 3 |
| 1090 | 9312093 | 455 | 1630 | 41 | 0 | 4 |
| 1091 | 9312094 | 246 | 1099 | 23 | 3 | 4 |
| 1092 | 9312095 | 263 | 1040 | 22 | 4 | 3 |
| 1093 | 9312096 | 267 | 1058 | 30 | 2 | 2 |
| 1094 | 9312097 | 287 | 1348 | 32 | 5 | 4 |
| 1095 | 9312098 | 221 | 1101 | 17 | 2 | 3 |
| 1096 | 9312099 | 237 | 1148 | 23 | 0 | 3 |
| 1097 | 9312100 | 294 | 1299 | 43 | 1 | 4 |
| 1098 | 9312101 | 245 | 798 | 21 | 0 | 2 |
| 1099 | 9312102 | 180 | 532 | 21 | 1 | 5 |
| 1100 | 9312103 | 163 | 687 | 11 | 2 | 1 |
| 1101 | 9312104 | 375 | 1620 | 41 | 2 | 5 |
| 1102 | 9312105 | 238 | 853 | 22 | 5 | 3 |
| 1103 | 9312106 | 271 | 968 | 27 | 3 | 2 |
| 1104 | 9312107 | 247 | 1057 | 33 | 2 | 3 |
| 1105 | 9312108 | 221 | 958 | 29 | 0 | 2 |
| 1106 | 9312109 | 195 | 666 | 16 | 0 | 5 |
| 1107 | 9312110 | 420 | 2036 | 53 | 2 | 5 |
| 1108 | 9312111 | 192 | 736 | 26 | 1 | 4 |
| 1109 | 9312112 | 317 | 1410 | 38 | 7 | 4 |
| 1110 | 9312113 | 241 | 1038 | 23 | 1 | 4 |
| 1111 | 9312114 | 306 | 1221 | 37 | 0 | 4 |
| 1112 | 9312115 | 214 | 820 | 25 | 2 | 2 |
| 1113 | 9312116 | 210 | 796 | 19 | 7 | 2 |
| 1114 | 9312117 | 152 | 520 | 12 | 2 | 2 |
| 1115 | 9312118 | 201 | 771 | 31 | 6 | 3 |
| 1116 | 9312119 | 261 | 1233 | 35 | 3 | 5 |
| 1117 | 9312120 | 386 | 1631 | 38 | 3 | 2 |
| 1118 | 9312121 | 245 | 1017 | 31 | 1 | 2 |
| 1119 | 9312122 | 219 | 971 | 23 | 3 | 4 |
| 1120 | 9312123 | 253 | 1097 | 20 | 7 | 2 |
| 1121 | 9312124 | 252 | 1105 | 27 | 3 | 2 |
| 1122 | 9312125 | 293 | 1304 | 25 | 5 | 2 |
| 1123 | 9312126 | 247 | 1274 | 23 | 2 | 2 |
| 1124 | 9312127 | 221 | 1053 | 22 | 9 | 2 |
| 1125 | 9312128 | 372 | 1810 | 36 | 10 | 5 |
| 1126 | 9312129 | 230 | 1182 | 24 | 8 | 1 |
| 1127 | 9312130 | 214 | 996 | 17 | 6 | 4 |
| 1128 | 9312131 | 225 | 1140 | 28 | 3 | 3 |
| 1129 | 9312132 | 277 | 1565 | 27 | 1 | 3 |
| 1130 | 9312133 | 259 | 1231 | 25 | 2 | 1 |
| 1131 | 9312134 | 260 | 1176 | 19 | 2 | 3 |
| 1132 | 9312135 | 220 | 1065 | 24 | 2 | 4 |
| 1133 | 9312136 | 212 | 1052 | 30 | 2 | 3 |
| 1134 | 9312137 | 321 | 1278 | 39 | 1 | 5 |
| 1135 | 9312138 | 199 | 1085 | 22 | 3 | 2 |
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
| 1160 | 9312163 | 197 | 1000 | 14 | 4 | 1 |
| 1161 | 9312164 | 309 | 1211 | 35 | 5 | 6 |
| 1162 | 9312165 | 273 | 1306 | 31 | 8 | 4 |
| 1163 | 9312166 | 248 | 960 | 32 | 4 | 3 |
| 1164 | 9312167 | 215 | 895 | 25 | 1 | 3 |
| 1165 | 9312168 | 251 | 911 | 21 | 1 | 4 |
| 1166 | 9312169 | 251 | 1098 | 28 | 7 | 3 |
| 1167 | 9312170 | 221 | 963 | 18 | 2 | 3 |
| 1168 | 9312171 | 220 | 835 | 22 | 3 | 3 |
| 1169 | 9312172 | 180 | 951 | 25 | 2 | 2 |
| 1170 | 9312173 | 258 | 1092 | 30 | 2 | 5 |
| 1171 | 9312174 | 278 | 1128 | 36 | 8 | 5 |
| 1172 | 9312175 | 256 | 836 | 26 | 3 | 5 |
| 1173 | 9312176 | 227 | 761 | 18 | 5 | 2 |
| 1174 | 9312177 | 192 | 600 | 11 | 3 | 2 |
| 1175 | 9312178 | 227 | 991 | 19 | 2 | 4 |
| 1176 | 9312179 | 232 | 858 | 23 | 3 | 3 |
| 1177 | 9312180 | 427 | 1752 | 44 | 3 | 6 |
| 1178 | 9312181 | 200 | 797 | 19 | 3 | 2 |
| 1179 | 9312182 | 252 | 1159 | 27 | 5 | 3 |
| 1180 | 9312183 | 282 | 1042 | 28 | 3 | 3 |
| 1181 | 9312184 | 229 | 1127 | 18 | 0 | 2 |
| 1182 | 9312185 | 219 | 972 | 21 | 3 | 4 |
| 1183 | 9312186 | 211 | 834 | 21 | 2 | 4 |
| 1184 | 9312187 | 255 | 1193 | 28 | 2 | 5 |
| 1185 | 9312188 | 500 | 1823 | 59 | 3 | 6 |
| 1186 | 9312189 | 242 | 957 | 35 | 1 | 2 |
| 1187 | 9312190 | 216 | 841 | 25 | 4 | 4 |
| 1188 | 9312191 | 240 | 1252 | 22 | 2 | 3 |
| 1189 | 9312192 | 186 | 719 | 17 | 4 | 2 |
| 1190 | 9312193 | 214 | 1066 | 28 | 3 | 3 |
| 1191 | 9312194 | 204 | 908 | 14 | 1 | 1 |
| 1192 | 9312195 | 292 | 1129 | 42 | 5 | 4 |
| 1193 | 9312196 | 260 | 824 | 22 | 1 | 2 |
| 1194 | 9312197 | 323 | 1296 | 35 | 4 | 4 |
| 1195 | 9312198 | 205 | 798 | 18 | 4 | 1 |
| 1196 | 9312199 | 200 | 724 | 22 | 1 | 3 |
| 1197 | 9312200 | 318 | 1271 | 41 | 4 | 5 |
| 1198 | 9312201 | 269 | 1058 | 38 | 4 | 4 |
| 1199 | 9312202 | 245 | 1049 | 35 | 3 | 6 |
| 1200 | 9312203 | 254 | 1068 | 27 | 2 | 1 |
| 1201 | 9312204 | 196 | 966 | 18 | 4 | 1 |
| 1202 | 9312205 | 231 | 964 | 24 | 3 | 3 |
| 1203 | 9312206 | 182 | 609 | 12 | 2 | 2 |
| 1204 | 9312207 | 265 | 1004 | 21 | 0 | 1 |
| 1205 | 9312208 | 210 | 941 | 21 | 4 | 3 |
| 1206 | 9312209 | 281 | 1259 | 34 | 2 | 3 |
| 1207 | 9312210 | 265 | 1032 | 29 | 4 | 3 |
| 1208 | 9312211 | 216 | 1017 | 19 | 13 | 2 |
| 1209 | 9312212 | 188 | 636 | 11 | 2 | 2 |
| 1210 | 9312213 | 249 | 1195 | 25 | 3 | 4 |
| 1211 | 9312214 | 257 | 1179 | 26 | 4 | 2 |
| 1212 | 9312215 | 318 | 1573 | 50 | 1 | 5 |
| 1213 | 9312216 | 196 | 730 | 19 | 4 | 2 |
| 1214 | 9312217 | 235 | 1289 | 28 | 3 | 3 |
| 1215 | 9312218 | 254 | 1358 | 23 | 3 | 2 |
| 1216 | 9312219 | 238 | 1143 | 24 | 5 | 2 |
| 1217 | 9312220 | 301 | 1275 | 32 | 4 | 5 |
| 1218 | 9312221 | 219 | 1134 | 31 | 2 | 3 |
| 1219 | 9312222 | 262 | 1256 | 28 | 6 | 2 |
| 1220 | 9312223 | 264 | 1260 | 30 | 5 | 2 |
| 1221 | 9312224 | 242 | 1072 | 24 | 5 | 3 |
| 1222 | 9312225 | 252 | 1074 | 27 | 3 | 5 |
| 1223 | 9312226 | 254 | 1119 | 12 | 4 | 1 |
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
| 1248 | 9312251 | 245 | 903 | 27 | 3 | 3 |
| 1249 | 9312252 | 314 | 1366 | 27 | 9 | 2 |
| 1250 | 9312253 | 290 | 1367 | 37 | 4 | 3 |
| 1251 | 9312254 | 189 | 783 | 17 | 3 | 3 |
| 1252 | 9312255 | 266 | 1198 | 12 | 3 | 3 |
| 1253 | 9312256 | 205 | 833 | 13 | 8 | 3 |
| 1254 | 9312257 | 220 | 972 | 14 | 8 | 3 |
| 1255 | 9312258 | 261 | 1084 | 32 | 4 | 3 |
| 1256 | 9312259 | 227 | 1135 | 30 | 1 | 4 |
| 1257 | 9312260 | 310 | 1268 | 31 | 3 | 5 |
| 1258 | 9312261 | 282 | 1419 | 24 | 3 | 3 |
| 1259 | 9312262 | 237 | 1163 | 34 | 2 | 4 |
| 1260 | 9312263 | 280 | 1137 | 28 | 6 | 4 |
| 1261 | 9312264 | 350 | 1547 | 32 | 7 | 5 |
| 1262 | 9312265 | 259 | 863 | 24 | 2 | 2 |
| 1263 | 9312266 | 255 | 964 | 31 | 1 | 5 |
| 1264 | 9312267 | 236 | 1050 | 11 | 2 | 2 |
| 1265 | 9312268 | 275 | 1221 | 29 | 1 | 4 |
| 1266 | 9312269 | 272 | 1205 | 39 | 2 | 4 |
| 1267 | 9312270 | 231 | 1129 | 28 | 2 | 4 |
| 1268 | 9312271 | 229 | 775 | 14 | 3 | 4 |
| 1269 | 9312272 | 264 | 1445 | 38 | 3 | 1 |
| 1270 | 9312273 | 259 | 1084 | 15 | 0 | 2 |
| 1271 | 9312274 | 307 | 1292 | 38 | 1 | 5 |
| 1272 | 9312275 | 303 | 1351 | 36 | 4 | 2 |
| 1273 | 9312276 | 271 | 881 | 26 | 4 | 4 |
| 1274 | 9312277 | 290 | 1258 | 36 | 0 | 5 |
| 1275 | 9312278 | 266 | 1075 | 35 | 3 | 5 |
| 1276 | 9312279 | 337 | 1452 | 26 | 3 | 3 |
| 1277 | 9312280 | 410 | 2115 | 63 | 0 | 4 |
| 1278 | 9312281 | 266 | 959 | 28 | 2 | 2 |
| 1279 | 9312282 | 295 | 1035 | 38 | 6 | 5 |
| 1280 | 9312283 | 273 | 958 | 26 | 2 | 2 |
| 1281 | 9312284 | 215 | 848 | 19 | 3 | 5 |
| 1282 | 9312285 | 237 | 876 | 26 | 4 | 2 |
| 1283 | 9312286 | 221 | 999 | 17 | 2 | 2 |
| 1284 | 9312287 | 350 | 1469 | 48 | 1 | 4 |
| 1285 | 9312288 | 236 | 965 | 35 | 3 | 4 |
| 1286 | 9312289 | 374 | 1419 | 34 | 0 | 3 |
| 1287 | 9312290 | 210 | 863 | 25 | 1 | 3 |
| 1288 | 9312291 | 267 | 1149 | 35 | 5 | 3 |
| 1289 | 9312292 | 224 | 1119 | 32 | 5 | 5 |
| 1290 | 9312293 | 211 | 825 | 19 | 3 | 3 |
| 1291 | 9312294 | 274 | 1152 | 32 | 3 | 4 |
| 1292 | 9312295 | 272 | 1179 | 42 | 8 | 3 |
| 1293 | 9312296 | 312 | 1272 | 25 | 2 | 0 |
| 1294 | 9312297 | 180 | 903 | 19 | 1 | 3 |
| 1295 | 9312298 | 246 | 1420 | 31 | 2 | 2 |
| 1296 | 9312299 | 231 | 917 | 30 | 3 | 4 |
| 1297 | 9312300 | 338 | 1571 | 46 | 3 | 3 |
| 1298 | 9312301 | 236 | 1113 | 16 | 1 | 1 |
| 1299 | 9312302 | 275 | 1332 | 21 | 2 | 4 |
| 1300 | 9312303 | 242 | 995 | 28 | 5 | 4 |
| 1301 | 9312304 | 291 | 1023 | 35 | 5 | 5 |
| 1302 | 9312305 | 188 | 965 | 16 | 6 | 3 |
| 1303 | 9312306 | 258 | 1072 | 20 | 2 | 4 |
| 1304 | 9312307 | 254 | 1212 | 33 | 5 | 2 |
| 1305 | 9312308 | 251 | 1152 | 35 | 6 | 3 |
| 1306 | 9312309 | 245 | 851 | 24 | 2 | 3 |
| 1307 | 9312310 | 197 | 822 | 10 | 2 | 3 |
| 1308 | 9312311 | 261 | 996 | 28 | 3 | 4 |
| 1309 | 9312312 | 251 | 1047 | 16 | 1 | 3 |
| 1310 | 9312313 | 225 | 1013 | 17 | 4 | 3 |
| 1311 | 9312314 | 179 | 972 | 15 | 3 | 1 |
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
| 1336 | 9312339 | 330 | 1463 | 36 | 5 | 5 |
| 1337 | 9312340 | 213 | 1023 | 20 | 3 | 1 |
| 1338 | 9312341 | 242 | 1031 | 19 | 6 | 2 |
| 1339 | 9312342 | 223 | 765 | 30 | 6 | 5 |
| 1340 | 9312343 | 238 | 906 | 19 | 3 | 3 |
| 1341 | 9312344 | 268 | 1075 | 27 | 7 | 3 |
| 1342 | 9312345 | 144 | 514 | 12 | 3 | 3 |
| 1343 | 9312346 | 209 | 1004 | 21 | 4 | 2 |
| 1344 | 9312347 | 233 | 661 | 8 | 1 | 5 |
| 1345 | 9312348 | 254 | 1028 | 31 | 1 | 2 |
| 1346 | 9312349 | 271 | 1342 | 28 | 3 | 1 |
| 1347 | 9312350 | 272 | 1355 | 26 | 2 | 2 |
| 1348 | 9312351 | 284 | 1104 | 32 | 2 | 4 |
| 1349 | 9312352 | 304 | 1267 | 28 | 1 | 4 |
| 1350 | 9312353 | 233 | 853 | 12 | 4 | 3 |
| 1351 | 9312354 | 307 | 1034 | 28 | 5 | 5 |
| 1352 | 9312355 | 352 | 1564 | 45 | 1 | 5 |
| 1353 | 9312356 | 500 | 1790 | 55 | 6 | 5 |
| 1354 | 9312357 | 267 | 1117 | 29 | 2 | 2 |
| 1355 | 9312358 | 232 | 900 | 22 | 2 | 4 |
| 1356 | 9312359 | 302 | 1153 | 24 | 4 | 5 |
| 1357 | 9312360 | 236 | 1004 | 17 | 2 | 4 |
| 1358 | 9312361 | 175 | 555 | 11 | 2 | 4 |
| 1359 | 9312362 | 246 | 781 | 10 | 3 | 2 |
| 1360 | 9312363 | 258 | 1226 | 33 | 5 | 2 |
| 1361 | 9312364 | 212 | 814 | 27 | 1 | 5 |
| 1362 | 9312365 | 211 | 934 | 31 | 3 | 5 |
| 1363 | 9312366 | 279 | 1153 | 23 | 3 | 3 |
| 1364 | 9312367 | 263 | 1188 | 36 | 2 | 4 |
| 1365 | 9312368 | 295 | 1314 | 28 | 7 | 3 |
| 1366 | 9312369 | 295 | 1189 | 41 | 0 | 3 |
| 1367 | 9312370 | 239 | 992 | 26 | 3 | 3 |
| 1368 | 9312371 | 194 | 745 | 14 | 2 | 2 |
| 1369 | 9312372 | 323 | 1275 | 27 | 2 | 3 |
| 1370 | 9312373 | 225 | 1040 | 27 | 1 | 3 |
| 1371 | 9312374 | 271 | 1145 | 26 | 3 | 3 |
| 1372 | 9312375 | 230 | 707 | 23 | 2 | 1 |
| 1373 | 9312376 | 231 | 992 | 33 | 1 | 3 |
| 1374 | 9312377 | 320 | 1175 | 43 | 0 | 4 |
| 1375 | 9312378 | 219 | 886 | 24 | 2 | 3 |
| 1376 | 9312379 | 198 | 635 | 24 | 3 | 4 |
| 1377 | 9312380 | 225 | 784 | 26 | 6 | 1 |
| 1378 | 9312381 | 220 | 886 | 35 | 3 | 3 |
| 1379 | 9312382 | 216 | 839 | 18 | 4 | 2 |
| 1380 | 9312383 | 285 | 1482 | 49 | 1 | 3 |
| 1381 | 9312384 | 373 | 1695 | 46 | 11 | 4 |
| 1382 | 9312385 | 199 | 938 | 28 | 6 | 1 |
| 1383 | 9312386 | 232 | 1035 | 27 | 3 | 2 |
| 1384 | 9312387 | 247 | 1026 | 33 | 1 | 3 |
| 1385 | 9312388 | 320 | 1457 | 47 | 1 | 4 |
| 1386 | 9312389 | 273 | 1408 | 32 | 5 | 2 |
| 1387 | 9312390 | 253 | 1116 | 25 | 1 | 3 |
| 1388 | 9312391 | 310 | 1506 | 33 | 3 | 3 |
| 1389 | 9312392 | 202 | 905 | 15 | 2 | 4 |
| 1390 | 9312393 | 265 | 1167 | 32 | 1 | 2 |
| 1391 | 9312394 | 205 | 978 | 12 | 0 | 4 |
| 1392 | 9312395 | 338 | 1448 | 34 | 5 | 3 |
| 1393 | 9312396 | 216 | 872 | 30 | 4 | 3 |
| 1394 | 9312397 | 287 | 1190 | 50 | 2 | 4 |
| 1395 | 9312398 | 235 | 1000 | 34 | 1 | 3 |
| 1396 | 9312399 | 266 | 1158 | 30 | 11 | 5 |
| 1397 | 9312400 | 312 | 1289 | 29 | 5 | 5 |
| 1398 | 9312401 | 228 | 1062 | 21 | 6 | 3 |
| 1399 | 9312402 | 238 | 1337 | 32 | 6 | 2 |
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
| 1424 | 9312427 | 293 | 1356 | 23 | 3 | 4 |
| 1425 | 9312428 | 240 | 981 | 27 | 3 | 4 |
| 1426 | 9312429 | 218 | 978 | 27 | 7 | 3 |
| 1427 | 9312430 | 270 | 906 | 33 | 2 | 3 |
| 1428 | 9312431 | 239 | 890 | 27 | 0 | 4 |
| 1429 | 9312432 | 394 | 1215 | 33 | 5 | 5 |
| 1430 | 9312433 | 282 | 1303 | 29 | 5 | 5 |
| 1431 | 9312434 | 171 | 642 | 8 | 4 | 2 |
| 1432 | 9312435 | 224 | 906 | 27 | 3 | 3 |
| 1433 | 9312436 | 228 | 995 | 16 | 1 | 3 |
| 1434 | 9312437 | 217 | 963 | 22 | 3 | 3 |
| 1435 | 9312438 | 284 | 1227 | 21 | 0 | 3 |
| 1436 | 9312439 | 213 | 789 | 23 | 2 | 3 |
| 1437 | 9312440 | 223 | 924 | 18 | 1 | 2 |
| 1438 | 9312441 | 280 | 1539 | 34 | 4 | 3 |
| 1439 | 9312442 | 305 | 1124 | 31 | 6 | 4 |
| 1440 | 9312443 | 365 | 1203 | 36 | 9 | 3 |
| 1441 | 9312444 | 435 | 1620 | 50 | 3 | 4 |
| 1442 | 9312445 | 289 | 1323 | 31 | 1 | 6 |
| 1443 | 9312446 | 299 | 1199 | 30 | 2 | 3 |
| 1444 | 9312447 | 287 | 1207 | 26 | 4 | 4 |
| 1445 | 9312448 | 172 | 805 | 12 | 2 | 2 |
| 1446 | 9312449 | 232 | 999 | 21 | 0 | 3 |
| 1447 | 9312450 | 185 | 582 | 10 | 3 | 3 |
| 1448 | 9312451 | 235 | 966 | 29 | 5 | 4 |
| 1449 | 9312452 | 235 | 1390 | 28 | 6 | 2 |
| 1450 | 9312453 | 254 | 1202 | 29 | 1 | 3 |
| 1451 | 9312454 | 248 | 1120 | 30 | 1 | 3 |
| 1452 | 9312455 | 291 | 1157 | 29 | 11 | 2 |
| 1453 | 9312456 | 307 | 1469 | 41 | 5 | 2 |
| 1454 | 9312457 | 249 | 1117 | 30 | 3 | 5 |
| 1455 | 9312458 | 225 | 907 | 22 | 4 | 4 |
| 1456 | 9312459 | 213 | 845 | 24 | 3 | 2 |
| 1457 | 9312460 | 215 | 769 | 20 | 3 | 5 |
| 1458 | 9312461 | 233 | 1263 | 32 | 6 | 1 |
| 1459 | 9312462 | 220 | 750 | 24 | 2 | 5 |
| 1460 | 9312463 | 325 | 1416 | 21 | 0 | 3 |
| 1461 | 9312464 | 201 | 806 | 24 | 5 | 4 |
| 1462 | 9312465 | 279 | 902 | 31 | 0 | 5 |
| 1463 | 9312466 | 167 | 662 | 18 | 5 | 2 |
| 1464 | 9312467 | 263 | 1254 | 30 | 3 | 1 |
| 1465 | 9312468 | 304 | 1506 | 45 | 4 | 5 |
| 1466 | 9312469 | 229 | 1001 | 29 | 4 | 4 |
| 1467 | 9312470 | 225 | 891 | 34 | 3 | 4 |
| 1468 | 9312471 | 268 | 1386 | 38 | 4 | 4 |
| 1469 | 9312472 | 243 | 972 | 25 | 8 | 2 |
| 1470 | 9312473 | 214 | 983 | 23 | 2 | 4 |
| 1471 | 9312474 | 286 | 1491 | 34 | 2 | 4 |
| 1472 | 9312475 | 220 | 1260 | 19 | 4 | 3 |
| 1473 | 9312476 | 199 | 1154 | 22 | 3 | 2 |
| 1474 | 9312477 | 255 | 886 | 29 | 4 | 5 |
| 1475 | 9312478 | 274 | 1205 | 17 | 3 | 1 |
| 1476 | 9312479 | 325 | 1350 | 42 | 8 | 5 |
| 1477 | 9312480 | 280 | 1296 | 27 | 2 | 1 |
| 1478 | 9312481 | 254 | 1132 | 27 | 5 | 3 |
| 1479 | 9312482 | 254 | 1372 | 18 | 3 | 1 |
| 1480 | 9312483 | 216 | 996 | 21 | 4 | 2 |
| 1481 | 9312484 | 232 | 1032 | 21 | 6 | 2 |
| 1482 | 9312485 | 269 | 1151 | 18 | 6 | 3 |
| 1483 | 9312486 | 244 | 1151 | 11 | 4 | 1 |
| 1484 | 9312487 | 261 | 1107 | 28 | 0 | 5 |
| 1485 | 9312488 | 290 | 1635 | 36 | 4 | 4 |
| 1486 | 9312489 | 262 | 1127 | 24 | 8 | 3 |
| 1487 | 9312490 | 372 | 1837 | 42 | 1 | 6 |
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
| 1512 | 9312515 | 224 | 1054 | 30 | 3 | 3 |
| 1513 | 9312516 | 238 | 928 | 34 | 2 | 5 |
| 1514 | 9312517 | 253 | 1450 | 21 | 3 | 1 |
| 1515 | 9312518 | 234 | 950 | 36 | 4 | 3 |
| 1516 | 9312519 | 203 | 993 | 27 | 1 | 4 |
| 1517 | 9312520 | 268 | 1011 | 34 | 4 | 5 |
| 1518 | 9312521 | 274 | 1271 | 25 | 12 | 3 |
| 1519 | 9312522 | 279 | 1130 | 26 | 4 | 4 |
| 1520 | 9312523 | 218 | 779 | 18 | 1 | 2 |
| 1521 | 9312524 | 273 | 1110 | 20 | 1 | 2 |
| 1522 | 9312525 | 341 | 1359 | 33 | 1 | 4 |
| 1523 | 9312526 | 163 | 723 | 10 | 3 | 0 |
| 1524 | 9312527 | 247 | 1134 | 17 | 9 | 5 |
| 1525 | 9312528 | 231 | 1021 | 18 | 2 | 3 |
| 1526 | 9312529 | 243 | 1232 | 13 | 5 | 2 |
| 1527 | 9312530 | 248 | 1076 | 32 | 1 | 6 |
| 1528 | 9312531 | 299 | 1157 | 28 | 2 | 3 |
| 1529 | 9312532 | 295 | 1211 | 27 | 5 | 4 |
| 1530 | 9312533 | 259 | 753 | 25 | 5 | 3 |
| 1531 | 9312534 | 228 | 1118 | 20 | 1 | 4 |
| 1532 | 9312535 | 244 | 898 | 30 | 0 | 5 |
| 1533 | 9312536 | 276 | 1080 | 11 | 5 | 4 |
| 1534 | 9312537 | 177 | 676 | 9 | 1 | 4 |
| 1535 | 9312538 | 278 | 1045 | 24 | 1 | 4 |
| 1536 | 9312539 | 251 | 1074 | 31 | 4 | 4 |
| 1537 | 9312540 | 238 | 874 | 29 | 2 | 3 |
| 1538 | 9312541 | 264 | 1352 | 43 | 3 | 1 |
| 1539 | 9312542 | 257 | 884 | 28 | 1 | 5 |
| 1540 | 9312543 | 245 | 964 | 32 | 1 | 4 |
| 1541 | 9312544 | 213 | 765 | 24 | 2 | 3 |
| 1542 | 9312545 | 195 | 641 | 20 | 3 | 2 |
| 1543 | 9312546 | 277 | 1116 | 30 | 3 | 2 |
| 1544 | 9312547 | 254 | 1183 | 31 | 0 | 4 |
| 1545 | 9312548 | 198 | 775 | 17 | 2 | 3 |
| 1546 | 9312549 | 284 | 1255 | 34 | 4 | 5 |
| 1547 | 9312550 | 164 | 636 | 14 | 3 | 2 |
| 1548 | 9312551 | 343 | 1425 | 49 | 5 | 5 |
| 1549 | 9312552 | 264 | 1192 | 36 | 2 | 3 |
| 1550 | 9312553 | 272 | 1116 | 40 | 6 | 2 |
| 1551 | 9312554 | 244 | 1144 | 32 | 0 | 2 |
| 1552 | 9312555 | 313 | 1569 | 44 | 7 | 3 |
| 1553 | 9312556 | 275 | 1395 | 41 | 5 | 3 |
| 1554 | 9312557 | 312 | 1629 | 30 | 5 | 2 |
| 1555 | 9312558 | 305 | 1410 | 42 | 4 | 2 |
| 1556 | 9312559 | 177 | 714 | 20 | 3 | 3 |
| 1557 | 9312560 | 216 | 839 | 20 | 5 | 2 |
| 1558 | 9312561 | 253 | 995 | 27 | 7 | 2 |
| 1559 | 9312562 | 321 | 1728 | 40 | 5 | 3 |
| 1560 | 9312563 | 221 | 1162 | 25 | 2 | 2 |
| 1561 | 9312564 | 248 | 1116 | 28 | 0 | 2 |
| 1562 | 9312565 | 204 | 956 | 21 | 5 | 2 |
| 1563 | 9312566 | 265 | 1562 | 39 | 3 | 3 |
| 1564 | 9312567 | 210 | 1029 | 24 | 1 | 2 |
| 1565 | 9312568 | 230 | 1171 | 33 | 3 | 5 |
| 1566 | 9312569 | 286 | 1162 | 18 | 2 | 4 |
| 1567 | 9312570 | 301 | 1638 | 45 | 2 | 2 |
| 1568 | 9312571 | 261 | 1465 | 21 | 6 | 2 |
| 1569 | 9312572 | 263 | 1429 | 20 | 3 | 3 |
| 1570 | 9312573 | 271 | 1326 | 28 | 3 | 3 |
| 1571 | 9312574 | 267 | 1209 | 23 | 7 | 5 |
| 1572 | 9312575 | 242 | 1019 | 26 | 7 | 3 |
| 1573 | 9312576 | 339 | 1542 | 42 | 6 | 4 |
| 1574 | 9312577 | 273 | 1266 | 24 | 6 | 2 |
| 1575 | 9312578 | 222 | 1112 | 30 | 3 | 3 |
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
| 1600 | 9312603 | 296 | 1319 | 18 | 4 | 4 |
| 1601 | 9312604 | 333 | 1473 | 34 | 2 | 5 |
| 1602 | 9312605 | 218 | 901 | 22 | 2 | 5 |
| 1603 | 9312606 | 380 | 1562 | 52 | 4 | 5 |
| 1604 | 9312607 | 239 | 868 | 11 | 4 | 5 |
| 1605 | 9312608 | 275 | 988 | 33 | 15 | 2 |
| 1606 | 9312609 | 211 | 769 | 21 | 0 | 3 |
| 1607 | 9312610 | 238 | 974 | 21 | 2 | 2 |
| 1608 | 9312611 | 273 | 932 | 28 | 5 | 6 |
| 1609 | 9312612 | 276 | 1141 | 27 | 3 | 5 |
| 1610 | 9312613 | 287 | 821 | 23 | 3 | 4 |
| 1611 | 9312614 | 287 | 1122 | 20 | 11 | 2 |
| 1612 | 9312615 | 299 | 1209 | 30 | 1 | 4 |
| 1613 | 9312616 | 285 | 1101 | 42 | 3 | 6 |
| 1614 | 9312617 | 275 | 1209 | 32 | 2 | 4 |
| 1615 | 9312618 | 369 | 1631 | 37 | 3 | 3 |
| 1616 | 9312619 | 252 | 1220 | 16 | 3 | 5 |
| 1617 | 9312620 | 298 | 1290 | 21 | 3 | 4 |
| 1618 | 9312621 | 188 | 719 | 27 | 3 | 3 |
| 1619 | 9312622 | 276 | 1211 | 30 | 4 | 3 |
| 1620 | 9312623 | 274 | 1284 | 32 | 2 | 2 |
| 1621 | 9312624 | 205 | 714 | 15 | 4 | 3 |
| 1622 | 9312625 | 211 | 762 | 21 | 4 | 2 |
| 1623 | 9312626 | 337 | 1666 | 35 | 1 | 3 |
| 1624 | 9312627 | 230 | 1079 | 29 | 2 | 2 |
| 1625 | 9312628 | 253 | 739 | 28 | 3 | 3 |
| 1626 | 9312629 | 186 | 786 | 13 | 3 | 1 |
| 1627 | 9312630 | 310 | 1394 | 40 | 0 | 3 |
| 1628 | 9312631 | 215 | 877 | 21 | 2 | 3 |
| 1629 | 9312632 | 215 | 832 | 21 | 2 | 2 |
| 1630 | 9312633 | 325 | 1573 | 44 | 4 | 4 |
| 1631 | 9312634 | 246 | 992 | 24 | 0 | 2 |
| 1632 | 9312635 | 233 | 1003 | 33 | 5 | 3 |
| 1633 | 9312636 | 224 | 880 | 29 | 1 | 5 |
| 1634 | 9312637 | 199 | 603 | 22 | 1 | 6 |
| 1635 | 9312638 | 208 | 1081 | 31 | 4 | 4 |
| 1636 | 9312639 | 292 | 1439 | 34 | 5 | 4 |
| 1637 | 9312640 | 176 | 647 | 14 | 5 | 2 |
| 1638 | 9312641 | 176 | 737 | 12 | 0 | 4 |
| 1639 | 9312642 | 165 | 697 | 12 | 5 | 2 |
| 1640 | 9312643 | 302 | 1324 | 30 | 4 | 3 |
| 1641 | 9312644 | 171 | 537 | 8 | 4 | 1 |
| 1642 | 9312645 | 299 | 1503 | 40 | 0 | 1 |
| 1643 | 9312646 | 284 | 1262 | 47 | 2 | 2 |
| 1644 | 9312647 | 181 | 927 | 22 | 3 | 2 |
| 1645 | 9312648 | 211 | 992 | 18 | 3 | 0 |
| 1646 | 9312649 | 208 | 860 | 22 | 9 | 3 |
| 1647 | 9312650 | 213 | 998 | 22 | 5 | 3 |
| 1648 | 9312651 | 284 | 1218 | 33 | 3 | 3 |
| 1649 | 9312652 | 225 | 1013 | 22 | 6 | 3 |
| 1650 | 9312653 | 277 | 1337 | 31 | 4 | 3 |
| 1651 | 9312654 | 334 | 1380 | 37 | 5 | 4 |
| 1652 | 9312655 | 291 | 1240 | 32 | 5 | 4 |
| 1653 | 9312656 | 212 | 1012 | 28 | 5 | 1 |
| 1654 | 9312657 | 165 | 616 | 9 | 1 | 2 |
| 1655 | 9312658 | 233 | 1053 | 25 | 3 | 2 |
| 1656 | 9312659 | 218 | 1178 | 26 | 3 | 2 |
| 1657 | 9312660 | 236 | 1066 | 17 | 3 | 5 |
| 1658 | 9312661 | 180 | 786 | 12 | 4 | 0 |
| 1659 | 9312662 | 238 | 1022 | 24 | 4 | 1 |
| 1660 | 9312663 | 252 | 1085 | 27 | 7 | 4 |
| 1661 | 9312664 | 217 | 934 | 18 | 3 | 2 |
| 1662 | 9312665 | 366 | 1807 | 29 | 8 | 5 |
| 1663 | 9312666 | 234 | 1095 | 15 | 11 | 1 |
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
| 1688 | 9312691 | 228 | 1027 | 23 | 3 | 2 |
| 1689 | 9312692 | 221 | 814 | 21 | 2 | 5 |
| 1690 | 9312693 | 254 | 1110 | 23 | 9 | 5 |
| 1691 | 9312694 | 230 | 1158 | 36 | 9 | 2 |
| 1692 | 9312695 | 363 | 1261 | 28 | 7 | 4 |
| 1693 | 9312696 | 177 | 550 | 8 | 5 | 2 |
| 1694 | 9312697 | 282 | 1320 | 37 | 5 | 3 |
| 1695 | 9312698 | 225 | 690 | 20 | 4 | 4 |
| 1696 | 9312699 | 212 | 933 | 28 | 0 | 4 |
| 1697 | 9312700 | 193 | 695 | 13 | 1 | 3 |
| 1698 | 9312701 | 346 | 1576 | 38 | 4 | 3 |
| 1699 | 9312702 | 218 | 862 | 22 | 6 | 3 |
| 1700 | 9312703 | 258 | 1339 | 25 | 11 | 3 |
| 1701 | 9312704 | 220 | 1001 | 32 | 2 | 1 |
| 1702 | 9312705 | 222 | 959 | 14 | 0 | 1 |
| 1703 | 9312706 | 259 | 1261 | 26 | 3 | 4 |
| 1704 | 9312707 | 245 | 866 | 19 | 0 | 4 |
| 1705 | 9312708 | 313 | 1233 | 36 | 0 | 4 |
| 1706 | 9312709 | 157 | 550 | 10 | 0 | 3 |
| 1707 | 9312710 | 277 | 1261 | 33 | 2 | 3 |
| 1708 | 9312711 | 271 | 903 | 15 | 2 | 5 |
| 1709 | 9312712 | 382 | 1886 | 46 | 4 | 3 |
| 1710 | 9312713 | 235 | 1163 | 28 | 0 | 4 |
| 1711 | 9312714 | 293 | 1413 | 17 | 2 | 4 |
| 1712 | 9312715 | 270 | 1080 | 26 | 0 | 4 |
| 1713 | 9312716 | 299 | 1526 | 30 | 2 | 3 |
| 1714 | 9312717 | 283 | 1349 | 32 | 1 | 3 |
| 1715 | 9312718 | 228 | 967 | 18 | 0 | 1 |
| 1716 | 9312719 | 329 | 1326 | 29 | 0 | 3 |
| 1717 | 9312720 | 288 | 1218 | 26 | 2 | 3 |
| 1718 | 9312721 | 239 | 890 | 28 | 3 | 4 |
| 1719 | 9312722 | 238 | 1047 | 28 | 4 | 4 |
| 1720 | 9312723 | 344 | 1373 | 31 | 5 | 5 |
| 1721 | 9312724 | 294 | 1346 | 46 | 0 | 6 |
| 1722 | 9312725 | 158 | 544 | 17 | 1 | 4 |
| 1723 | 9312726 | 202 | 857 | 21 | 3 | 5 |
| 1724 | 9312727 | 248 | 1099 | 30 | 3 | 2 |
| 1725 | 9312728 | 277 | 1454 | 23 | 0 | 2 |
| 1726 | 9312729 | 275 | 1135 | 44 | 2 | 5 |
| 1727 | 9312730 | 242 | 1019 | 25 | 5 | 3 |
| 1728 | 9312731 | 203 | 948 | 29 | 3 | 2 |
| 1729 | 9312732 | 197 | 978 | 18 | 2 | 2 |
| 1730 | 9312733 | 234 | 991 | 38 | 4 | 4 |
| 1731 | 9312734 | 261 | 1349 | 27 | 3 | 2 |
| 1732 | 9312735 | 237 | 1220 | 30 | 5 | 2 |
| 1733 | 9312736 | 202 | 975 | 31 | 3 | 2 |
| 1734 | 9312737 | 188 | 699 | 19 | 4 | 3 |
| 1735 | 9312738 | 249 | 1125 | 26 | 7 | 3 |
| 1736 | 9312739 | 335 | 1771 | 9 | 4 | 4 |
| 1737 | 9312740 | 248 | 1267 | 19 | 1 | 4 |
| 1738 | 9312741 | 221 | 877 | 26 | 3 | 3 |
| 1739 | 9312742 | 221 | 992 | 13 | 5 | 2 |
| 1740 | 9312743 | 253 | 1294 | 29 | 2 | 4 |
| 1741 | 9312744 | 252 | 1064 | 22 | 5 | 3 |
| 1742 | 9312745 | 214 | 830 | 30 | 5 | 1 |
| 1743 | 9312746 | 307 | 1534 | 41 | 5 | 4 |
| 1744 | 9312747 | 294 | 1149 | 39 | 8 | 4 |
| 1745 | 9312748 | 290 | 1209 | 19 | 3 | 4 |
| 1746 | 9312749 | 231 | 1113 | 20 | 2 | 3 |
| 1747 | 9312750 | 184 | 917 | 21 | 3 | 2 |
| 1748 | 9312751 | 265 | 1404 | 29 | 2 | 4 |
| 1749 | 9312752 | 189 | 713 | 17 | 1 | 3 |
| 1750 | 9312753 | 249 | 1302 | 39 | 1 | 3 |
| 1751 | 9312754 | 265 | 1199 | 20 | 5 | 2 |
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
| 1776 | 9312779 | 429 | 1776 | 47 | 5 | 4 |
| 1777 | 9312780 | 306 | 1274 | 24 | 3 | 4 |
| 1778 | 9312781 | 230 | 995 | 25 | 7 | 5 |
| 1779 | 9312782 | 223 | 949 | 25 | 3 | 3 |
| 1780 | 9312783 | 242 | 1147 | 26 | 4 | 2 |
| 1781 | 9312784 | 250 | 1403 | 27 | 2 | 4 |
| 1782 | 9312785 | 279 | 1204 | 20 | 3 | 5 |
| 1783 | 9312786 | 237 | 827 | 30 | 5 | 4 |
| 1784 | 9312787 | 240 | 1121 | 17 | 0 | 3 |
| 1785 | 9312788 | 243 | 797 | 21 | 4 | 5 |
| 1786 | 9312789 | 216 | 778 | 19 | 4 | 1 |
| 1787 | 9312790 | 258 | 1157 | 26 | 1 | 4 |
| 1788 | 9312791 | 237 | 1043 | 26 | 5 | 2 |
| 1789 | 9312792 | 300 | 1386 | 43 | 5 | 3 |
| 1790 | 9312793 | 206 | 878 | 21 | 2 | 2 |
| 1791 | 9312794 | 222 | 858 | 20 | 0 | 5 |
| 1792 | 9312795 | 388 | 1947 | 32 | 8 | 4 |
| 1793 | 9312796 | 397 | 1714 | 27 | 0 | 4 |
| 1794 | 9312797 | 277 | 1190 | 40 | 6 | 4 |
| 1795 | 9312798 | 271 | 1161 | 24 | 1 | 4 |
| 1796 | 9312799 | 282 | 1105 | 21 | 1 | 4 |
| 1797 | 9312800 | 388 | 1733 | 48 | 3 | 3 |
| 1798 | 9312801 | 233 | 1177 | 26 | 3 | 3 |
| 1799 | 9312802 | 224 | 830 | 22 | 4 | 5 |
| 1800 | 9312803 | 192 | 814 | 19 | 1 | 4 |
| 1801 | 9312804 | 253 | 1217 | 31 | 1 | 2 |
| 1802 | 9312805 | 362 | 1400 | 43 | 5 | 6 |
| 1803 | 9312806 | 283 | 760 | 19 | 1 | 3 |
| 1804 | 9312807 | 257 | 1167 | 23 | 5 | 3 |
| 1805 | 9312808 | 306 | 950 | 37 | 0 | 4 |
| 1806 | 9312809 | 298 | 1157 | 36 | 2 | 5 |
| 1807 | 9312810 | 352 | 1316 | 22 | 3 | 4 |
| 1808 | 9312811 | 285 | 969 | 42 | 4 | 5 |
| 1809 | 9312812 | 237 | 888 | 16 | 1 | 2 |
| 1810 | 9312813 | 300 | 1138 | 24 | 1 | 3 |
| 1811 | 9312814 | 284 | 1005 | 32 | 2 | 1 |
| 1812 | 9312815 | 254 | 1006 | 26 | 5 | 4 |
| 1813 | 9312816 | 315 | 1524 | 43 | 0 | 4 |
| 1814 | 9312817 | 391 | 1564 | 54 | 7 | 5 |
| 1815 | 9312818 | 238 | 1215 | 22 | 2 | 1 |
| 1816 | 9312819 | 232 | 1048 | 25 | 8 | 3 |
| 1817 | 9312820 | 242 | 1167 | 23 | 6 | 2 |
| 1818 | 9312821 | 281 | 1121 | 30 | 4 | 3 |
| 1819 | 9312822 | 182 | 658 | 20 | 1 | 2 |
| 1820 | 9312823 | 264 | 1153 | 41 | 6 | 2 |
| 1821 | 9312824 | 370 | 1493 | 35 | 4 | 5 |
| 1822 | 9312825 | 263 | 1085 | 33 | 5 | 4 |
| 1823 | 9312826 | 244 | 1088 | 29 | 3 | 5 |
| 1824 | 9312827 | 294 | 1519 | 27 | 6 | 3 |
| 1825 | 9312828 | 278 | 1229 | 34 | 2 | 3 |
| 1826 | 9312829 | 309 | 1391 | 46 | 8 | 3 |
| 1827 | 9312830 | 320 | 1412 | 34 | 3 | 1 |
| 1828 | 9312831 | 283 | 1523 | 40 | 2 | 2 |
| 1829 | 9312832 | 271 | 1141 | 15 | 8 | 5 |
| 1830 | 9312833 | 203 | 1129 | 26 | 2 | 1 |
| 1831 | 9312834 | 218 | 1006 | 23 | 0 | 2 |
| 1832 | 9312835 | 308 | 1583 | 11 | 8 | 1 |
| 1833 | 9312836 | 186 | 820 | 16 | 0 | 1 |
| 1834 | 9312837 | 279 | 886 | 32 | 7 | 5 |
| 1835 | 9312838 | 211 | 820 | 12 | 4 | 1 |
| 1836 | 9312839 | 242 | 1027 | 24 | 3 | 2 |
| 1837 | 9312840 | 257 | 1376 | 27 | 5 | 3 |
| 1838 | 9312841 | 211 | 1097 | 34 | 3 | 4 |
| 1839 | 9312842 | 264 | 970 | 37 | 2 | 2 |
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
| 1864 | 9312867 | 223 | 1014 | 17 | 4 | 5 |
| 1865 | 9312868 | 187 | 762 | 16 | 4 | 2 |
| 1866 | 9312869 | 262 | 1006 | 41 | 6 | 5 |
| 1867 | 9312870 | 212 | 911 | 24 | 4 | 3 |
| 1868 | 9312871 | 241 | 1041 | 17 | 1 | 3 |
| 1869 | 9312872 | 268 | 1374 | 29 | 1 | 4 |
| 1870 | 9312873 | 316 | 1388 | 42 | 11 | 3 |
| 1871 | 9312874 | 259 | 1119 | 22 | 4 | 4 |
| 1872 | 9312875 | 228 | 997 | 29 | 5 | 4 |
| 1873 | 9312876 | 221 | 906 | 28 | 3 | 4 |
| 1874 | 9312877 | 227 | 1055 | 21 | 3 | 3 |
| 1875 | 9312878 | 277 | 1191 | 26 | 2 | 4 |
| 1876 | 9312879 | 301 | 1054 | 18 | 1 | 6 |
| 1877 | 9312880 | 233 | 1182 | 25 | 8 | 3 |
| 1878 | 9312881 | 312 | 1103 | 39 | 4 | 4 |
| 1879 | 9312882 | 270 | 1086 | 27 | 6 | 4 |
| 1880 | 9312883 | 235 | 1001 | 25 | 2 | 3 |
| 1881 | 9312884 | 406 | 1652 | 57 | 2 | 5 |
| 1882 | 9312885 | 322 | 1502 | 28 | 5 | 3 |
| 1883 | 9312886 | 279 | 1199 | 27 | 3 | 4 |
| 1884 | 9312887 | 255 | 1210 | 19 | 5 | 3 |
| 1885 | 9312888 | 275 | 1241 | 33 | 2 | 3 |
| 1886 | 9312889 | 265 | 1209 | 35 | 1 | 4 |
| 1887 | 9312890 | 248 | 1047 | 30 | 1 | 3 |
| 1888 | 9312891 | 191 | 722 | 23 | 0 | 3 |
| 1889 | 9312892 | 272 | 1275 | 33 | 4 | 5 |
| 1890 | 9312893 | 229 | 885 | 25 | 0 | 2 |
| 1891 | 9312894 | 210 | 993 | 28 | 3 | 3 |
| 1892 | 9312895 | 228 | 800 | 20 | 1 | 5 |
| 1893 | 9312896 | 232 | 1074 | 27 | 3 | 3 |
| 1894 | 9312897 | 226 | 741 | 18 | 2 | 2 |
| 1895 | 9312898 | 241 | 867 | 18 | 0 | 3 |
| 1896 | 9312899 | 469 | 1816 | 55 | 2 | 3 |
| 1897 | 9312900 | 297 | 1241 | 34 | 3 | 4 |
| 1898 | 9312901 | 242 | 1269 | 32 | 3 | 3 |
| 1899 | 9312902 | 201 | 807 | 28 | 1 | 3 |
| 1900 | 9312903 | 273 | 1394 | 29 | 2 | 2 |
| 1901 | 9312904 | 285 | 1235 | 44 | 4 | 5 |
| 1902 | 9312905 | 204 | 1054 | 25 | 2 | 3 |
| 1903 | 9312906 | 261 | 1084 | 35 | 4 | 3 |
| 1904 | 9312907 | 241 | 810 | 17 | 1 | 3 |
| 1905 | 9312908 | 292 | 1224 | 38 | 6 | 3 |
| 1906 | 9312909 | 265 | 1114 | 32 | 7 | 5 |
| 1907 | 9312910 | 244 | 1111 | 28 | 1 | 2 |
| 1908 | 9312911 | 240 | 1179 | 30 | 5 | 3 |
| 1909 | 9312912 | 197 | 851 | 24 | 2 | 3 |
| 1910 | 9312913 | 194 | 992 | 17 | 8 | 1 |
| 1911 | 9312914 | 177 | 782 | 16 | 3 | 2 |
| 1912 | 9312915 | 220 | 1187 | 20 | 4 | 3 |
| 1913 | 9312916 | 359 | 1653 | 39 | 6 | 4 |
| 1914 | 9312917 | 226 | 941 | 30 | 4 | 2 |
| 1915 | 9312918 | 214 | 1054 | 24 | 0 | 3 |
| 1916 | 9312919 | 240 | 1115 | 21 | 2 | 5 |
| 1917 | 9312920 | 274 | 1257 | 29 | 2 | 1 |
| 1918 | 9312921 | 194 | 1022 | 21 | 2 | 1 |
| 1919 | 9312922 | 162 | 728 | 8 | 2 | 2 |
| 1920 | 9312923 | 264 | 1344 | 20 | 2 | 4 |
| 1921 | 9312924 | 192 | 908 | 7 | 1 | 3 |
| 1922 | 9312925 | 275 | 1274 | 29 | 11 | 3 |
| 1923 | 9312926 | 214 | 1142 | 22 | 4 | 4 |
| 1924 | 9312927 | 348 | 1651 | 47 | 6 | 5 |
| 1925 | 9312928 | 257 | 938 | 29 | 4 | 5 |
| 1926 | 9312929 | 200 | 820 | 18 | 2 | 1 |
| 1927 | 9312930 | 316 | 1329 | 23 | 2 | 3 |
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
| 1952 | 9312955 | 232 | 913 | 21 | 6 | 4 |
| 1953 | 9312956 | 236 | 1012 | 23 | 3 | 4 |
| 1954 | 9312957 | 264 | 932 | 30 | 2 | 3 |
| 1955 | 9312958 | 232 | 966 | 21 | 4 | 2 |
| 1956 | 9312959 | 204 | 839 | 22 | 2 | 3 |
| 1957 | 9312960 | 187 | 712 | 24 | 1 | 4 |
| 1958 | 9312961 | 288 | 1215 | 32 | 7 | 4 |
| 1959 | 9312962 | 199 | 860 | 27 | 2 | 2 |
| 1960 | 9312963 | 299 | 1313 | 32 | 1 | 4 |
| 1961 | 9312964 | 246 | 1149 | 39 | 5 | 3 |
| 1962 | 9312965 | 266 | 904 | 23 | 2 | 4 |
| 1963 | 9312966 | 298 | 901 | 34 | 3 | 5 |
| 1964 | 9312967 | 227 | 820 | 23 | 1 | 3 |
| 1965 | 9312968 | 253 | 1142 | 21 | 1 | 4 |
| 1966 | 9312969 | 254 | 830 | 27 | 9 | 6 |
| 1967 | 9312970 | 212 | 1200 | 19 | 3 | 3 |
| 1968 | 9312971 | 150 | 502 | 8 | 2 | 2 |
| 1969 | 9312972 | 264 | 1053 | 18 | 2 | 4 |
| 1970 | 9312973 | 369 | 1615 | 40 | 2 | 3 |
| 1971 | 9312974 | 295 | 1249 | 31 | 0 | 3 |
| 1972 | 9312975 | 252 | 1074 | 29 | 4 | 5 |
| 1973 | 9312976 | 259 | 1273 | 42 | 1 | 3 |
| 1974 | 9312977 | 241 | 1216 | 16 | 2 | 5 |
| 1975 | 9312978 | 269 | 1027 | 30 | 3 | 4 |
| 1976 | 9312979 | 278 | 1339 | 33 | 2 | 5 |
| 1977 | 9312980 | 237 | 965 | 26 | 0 | 3 |
| 1978 | 9312981 | 362 | 1573 | 33 | 3 | 3 |
| 1979 | 9312982 | 218 | 1111 | 22 | 4 | 4 |
| 1980 | 9312983 | 224 | 1119 | 27 | 0 | 1 |
| 1981 | 9312984 | 350 | 1815 | 46 | 1 | 5 |
| 1982 | 9312985 | 254 | 1012 | 29 | 3 | 3 |
| 1983 | 9312986 | 246 | 843 | 22 | 6 | 4 |
| 1984 | 9312987 | 249 | 877 | 30 | 0 | 5 |
| 1985 | 9312988 | 206 | 836 | 29 | 2 | 4 |
| 1986 | 9312989 | 413 | 1689 | 34 | 1 | 5 |
| 1987 | 9312990 | 344 | 1508 | 35 | 4 | 5 |
| 1988 | 9312991 | 255 | 1138 | 29 | 3 | 4 |
| 1989 | 9312992 | 222 | 839 | 28 | 3 | 4 |
| 1990 | 9312993 | 280 | 786 | 29 | 3 | 5 |
| 1991 | 9312994 | 265 | 1165 | 26 | 1 | 2 |
| 1992 | 9312995 | 445 | 2168 | 54 | 3 | 3 |
| 1993 | 9312996 | 199 | 692 | 33 | 1 | 4 |
| 1994 | 9312997 | 245 | 1006 | 22 | 1 | 3 |
| 1995 | 9312998 | 205 | 801 | 20 | 9 | 1 |
| 1996 | 9312999 | 247 | 1140 | 29 | 5 | 1 |
| 1997 | 9313000 | 216 | 893 | 25 | 8 | 1 |
| 1998 | 9313001 | 271 | 1172 | 31 | 5 | 3 |
| 1999 | 9313002 | 238 | 1121 | 27 | 3 | 2 |
| 2000 | 9313003 | 229 | 692 | 23 | 2 | 1 |
| 2001 | 9313004 | 265 | 1371 | 37 | 12 | 6 |
| 2002 | 9313005 | 217 | 738 | 25 | 4 | 3 |
| 2003 | 9313006 | 265 | 1171 | 35 | 6 | 5 |
| 2004 | 9313007 | 234 | 1158 | 21 | 4 | 4 |
| 2005 | 9313008 | 214 | 831 | 16 | 0 | 1 |
| 2006 | 9313009 | 223 | 882 | 22 | 5 | 3 |
| 2007 | 9313010 | 206 | 1152 | 31 | 3 | 3 |
| 2008 | 9313011 | 225 | 1019 | 25 | 3 | 3 |
| 2009 | 9313012 | 203 | 1123 | 22 | 7 | 3 |
| 2010 | 9313013 | 295 | 1297 | 17 | 7 | 4 |
| 2011 | 9313014 | 221 | 1145 | 31 | 1 | 4 |
| 2012 | 9313015 | 300 | 1179 | 35 | 4 | 3 |
| 2013 | 9313016 | 284 | 1304 | 32 | 7 | 3 |
| 2014 | 9313017 | 315 | 1439 | 43 | 1 | 5 |
| 2015 | 9313018 | 267 | 1236 | 29 | 3 | 3 |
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
| 2040 | 9313043 | 293 | 1273 | 14 | 5 | 3 |
| 2041 | 9313044 | 275 | 1025 | 34 | 4 | 3 |
| 2042 | 9313045 | 198 | 879 | 11 | 7 | 4 |
| 2043 | 9313046 | 377 | 1542 | 47 | 0 | 2 |
| 2044 | 9313047 | 306 | 1348 | 26 | 6 | 4 |
| 2045 | 9313048 | 337 | 1571 | 16 | 4 | 4 |
| 2046 | 9313049 | 242 | 911 | 20 | 9 | 4 |
| 2047 | 9313050 | 317 | 1620 | 25 | 1 | 2 |
| 2048 | 9313051 | 250 | 842 | 16 | 4 | 5 |
| 2049 | 9313052 | 229 | 839 | 15 | 0 | 1 |
| 2050 | 9313053 | 490 | 2302 | 46 | 2 | 4 |
| 2051 | 9313054 | 291 | 1554 | 31 | 6 | 4 |
| 2052 | 9313055 | 224 | 1092 | 21 | 1 | 1 |
| 2053 | 9313056 | 267 | 997 | 35 | 1 | 3 |
| 2054 | 9313057 | 256 | 834 | 17 | 1 | 6 |
| 2055 | 9313058 | 299 | 1376 | 36 | 1 | 5 |
| 2056 | 9313059 | 225 | 906 | 24 | 3 | 6 |
| 2057 | 9313060 | 219 | 989 | 23 | 1 | 3 |
| 2058 | 9313061 | 221 | 1047 | 26 | 1 | 2 |
| 2059 | 9313062 | 277 | 1107 | 38 | 3 | 6 |
| 2060 | 9313063 | 253 | 1178 | 23 | 0 | 2 |
| 2061 | 9313064 | 247 | 920 | 13 | 3 | 4 |
| 2062 | 9313065 | 235 | 734 | 10 | 3 | 2 |
| 2063 | 9313066 | 299 | 1437 | 34 | 2 | 3 |
| 2064 | 9313067 | 234 | 1002 | 19 | 4 | 3 |
| 2065 | 9313068 | 270 | 901 | 36 | 3 | 3 |
| 2066 | 9313069 | 203 | 894 | 18 | 2 | 3 |
| 2067 | 9313070 | 210 | 798 | 25 | 0 | 3 |
| 2068 | 9313071 | 206 | 964 | 20 | 2 | 3 |
| 2069 | 9313072 | 269 | 1286 | 35 | 1 | 4 |
| 2070 | 9313073 | 294 | 1358 | 35 | 0 | 4 |
| 2071 | 9313074 | 203 | 837 | 27 | 3 | 2 |
| 2072 | 9313075 | 332 | 1088 | 28 | 1 | 3 |
| 2073 | 9313076 | 262 | 1096 | 31 | 6 | 3 |
| 2074 | 9313077 | 175 | 777 | 12 | 2 | 0 |
| 2075 | 9313078 | 178 | 577 | 12 | 2 | 3 |
| 2076 | 9313079 | 406 | 1723 | 44 | 0 | 3 |
| 2077 | 9313080 | 272 | 1103 | 30 | 4 | 5 |
| 2078 | 9313081 | 224 | 1105 | 32 | 3 | 3 |
| 2079 | 9313082 | 264 | 1196 | 26 | 1 | 3 |
| 2080 | 9313083 | 223 | 940 | 17 | 8 | 3 |
| 2081 | 9313084 | 235 | 1198 | 35 | 3 | 3 |
| 2082 | 9313085 | 192 | 846 | 21 | 4 | 3 |
| 2083 | 9313086 | 246 | 1284 | 32 | 3 | 2 |
| 2084 | 9313087 | 210 | 917 | 28 | 3 | 3 |
| 2085 | 9313088 | 220 | 1053 | 26 | 2 | 2 |
| 2086 | 9313089 | 242 | 1094 | 31 | 4 | 4 |
| 2087 | 9313090 | 200 | 784 | 12 | 5 | 2 |
| 2088 | 9313091 | 262 | 1258 | 29 | 5 | 6 |
| 2089 | 9313092 | 209 | 964 | 28 | 1 | 1 |
| 2090 | 9313093 | 288 | 1639 | 28 | 5 | 4 |
| 2091 | 9313094 | 325 | 1493 | 42 | 8 | 3 |
| 2092 | 9313095 | 273 | 1406 | 44 | 4 | 5 |
| 2093 | 9313096 | 210 | 833 | 8 | 4 | 2 |
| 2094 | 9313097 | 221 | 841 | 11 | 2 | 4 |
| 2095 | 9313098 | 255 | 1143 | 38 | 4 | 5 |
| 2096 | 9313099 | 199 | 899 | 30 | 3 | 4 |
| 2097 | 9313100 | 269 | 1292 | 23 | 7 | 3 |
| 2098 | 9313101 | 313 | 1544 | 27 | 5 | 3 |
| 2099 | 9313102 | 231 | 904 | 16 | 4 | 2 |
| 2100 | 9313103 | 248 | 1263 | 29 | 4 | 4 |
| 2101 | 9313104 | 253 | 1137 | 23 | 2 | 0 |
| 2102 | 9313105 | 248 | 1173 | 23 | 4 | 3 |
| 2103 | 9313106 | 294 | 1073 | 32 | 1 | 4 |
| 2104 | 9313107 | 215 | 772 | 23 | 2 | 4 |
| 2105 | 9313108 | 284 | 1347 | 39 | 0 | 4 |
| 2106 | 9313109 | 232 | 959 | 16 | 2 | 2 |
| 2107 | 9313110 | 225 | 974 | 23 | 7 | 3 |
| 2108 | 9313111 | 207 | 654 | 19 | 2 | 3 |
| 2109 | 9313112 | 196 | 766 | 13 | 4 | 4 |
| 2110 | 9313113 | 267 | 1075 | 29 | 10 | 4 |
| 2111 | 9313114 | 209 | 636 | 10 | 0 | 2 |

## Throughput

- Turns simulated: 542887 (first play of each game)
- Aggregate: 293.2 turns/s over 1851.5s wall
- Per game thread: 36.9 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
