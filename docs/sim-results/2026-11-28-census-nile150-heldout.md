# Simulation: census-nile150-heldout (2026-11-28)

2112 games, first seed 9411003, brain `scripted`, turn limit off, safety cap 1200, 8 threads, started 2026-11-28T19:58:14Z. Wall time 1814.3s.

Source checkout at run start: `0d54a50ebb189896772be9a15db1a278ed20db2e`; dirty: no. Map 48×32, 8 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Games seat the eleven cyclic rosters of eight over all eleven factions (`--all-factions`), one roster per eight games, turned one seat per game, so every faction plays every seat equally often, with any Proxy rotation described below.

Command argv: `["/home/ubuntu/runs/census/legatum-sim","--players","8","--difficulty","hard","--all-factions","--games","2112","--seed","9411003","--threads","8","--label","census-nile150-heldout","--out-dir","/home/ubuntu/runs/census/out","--rules-experiment","egypt-nile-food=150"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 2112 of 2112 |
| Game length, turns (mean / median / min-max) | 255.3 / 247 / 135-500 |
| Win reason mix | VP hold 92.4%, Capitals 7.2%, Turn limit 0.3%, Draw 0.0% |
| Median end turn | 247 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 7.2% / 92.4% / 0.3% / 0.0% |
| Games reaching the World War era (any empire) | 2098 of 2112 (99.3%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 2842 / 772 / 1954 / 116 |
| Hold break rate | 27.2% of started; 28.3% of resolved (broken / (broken + completed)) |
| Hold wins | 1952 |
| First reach to win, turns (mean / median / min-max) | 13.4 / 9 / 9-250 |
| Final hold start to win, turns | 9.0 / 9 / 9-9 |
| Comebacks (winner broke an earlier hold of its own) | 304 |
| Wins by a team another team beat to its target | 133 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| VP hold | 1952 | 251.0 / 244 / 135-484 |
| Capitals | 152 | 297.9 / 291 / 184-492 |
| Turn limit | 7 | 500.0 / 500 / 500-500 |
| Draw | 1 | 500.0 / 500 / 500-500 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 194 | 9.2% |
| India | 169 | 8.0% |
| Byzantium | 211 | 10.0% |
| Germany | 269 | 12.7% |
| Celts | 267 | 12.6% |
| Mongols | 106 | 5.0% |
| Sparta | 233 | 11.0% |
| Athens | 277 | 13.1% |
| Aztecs | 204 | 9.7% |
| Egypt | 90 | 4.3% |
| Rome | 91 | 4.3% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 1952 | 92.4% |
| Conquest | 0 | 0.0% |
| Capitals | 152 | 7.2% |
| Turn limit | 7 | 0.3% |
| Draw | 1 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 1536 | 194 | 12.6% |
| India | 1536 | 169 | 11.0% |
| Byzantium | 1536 | 211 | 13.7% |
| Germany | 1536 | 269 | 17.5% |
| Celts | 1536 | 267 | 17.4% |
| Mongols | 1536 | 106 | 6.9% |
| Sparta | 1536 | 233 | 15.2% |
| Athens | 1536 | 277 | 18.0% |
| Aztecs | 1536 | 204 | 13.3% |
| Egypt | 1536 | 90 | 5.9% |
| Rome | 1536 | 91 | 5.9% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 16896 | 2111 | 12.5% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 1536 | 194 | 12.6% |
| India | Hard | 1536 | 169 | 11.0% |
| Byzantium | Hard | 1536 | 211 | 13.7% |
| Germany | Hard | 1536 | 269 | 17.5% |
| Celts | Hard | 1536 | 267 | 17.4% |
| Mongols | Hard | 1536 | 106 | 6.9% |
| Sparta | Hard | 1536 | 233 | 15.2% |
| Athens | Hard | 1536 | 277 | 18.0% |
| Aztecs | Hard | 1536 | 204 | 13.3% |
| Egypt | Hard | 1536 | 90 | 5.9% |
| Rome | Hard | 1536 | 91 | 5.9% |

## Faction goal progress

Per seat: how often the faction's permanent goal was reached before the game ended, and the turn its VP was first awarded (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 1536 | 160 | 10.4% | 130 | 168 | 219 | 297 | 471 |
| India | 1536 | 607 | 39.5% | 44 | 89 | 125 | 222 | 494 |
| Byzantium | 1536 | 832 | 54.2% | 65 | 86 | 121 | 174 | 326 |
| Germany | 1536 | 478 | 31.1% | 92 | 135 | 174 | 239 | 429 |
| Celts | 1536 | 1037 | 67.5% | 28 | 191 | 210 | 210 | 262 |
| Mongols | 1536 | 145 | 9.4% | 89 | 172 | 213 | 290 | 333 |
| Sparta | 1536 | 258 | 16.8% | 133 | 180 | 231 | 298 | 443 |
| Athens | 1536 | 614 | 40.0% | 126 | 183 | 255 | 255 | 255 |
| Aztecs | 1536 | 547 | 35.6% | 142 | 193 | 225 | 242 | 309 |
| Egypt | 1536 | 699 | 45.5% | 142 | 194 | 208 | 270 | 404 |
| Rome | 1536 | 62 | 4.0% | 138 | 159 | 217 | 312 | 394 |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 1536 | 664 | 209 | 664 | 354 | 207 | 278 | 0 | - | - | 949 | 192 | 13.0 | 0.5 |
| Rome | 1536 | 0 | - | 0 | 0 | 0 | 0 | 1 | 232 | 0% | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 135 | 198 | 247 | 320 | 500 |
| Winning team VP | 1 | 10 | 11 | 13 | 18 |
| First Soldier completed (turn, per empire) | 6 | 8 | 12 | 53 | 314 |
| First Settler completed (turn, per empire) | 4 | 12 | 16 | 30 | 220 |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 7 | 17 | 23 | 51 | 226 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 16896 observed empires in 2112 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 16134 | 762 |
| First Settler completed | 14605 | 2291 |
| First city founded | 16896 | 0 |
| Second city founded | 15619 | 1277 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 5326 |
| 1 | 2584 |
| 2 | 1879 |
| 3 | 1344 |
| 4 | 1028 |
| 5 | 846 |
| 6 | 622 |
| 7 | 506 |
| 8 | 339 |
| 9 | 294 |
| 10 | 1023 |
| 11 | 555 |
| 12 | 301 |
| 13 | 151 |
| 14 | 58 |
| 15 | 27 |
| 16 | 6 |
| 17 | 4 |
| 18 | 3 |

## End state

- Average game length: 255.3 turns
- Average cities per empire: 4.11
- Average techs per empire: 29.12
- Average eliminations per game: 3.23

## Strategy diversity: observed behavior (classifier v2)

2112 finished games; 16896 player seats; 2111 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.4736** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 9140 | 625 | 6.8% | 54.1% | 29.6% |
| Wide | 4137 | 1343 | 32.5% | 24.5% | 63.6% |
| Science | 1 | 0 | 0.0% | 0.0% | 0.0% |
| Turtle/Wonder | 11 | 2 | 18.2% | 0.1% | 0.1% |
| Economic | 772 | 134 | 17.4% | 4.6% | 6.3% |
| Generalist | 2835 | 7 | 0.2% | 16.8% | 0.3% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 18.1% / 2.5% (1942) | 25.0% / 0.0% (1) | 39.1% / 3.0% (11) | 23.7% / 5.3% (644) | 85.9% / 1.6% (1804) |
| Wide | 79.4% / 2.5% (1942) | — | 100.0% / 0.0% (1) | 63.6% / 4.5% (11) | 58.3% / 4.0% (573) | 96.4% / 0.6% (1653) |
| Science | 75.0% / 0.0% (1) | 0.0% / 0.0% (1) | — | n/a / n/a (0) | 0.0% / 0.0% (1) | n/a / n/a (0) |
| Turtle/Wonder | 57.9% / 3.0% (11) | 31.8% / 4.5% (11) | n/a / n/a (0) | — | 0.0% / 0.0% (2) | 77.3% / 0.0% (11) |
| Economic | 71.0% / 5.3% (644) | 37.8% / 4.0% (573) | 100.0% / 0.0% (1) | 100.0% / 0.0% (2) | — | 93.6% / 1.6% (536) |
| Generalist | 12.5% / 1.6% (1804) | 3.0% / 0.6% (1653) | n/a / n/a (0) | 22.7% / 0.0% (11) | 4.8% / 1.6% (536) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 33 / 558 | 139 / 512 | 0 / 0 | 0 / 0 | 22 / 146 | 0 / 320 |
| India | 68 / 876 | 99 / 306 | 0 / 0 | 0 / 0 | 0 / 8 | 2 / 346 |
| Byzantium | 69 / 690 | 132 / 428 | 0 / 0 | 0 / 4 | 10 / 109 | 0 / 305 |
| Germany | 44 / 577 | 210 / 554 | 0 / 0 | 0 / 2 | 15 / 53 | 0 / 350 |
| Celts | 44 / 586 | 207 / 551 | 0 / 0 | 0 / 0 | 16 / 109 | 0 / 290 |
| Mongols | 61 / 1138 | 38 / 102 | 0 / 0 | 0 / 0 | 7 / 14 | 0 / 282 |
| Sparta | 129 / 1243 | 85 / 240 | 0 / 0 | 2 / 4 | 16 / 36 | 1 / 13 |
| Athens | 36 / 567 | 217 / 518 | 0 / 0 | 0 / 0 | 21 / 87 | 3 / 364 |
| Aztecs | 46 / 684 | 147 / 443 | 0 / 0 | 0 / 0 | 11 / 83 | 0 / 326 |
| Egypt | 16 / 809 | 64 / 463 | 0 / 1 | 0 / 1 | 9 / 106 | 1 / 156 |
| Rome | 79 / 1412 | 5 / 20 | 0 / 0 | 0 / 0 | 7 / 21 | 0 / 83 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: Science. Unobserved: none. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 2111 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

2112 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 32631/2112 | 15.450 | 2112/2112 (100.0%) |
| Peace offers | 216287/2112 | 102.409 | 2112/2112 (100.0%) |
| Peace agreements | 26215/2112 | 12.412 | 2112/2112 (100.0%) |
| Battles | 2245015/2112 | 1062.981 | 2112/2112 (100.0%) |
| City captures | 53164/2112 | 25.172 | 2112/2112 (100.0%) |
| Settler captures | 6802/2112 | 3.221 | 1928/2112 (91.3%) |
| Eliminations | 6823/2112 | 3.231 | 2097/2112 (99.3%) |

## Terminal VP sources

2112 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 12698/16896 | 12698/16896 | 6776/2111 |
| Faction goals | 8808/16896 | 8808/16896 | 3856/2111 |
| Era objectives | 27858/16896 | 27858/16896 | 8994/2111 |
| Capitals taken | 5329/16896 | 5329/16896 | 3260/2111 |
| Total VP | 54693/16896 | 54693/16896 | 22886/2111 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 186/1461 (12.7%) | 1 |
| Tied leaders (winner in set) | 456/651 (70.0%) | 0 |
| Any leader set | 642/2112 (30.4%) | 1 |

Excluded: 0 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 15669/16896 | 5 | 20 | 29 | 33 | 145 | -1.9 (2111) |
| Medieval | 14805/16896 | 33 | 59 | 63 | 69 | 212 | -2.3 (2111) |
| Renaissance | 14643/16896 | 67 | 86 | 93 | 106 | 256 | -4.8 (2111) |
| Industrial | 14019/16896 | 87 | 114 | 125 | 146 | 271 | -8.3 (2111) |
| Machine Age | 12231/16896 | 112 | 144 | 158 | 184 | 315 | -10.9 (2111) |
| World War | 9508/16896 | 133 | 168 | 186 | 218 | 348 | -11.9 (2091) |
| Modern | 6421/16896 | 165 | 192 | 216 | 254 | 462 | -11.8 (1881) |
| Future | 3485/16896 | 186 | 218 | 247 | 278 | 436 | -9.2 (1315) |

Research idle turns (techs left, no research set): 14, of which stalled (two or more in a row): 0.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 16824/16896 | 9 | 3173 BC | 6000 BC |
| Ancient | Bronze Working | 14924/16896 | 18 | 2242 BC | 3300 BC |
| Ancient | Masonry | 16893/16896 | 12 | 2863 BC | 3000 BC |
| Ancient | Currency | 15873/16896 | 27 | 1311 BC | 600 BC |
| Ancient | Writing | 15973/16896 | 25 | 1518 BC | 3200 BC |
| Classical | Mathematics | 14984/16896 | 45 | 251 BC | 300 BC |
| Classical | Engineering | 14870/16896 | 52 | 100 AD | n/a |
| Classical | Iron Working | 15123/16896 | 39 | 551 BC | 1200 BC |
| Classical | Code of Laws | 14826/16896 | 60 | 500 AD | 1754 BC |
| Classical | Philosophy | 14807/16896 | 62 | 560 AD | 500 BC |
| Medieval | Feudalism | 14750/16896 | 77 | 1010 AD | n/a |
| Medieval | Machinery | 14780/16896 | 72 | 860 AD | n/a |
| Medieval | Chivalry | 13385/16896 | 83 | 1190 AD | n/a |
| Medieval | Education | 14672/16896 | 89 | 1370 AD | 1088 AD |
| Medieval | Crop Rotation | 14658/16896 | 92 | 1420 AD | n/a |
| Renaissance | Gunpowder | 14575/16896 | 100 | 1500 AD | n/a |
| Renaissance | Metallurgy | 14369/16896 | 111 | 1610 AD | n/a |
| Renaissance | Military Engineering | 14437/16896 | 109 | 1590 AD | n/a |
| Renaissance | Banking | 14169/16896 | 121 | 1710 AD | 1397 AD |
| Renaissance | Printing Press | 14058/16896 | 123 | 1730 AD | 1440 AD |
| Industrial | Rifling | 12873/16896 | 147 | 1831 AD | n/a |
| Industrial | Military Science | 13335/16896 | 139 | 1802 AD | n/a |
| Industrial | Ballistics | 13057/16896 | 150 | 1842 AD | n/a |
| Industrial | Industrialization | 13724/16896 | 134 | 1783 AD | 1769 AD |
| Industrial | Railways | 12238/16896 | 158 | 1872 AD | 1825 AD |
| Machine Age | Replaceable Parts | 11001/16896 | 173 | 1894 AD | 1800 AD |
| Machine Age | Combustion | 11605/16896 | 167 | 1887 AD | 1876 AD |
| Machine Age | Steel | 10943/16896 | 171 | 1892 AD | 1856 AD |
| Machine Age | Flight | 10091/16896 | 181 | 1903 AD | 1903 AD |
| Machine Age | Electricity | 9584/16896 | 186 | 1909 AD | 1879 AD |
| World War | Mass Mobilisation | 7899/16896 | 201 | 1929 AD | n/a |
| World War | Rocketry | 7477/16896 | 205 | 1935 AD | 1926 AD |
| World War | Armoured Warfare | 7061/16896 | 210 | 1942 AD | 1916 AD |
| World War | Air Power | 6762/16896 | 214 | 1948 AD | n/a |
| World War | Electronics | 8779/16896 | 193 | 1918 AD | n/a |
| Modern | Mechanised Warfare | 4806/16896 | 231 | 1988 AD | n/a |
| Modern | Composite Armour | 4375/16896 | 235 | 1998 AD | n/a |
| Modern | Guided Missiles | 4081/16896 | 240 | 2010 AD | n/a |
| Modern | Jet Engines | 3924/16896 | 244 | 2016 AD | 1939 AD |
| Modern | Green Revolution | 5538/16896 | 224 | 1971 AD | n/a |
| Future | Autonomous Systems | 2412/16896 | 256 | 2032 AD | n/a |
| Future | Robotics | 2038/16896 | 264 | 2040 AD | n/a |
| Future | Fusion Power | 1929/16896 | 257 | 2033 AD | n/a |
| Future | Stealth Technology | 2792/16896 | 256 | 2032 AD | n/a |
| Future | Recursive AI | 1698/16896 | 257 | 2033 AD | n/a |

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
| 0 | 0.00 | 38.18 |
| 1 | 65.80 | 8.51 |
| 2 | 20.07 | 3.36 |
| 3 | 5.30 | 0.80 |
| 4 | 1.03 | 0.19 |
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
| 16 | 9411019 | 238 | 1224 | 41 | 5 | 4 |
| 17 | 9411020 | 287 | 1215 | 22 | 2 | 3 |
| 18 | 9411021 | 235 | 1152 | 19 | 5 | 6 |
| 19 | 9411022 | 299 | 1083 | 18 | 1 | 3 |
| 20 | 9411023 | 277 | 1229 | 16 | 12 | 3 |
| 21 | 9411024 | 280 | 1164 | 23 | 2 | 5 |
| 22 | 9411025 | 237 | 1110 | 17 | 4 | 4 |
| 23 | 9411026 | 271 | 1115 | 21 | 2 | 5 |
| 24 | 9411027 | 328 | 1071 | 27 | 7 | 4 |
| 25 | 9411028 | 298 | 1060 | 27 | 4 | 5 |
| 26 | 9411029 | 263 | 969 | 28 | 2 | 3 |
| 27 | 9411030 | 305 | 1107 | 39 | 0 | 5 |
| 28 | 9411031 | 218 | 1071 | 17 | 2 | 4 |
| 29 | 9411032 | 335 | 1096 | 34 | 0 | 3 |
| 30 | 9411033 | 205 | 832 | 12 | 2 | 5 |
| 31 | 9411034 | 283 | 1284 | 33 | 2 | 3 |
| 32 | 9411035 | 223 | 906 | 30 | 3 | 2 |
| 33 | 9411036 | 252 | 1124 | 22 | 2 | 4 |
| 34 | 9411037 | 313 | 1439 | 43 | 0 | 5 |
| 35 | 9411038 | 234 | 709 | 20 | 5 | 3 |
| 36 | 9411039 | 229 | 848 | 12 | 5 | 3 |
| 37 | 9411040 | 324 | 998 | 24 | 0 | 4 |
| 38 | 9411041 | 197 | 812 | 12 | 0 | 4 |
| 39 | 9411042 | 295 | 1341 | 32 | 3 | 5 |
| 40 | 9411043 | 227 | 917 | 24 | 8 | 5 |
| 41 | 9411044 | 245 | 952 | 22 | 4 | 4 |
| 42 | 9411045 | 212 | 1121 | 28 | 3 | 2 |
| 43 | 9411046 | 168 | 584 | 18 | 1 | 2 |
| 44 | 9411047 | 194 | 724 | 21 | 2 | 1 |
| 45 | 9411048 | 231 | 981 | 21 | 1 | 2 |
| 46 | 9411049 | 261 | 1031 | 42 | 6 | 4 |
| 47 | 9411050 | 209 | 789 | 22 | 1 | 4 |
| 48 | 9411051 | 257 | 880 | 21 | 7 | 5 |
| 49 | 9411052 | 178 | 665 | 12 | 4 | 1 |
| 50 | 9411053 | 272 | 1260 | 36 | 1 | 2 |
| 51 | 9411054 | 199 | 994 | 18 | 2 | 5 |
| 52 | 9411055 | 287 | 1034 | 32 | 0 | 5 |
| 53 | 9411056 | 354 | 1535 | 40 | 10 | 5 |
| 54 | 9411057 | 247 | 923 | 30 | 3 | 3 |
| 55 | 9411058 | 283 | 1090 | 31 | 3 | 4 |
| 56 | 9411059 | 311 | 1463 | 41 | 7 | 5 |
| 57 | 9411060 | 279 | 1113 | 34 | 6 | 4 |
| 58 | 9411061 | 309 | 1280 | 49 | 9 | 3 |
| 59 | 9411062 | 239 | 1016 | 24 | 0 | 3 |
| 60 | 9411063 | 288 | 1208 | 25 | 2 | 1 |
| 61 | 9411064 | 210 | 857 | 18 | 5 | 2 |
| 62 | 9411065 | 238 | 1107 | 25 | 1 | 2 |
| 63 | 9411066 | 281 | 1242 | 29 | 5 | 4 |
| 64 | 9411067 | 198 | 1017 | 17 | 2 | 3 |
| 65 | 9411068 | 326 | 1254 | 22 | 7 | 3 |
| 66 | 9411069 | 253 | 1217 | 25 | 3 | 3 |
| 67 | 9411070 | 240 | 1012 | 13 | 4 | 3 |
| 68 | 9411071 | 330 | 1365 | 21 | 0 | 3 |
| 69 | 9411072 | 265 | 1319 | 26 | 5 | 2 |
| 70 | 9411073 | 317 | 1695 | 33 | 4 | 4 |
| 71 | 9411074 | 221 | 933 | 11 | 3 | 4 |
| 72 | 9411075 | 207 | 993 | 17 | 6 | 2 |
| 73 | 9411076 | 265 | 1170 | 22 | 2 | 5 |
| 74 | 9411077 | 274 | 1220 | 31 | 2 | 3 |
| 75 | 9411078 | 253 | 1265 | 29 | 3 | 3 |
| 76 | 9411079 | 181 | 712 | 18 | 3 | 3 |
| 77 | 9411080 | 288 | 1410 | 34 | 3 | 5 |
| 78 | 9411081 | 207 | 990 | 15 | 1 | 2 |
| 79 | 9411082 | 394 | 1752 | 34 | 4 | 3 |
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
| 104 | 9411107 | 267 | 1080 | 28 | 0 | 5 |
| 105 | 9411108 | 252 | 1035 | 25 | 2 | 4 |
| 106 | 9411109 | 179 | 687 | 20 | 2 | 4 |
| 107 | 9411110 | 282 | 1060 | 18 | 3 | 2 |
| 108 | 9411111 | 246 | 1248 | 24 | 0 | 3 |
| 109 | 9411112 | 253 | 1188 | 19 | 4 | 5 |
| 110 | 9411113 | 262 | 1193 | 32 | 5 | 4 |
| 111 | 9411114 | 181 | 637 | 16 | 1 | 3 |
| 112 | 9411115 | 214 | 882 | 26 | 7 | 4 |
| 113 | 9411116 | 334 | 1673 | 49 | 2 | 3 |
| 114 | 9411117 | 235 | 989 | 29 | 3 | 4 |
| 115 | 9411118 | 267 | 996 | 15 | 5 | 2 |
| 116 | 9411119 | 293 | 1333 | 29 | 4 | 3 |
| 117 | 9411120 | 342 | 1315 | 39 | 1 | 5 |
| 118 | 9411121 | 215 | 912 | 30 | 11 | 3 |
| 119 | 9411122 | 246 | 1111 | 19 | 2 | 4 |
| 120 | 9411123 | 207 | 877 | 23 | 2 | 2 |
| 121 | 9411124 | 269 | 1036 | 31 | 3 | 5 |
| 122 | 9411125 | 271 | 875 | 31 | 3 | 4 |
| 123 | 9411126 | 299 | 761 | 22 | 5 | 5 |
| 124 | 9411127 | 231 | 930 | 19 | 2 | 2 |
| 125 | 9411128 | 275 | 1147 | 25 | 3 | 2 |
| 126 | 9411129 | 369 | 1661 | 24 | 3 | 1 |
| 127 | 9411130 | 250 | 1107 | 32 | 1 | 4 |
| 128 | 9411131 | 244 | 1100 | 29 | 2 | 4 |
| 129 | 9411132 | 194 | 823 | 20 | 5 | 2 |
| 130 | 9411133 | 234 | 1138 | 35 | 2 | 4 |
| 131 | 9411134 | 367 | 1226 | 37 | 3 | 5 |
| 132 | 9411135 | 212 | 889 | 20 | 3 | 3 |
| 133 | 9411136 | 216 | 856 | 18 | 4 | 1 |
| 134 | 9411137 | 500 | 2088 | 47 | 1 | 4 |
| 135 | 9411138 | 286 | 1292 | 49 | 1 | 3 |
| 136 | 9411139 | 204 | 867 | 21 | 0 | 2 |
| 137 | 9411140 | 242 | 985 | 26 | 2 | 3 |
| 138 | 9411141 | 313 | 1313 | 31 | 1 | 2 |
| 139 | 9411142 | 197 | 879 | 25 | 5 | 2 |
| 140 | 9411143 | 243 | 1282 | 26 | 3 | 3 |
| 141 | 9411144 | 239 | 1081 | 30 | 2 | 4 |
| 142 | 9411145 | 249 | 1322 | 30 | 1 | 2 |
| 143 | 9411146 | 262 | 1086 | 24 | 3 | 3 |
| 144 | 9411147 | 261 | 1024 | 22 | 3 | 4 |
| 145 | 9411148 | 200 | 712 | 7 | 2 | 1 |
| 146 | 9411149 | 239 | 966 | 26 | 2 | 4 |
| 147 | 9411150 | 225 | 987 | 28 | 2 | 5 |
| 148 | 9411151 | 202 | 863 | 19 | 2 | 3 |
| 149 | 9411152 | 363 | 1766 | 47 | 4 | 3 |
| 150 | 9411153 | 363 | 1853 | 41 | 4 | 3 |
| 151 | 9411154 | 215 | 1011 | 32 | 6 | 4 |
| 152 | 9411155 | 352 | 1935 | 43 | 6 | 1 |
| 153 | 9411156 | 263 | 1002 | 21 | 6 | 4 |
| 154 | 9411157 | 277 | 1469 | 27 | 4 | 5 |
| 155 | 9411158 | 197 | 999 | 20 | 5 | 2 |
| 156 | 9411159 | 212 | 882 | 23 | 0 | 3 |
| 157 | 9411160 | 240 | 729 | 16 | 6 | 3 |
| 158 | 9411161 | 234 | 937 | 20 | 5 | 3 |
| 159 | 9411162 | 202 | 823 | 21 | 5 | 2 |
| 160 | 9411163 | 231 | 986 | 13 | 6 | 4 |
| 161 | 9411164 | 266 | 1337 | 19 | 2 | 3 |
| 162 | 9411165 | 189 | 924 | 24 | 4 | 3 |
| 163 | 9411166 | 382 | 2103 | 41 | 3 | 3 |
| 164 | 9411167 | 188 | 799 | 14 | 5 | 1 |
| 165 | 9411168 | 277 | 1264 | 25 | 4 | 5 |
| 166 | 9411169 | 278 | 1458 | 34 | 2 | 1 |
| 167 | 9411170 | 279 | 1055 | 37 | 8 | 2 |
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
| 192 | 9411195 | 303 | 1440 | 21 | 3 | 3 |
| 193 | 9411196 | 270 | 1296 | 20 | 2 | 2 |
| 194 | 9411197 | 222 | 1189 | 16 | 1 | 3 |
| 195 | 9411198 | 244 | 1034 | 23 | 2 | 3 |
| 196 | 9411199 | 209 | 806 | 13 | 2 | 1 |
| 197 | 9411200 | 327 | 1335 | 24 | 2 | 3 |
| 198 | 9411201 | 181 | 726 | 18 | 3 | 1 |
| 199 | 9411202 | 206 | 850 | 24 | 2 | 5 |
| 200 | 9411203 | 258 | 1127 | 15 | 2 | 4 |
| 201 | 9411204 | 220 | 946 | 19 | 1 | 3 |
| 202 | 9411205 | 257 | 1362 | 32 | 4 | 3 |
| 203 | 9411206 | 268 | 1125 | 24 | 3 | 3 |
| 204 | 9411207 | 237 | 1131 | 17 | 2 | 4 |
| 205 | 9411208 | 297 | 1256 | 22 | 5 | 3 |
| 206 | 9411209 | 270 | 1358 | 23 | 4 | 3 |
| 207 | 9411210 | 230 | 988 | 12 | 6 | 4 |
| 208 | 9411211 | 232 | 956 | 15 | 3 | 3 |
| 209 | 9411212 | 260 | 1096 | 19 | 4 | 2 |
| 210 | 9411213 | 313 | 753 | 23 | 3 | 3 |
| 211 | 9411214 | 386 | 1487 | 53 | 5 | 4 |
| 212 | 9411215 | 280 | 1107 | 23 | 1 | 3 |
| 213 | 9411216 | 253 | 792 | 19 | 2 | 5 |
| 214 | 9411217 | 290 | 1295 | 35 | 3 | 5 |
| 215 | 9411218 | 243 | 960 | 18 | 1 | 3 |
| 216 | 9411219 | 212 | 905 | 34 | 5 | 3 |
| 217 | 9411220 | 275 | 1273 | 28 | 3 | 2 |
| 218 | 9411221 | 189 | 784 | 16 | 3 | 4 |
| 219 | 9411222 | 360 | 1256 | 30 | 4 | 5 |
| 220 | 9411223 | 237 | 1060 | 24 | 3 | 3 |
| 221 | 9411224 | 173 | 756 | 15 | 3 | 2 |
| 222 | 9411225 | 295 | 938 | 32 | 2 | 4 |
| 223 | 9411226 | 271 | 917 | 25 | 2 | 3 |
| 224 | 9411227 | 256 | 1061 | 35 | 5 | 4 |
| 225 | 9411228 | 268 | 1095 | 31 | 2 | 5 |
| 226 | 9411229 | 234 | 958 | 27 | 2 | 2 |
| 227 | 9411230 | 281 | 1270 | 21 | 1 | 3 |
| 228 | 9411231 | 212 | 851 | 18 | 5 | 4 |
| 229 | 9411232 | 294 | 1171 | 40 | 3 | 5 |
| 230 | 9411233 | 213 | 1036 | 28 | 5 | 3 |
| 231 | 9411234 | 267 | 856 | 31 | 12 | 3 |
| 232 | 9411235 | 222 | 937 | 23 | 4 | 2 |
| 233 | 9411236 | 297 | 1164 | 35 | 5 | 3 |
| 234 | 9411237 | 255 | 1173 | 38 | 3 | 3 |
| 235 | 9411238 | 294 | 1487 | 34 | 3 | 5 |
| 236 | 9411239 | 303 | 1374 | 47 | 11 | 3 |
| 237 | 9411240 | 237 | 1217 | 35 | 3 | 4 |
| 238 | 9411241 | 217 | 746 | 23 | 1 | 2 |
| 239 | 9411242 | 243 | 1277 | 21 | 4 | 2 |
| 240 | 9411243 | 361 | 1443 | 30 | 7 | 5 |
| 241 | 9411244 | 236 | 1304 | 19 | 3 | 1 |
| 242 | 9411245 | 262 | 1007 | 23 | 5 | 3 |
| 243 | 9411246 | 220 | 913 | 20 | 4 | 3 |
| 244 | 9411247 | 233 | 1083 | 20 | 2 | 4 |
| 245 | 9411248 | 188 | 707 | 13 | 0 | 2 |
| 246 | 9411249 | 224 | 882 | 20 | 4 | 2 |
| 247 | 9411250 | 227 | 1006 | 18 | 2 | 2 |
| 248 | 9411251 | 299 | 1490 | 24 | 2 | 2 |
| 249 | 9411252 | 239 | 1164 | 19 | 4 | 4 |
| 250 | 9411253 | 269 | 1117 | 16 | 7 | 4 |
| 251 | 9411254 | 204 | 1106 | 17 | 9 | 2 |
| 252 | 9411255 | 284 | 1378 | 28 | 0 | 1 |
| 253 | 9411256 | 191 | 822 | 13 | 8 | 1 |
| 254 | 9411257 | 268 | 990 | 30 | 6 | 4 |
| 255 | 9411258 | 250 | 1155 | 33 | 3 | 4 |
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
| 280 | 9411283 | 300 | 1347 | 30 | 4 | 3 |
| 281 | 9411284 | 270 | 925 | 29 | 9 | 2 |
| 282 | 9411285 | 362 | 1168 | 32 | 1 | 5 |
| 283 | 9411286 | 240 | 1208 | 23 | 1 | 3 |
| 284 | 9411287 | 243 | 927 | 17 | 9 | 5 |
| 285 | 9411288 | 231 | 987 | 23 | 1 | 4 |
| 286 | 9411289 | 218 | 928 | 29 | 3 | 3 |
| 287 | 9411290 | 249 | 998 | 30 | 5 | 5 |
| 288 | 9411291 | 331 | 1354 | 56 | 3 | 5 |
| 289 | 9411292 | 199 | 872 | 17 | 3 | 1 |
| 290 | 9411293 | 329 | 1311 | 30 | 5 | 5 |
| 291 | 9411294 | 222 | 732 | 16 | 1 | 2 |
| 292 | 9411295 | 289 | 1267 | 26 | 3 | 3 |
| 293 | 9411296 | 276 | 1225 | 32 | 2 | 4 |
| 294 | 9411297 | 214 | 836 | 23 | 4 | 1 |
| 295 | 9411298 | 328 | 1249 | 34 | 7 | 4 |
| 296 | 9411299 | 269 | 985 | 30 | 3 | 3 |
| 297 | 9411300 | 272 | 1389 | 25 | 0 | 4 |
| 298 | 9411301 | 230 | 699 | 13 | 1 | 2 |
| 299 | 9411302 | 334 | 1411 | 14 | 2 | 5 |
| 300 | 9411303 | 264 | 1382 | 38 | 2 | 3 |
| 301 | 9411304 | 276 | 1056 | 21 | 3 | 5 |
| 302 | 9411305 | 311 | 1224 | 26 | 6 | 4 |
| 303 | 9411306 | 281 | 917 | 20 | 2 | 4 |
| 304 | 9411307 | 326 | 1493 | 45 | 0 | 5 |
| 305 | 9411308 | 261 | 1132 | 23 | 3 | 3 |
| 306 | 9411309 | 248 | 869 | 19 | 2 | 4 |
| 307 | 9411310 | 206 | 1008 | 21 | 5 | 4 |
| 308 | 9411311 | 291 | 1184 | 30 | 5 | 3 |
| 309 | 9411312 | 269 | 1130 | 18 | 3 | 2 |
| 310 | 9411313 | 218 | 1196 | 26 | 2 | 2 |
| 311 | 9411314 | 240 | 1156 | 36 | 1 | 3 |
| 312 | 9411315 | 211 | 771 | 24 | 3 | 3 |
| 313 | 9411316 | 223 | 772 | 21 | 4 | 4 |
| 314 | 9411317 | 354 | 1282 | 28 | 2 | 2 |
| 315 | 9411318 | 311 | 1136 | 38 | 0 | 6 |
| 316 | 9411319 | 178 | 626 | 16 | 2 | 2 |
| 317 | 9411320 | 238 | 1071 | 40 | 4 | 3 |
| 318 | 9411321 | 268 | 1234 | 24 | 1 | 2 |
| 319 | 9411322 | 217 | 657 | 18 | 0 | 4 |
| 320 | 9411323 | 212 | 704 | 18 | 2 | 2 |
| 321 | 9411324 | 194 | 904 | 16 | 1 | 0 |
| 322 | 9411325 | 203 | 929 | 18 | 1 | 1 |
| 323 | 9411326 | 240 | 946 | 30 | 3 | 1 |
| 324 | 9411327 | 262 | 944 | 33 | 9 | 4 |
| 325 | 9411328 | 196 | 763 | 30 | 2 | 2 |
| 326 | 9411329 | 217 | 926 | 19 | 2 | 4 |
| 327 | 9411330 | 245 | 1127 | 35 | 1 | 5 |
| 328 | 9411331 | 306 | 1480 | 25 | 3 | 3 |
| 329 | 9411332 | 198 | 736 | 11 | 4 | 1 |
| 330 | 9411333 | 336 | 1204 | 32 | 4 | 3 |
| 331 | 9411334 | 187 | 839 | 11 | 1 | 2 |
| 332 | 9411335 | 321 | 1990 | 30 | 2 | 1 |
| 333 | 9411336 | 283 | 1256 | 18 | 2 | 4 |
| 334 | 9411337 | 263 | 1337 | 32 | 5 | 5 |
| 335 | 9411338 | 195 | 848 | 18 | 1 | 2 |
| 336 | 9411339 | 231 | 951 | 24 | 6 | 2 |
| 337 | 9411340 | 196 | 991 | 17 | 2 | 3 |
| 338 | 9411341 | 183 | 880 | 20 | 2 | 2 |
| 339 | 9411342 | 280 | 1232 | 38 | 6 | 2 |
| 340 | 9411343 | 195 | 802 | 12 | 6 | 4 |
| 341 | 9411344 | 232 | 953 | 29 | 9 | 4 |
| 342 | 9411345 | 500 | 2653 | 35 | 4 | 4 |
| 343 | 9411346 | 207 | 931 | 21 | 4 | 3 |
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
| 368 | 9411371 | 216 | 854 | 16 | 4 | 3 |
| 369 | 9411372 | 200 | 829 | 22 | 2 | 3 |
| 370 | 9411373 | 367 | 1622 | 43 | 2 | 3 |
| 371 | 9411374 | 250 | 1125 | 23 | 2 | 2 |
| 372 | 9411375 | 181 | 663 | 13 | 4 | 3 |
| 373 | 9411376 | 187 | 741 | 21 | 4 | 4 |
| 374 | 9411377 | 195 | 789 | 23 | 2 | 3 |
| 375 | 9411378 | 302 | 1099 | 28 | 2 | 5 |
| 376 | 9411379 | 323 | 1255 | 31 | 1 | 5 |
| 377 | 9411380 | 167 | 737 | 5 | 1 | 5 |
| 378 | 9411381 | 218 | 871 | 16 | 1 | 3 |
| 379 | 9411382 | 239 | 941 | 26 | 3 | 4 |
| 380 | 9411383 | 266 | 1211 | 30 | 2 | 2 |
| 381 | 9411384 | 263 | 1151 | 21 | 1 | 3 |
| 382 | 9411385 | 281 | 988 | 40 | 2 | 5 |
| 383 | 9411386 | 248 | 1049 | 23 | 3 | 2 |
| 384 | 9411387 | 306 | 1164 | 36 | 4 | 4 |
| 385 | 9411388 | 289 | 1016 | 22 | 3 | 4 |
| 386 | 9411389 | 293 | 1154 | 27 | 5 | 4 |
| 387 | 9411390 | 214 | 932 | 13 | 5 | 3 |
| 388 | 9411391 | 248 | 973 | 22 | 2 | 5 |
| 389 | 9411392 | 299 | 982 | 31 | 0 | 4 |
| 390 | 9411393 | 274 | 1013 | 31 | 1 | 4 |
| 391 | 9411394 | 254 | 1105 | 24 | 0 | 5 |
| 392 | 9411395 | 256 | 921 | 17 | 2 | 3 |
| 393 | 9411396 | 195 | 595 | 16 | 1 | 4 |
| 394 | 9411397 | 254 | 1053 | 30 | 3 | 5 |
| 395 | 9411398 | 247 | 1003 | 24 | 3 | 2 |
| 396 | 9411399 | 271 | 989 | 29 | 0 | 5 |
| 397 | 9411400 | 296 | 1299 | 48 | 2 | 4 |
| 398 | 9411401 | 249 | 1058 | 25 | 2 | 3 |
| 399 | 9411402 | 324 | 1283 | 32 | 0 | 4 |
| 400 | 9411403 | 251 | 1126 | 27 | 1 | 3 |
| 401 | 9411404 | 196 | 667 | 13 | 4 | 2 |
| 402 | 9411405 | 283 | 1313 | 45 | 1 | 5 |
| 403 | 9411406 | 261 | 1003 | 22 | 2 | 3 |
| 404 | 9411407 | 256 | 1054 | 28 | 2 | 3 |
| 405 | 9411408 | 243 | 1265 | 33 | 1 | 4 |
| 406 | 9411409 | 221 | 897 | 20 | 2 | 2 |
| 407 | 9411410 | 256 | 668 | 19 | 4 | 3 |
| 408 | 9411411 | 230 | 1007 | 18 | 2 | 1 |
| 409 | 9411412 | 266 | 1294 | 33 | 1 | 4 |
| 410 | 9411413 | 249 | 960 | 18 | 11 | 3 |
| 411 | 9411414 | 218 | 873 | 19 | 1 | 4 |
| 412 | 9411415 | 177 | 732 | 24 | 5 | 2 |
| 413 | 9411416 | 190 | 747 | 25 | 1 | 2 |
| 414 | 9411417 | 233 | 859 | 23 | 5 | 1 |
| 415 | 9411418 | 182 | 713 | 13 | 3 | 1 |
| 416 | 9411419 | 349 | 1751 | 34 | 7 | 3 |
| 417 | 9411420 | 213 | 950 | 21 | 3 | 1 |
| 418 | 9411421 | 255 | 1307 | 22 | 1 | 1 |
| 419 | 9411422 | 180 | 589 | 15 | 0 | 4 |
| 420 | 9411423 | 266 | 1286 | 29 | 2 | 3 |
| 421 | 9411424 | 224 | 1052 | 20 | 6 | 2 |
| 422 | 9411425 | 392 | 1507 | 30 | 3 | 3 |
| 423 | 9411426 | 217 | 1004 | 18 | 1 | 2 |
| 424 | 9411427 | 238 | 914 | 19 | 5 | 2 |
| 425 | 9411428 | 216 | 951 | 18 | 3 | 4 |
| 426 | 9411429 | 201 | 621 | 18 | 3 | 1 |
| 427 | 9411430 | 249 | 940 | 28 | 7 | 5 |
| 428 | 9411431 | 200 | 824 | 11 | 6 | 3 |
| 429 | 9411432 | 255 | 1241 | 34 | 2 | 3 |
| 430 | 9411433 | 262 | 1237 | 28 | 5 | 4 |
| 431 | 9411434 | 441 | 2109 | 47 | 2 | 4 |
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
| 456 | 9411459 | 199 | 986 | 10 | 5 | 3 |
| 457 | 9411460 | 320 | 1380 | 28 | 5 | 1 |
| 458 | 9411461 | 198 | 769 | 25 | 3 | 1 |
| 459 | 9411462 | 224 | 974 | 7 | 4 | 1 |
| 460 | 9411463 | 219 | 942 | 23 | 3 | 4 |
| 461 | 9411464 | 339 | 1082 | 35 | 2 | 4 |
| 462 | 9411465 | 220 | 994 | 26 | 3 | 3 |
| 463 | 9411466 | 227 | 784 | 22 | 2 | 4 |
| 464 | 9411467 | 342 | 1056 | 25 | 1 | 4 |
| 465 | 9411468 | 254 | 979 | 24 | 0 | 4 |
| 466 | 9411469 | 303 | 1115 | 29 | 1 | 5 |
| 467 | 9411470 | 246 | 1019 | 27 | 1 | 6 |
| 468 | 9411471 | 352 | 1679 | 27 | 4 | 4 |
| 469 | 9411472 | 245 | 1034 | 23 | 3 | 4 |
| 470 | 9411473 | 277 | 785 | 25 | 0 | 4 |
| 471 | 9411474 | 248 | 1136 | 26 | 2 | 4 |
| 472 | 9411475 | 245 | 870 | 25 | 2 | 3 |
| 473 | 9411476 | 207 | 732 | 18 | 3 | 2 |
| 474 | 9411477 | 229 | 1075 | 11 | 2 | 2 |
| 475 | 9411478 | 221 | 686 | 17 | 1 | 2 |
| 476 | 9411479 | 191 | 849 | 17 | 4 | 1 |
| 477 | 9411480 | 268 | 1108 | 23 | 4 | 2 |
| 478 | 9411481 | 239 | 951 | 19 | 7 | 4 |
| 479 | 9411482 | 223 | 800 | 18 | 3 | 4 |
| 480 | 9411483 | 317 | 1424 | 35 | 5 | 1 |
| 481 | 9411484 | 255 | 994 | 12 | 2 | 2 |
| 482 | 9411485 | 256 | 1099 | 33 | 9 | 4 |
| 483 | 9411486 | 221 | 954 | 20 | 2 | 3 |
| 484 | 9411487 | 275 | 1017 | 27 | 1 | 4 |
| 485 | 9411488 | 271 | 1265 | 34 | 6 | 5 |
| 486 | 9411489 | 252 | 854 | 28 | 4 | 5 |
| 487 | 9411490 | 265 | 1096 | 28 | 1 | 3 |
| 488 | 9411491 | 220 | 961 | 24 | 2 | 3 |
| 489 | 9411492 | 193 | 710 | 15 | 2 | 2 |
| 490 | 9411493 | 265 | 1183 | 21 | 1 | 3 |
| 491 | 9411494 | 236 | 735 | 23 | 4 | 3 |
| 492 | 9411495 | 267 | 1157 | 34 | 2 | 4 |
| 493 | 9411496 | 164 | 743 | 18 | 2 | 1 |
| 494 | 9411497 | 171 | 708 | 23 | 1 | 2 |
| 495 | 9411498 | 190 | 605 | 20 | 4 | 3 |
| 496 | 9411499 | 281 | 1084 | 35 | 3 | 3 |
| 497 | 9411500 | 241 | 1158 | 37 | 3 | 3 |
| 498 | 9411501 | 236 | 1255 | 34 | 2 | 3 |
| 499 | 9411502 | 312 | 1083 | 32 | 2 | 4 |
| 500 | 9411503 | 216 | 846 | 18 | 7 | 1 |
| 501 | 9411504 | 216 | 1043 | 31 | 4 | 4 |
| 502 | 9411505 | 202 | 947 | 17 | 3 | 2 |
| 503 | 9411506 | 226 | 924 | 13 | 0 | 2 |
| 504 | 9411507 | 241 | 1165 | 28 | 2 | 3 |
| 505 | 9411508 | 250 | 1142 | 12 | 2 | 1 |
| 506 | 9411509 | 243 | 927 | 22 | 3 | 4 |
| 507 | 9411510 | 265 | 1288 | 22 | 2 | 2 |
| 508 | 9411511 | 215 | 947 | 17 | 1 | 2 |
| 509 | 9411512 | 295 | 1630 | 22 | 1 | 5 |
| 510 | 9411513 | 272 | 939 | 20 | 3 | 5 |
| 511 | 9411514 | 257 | 1079 | 26 | 4 | 3 |
| 512 | 9411515 | 214 | 918 | 3 | 7 | 4 |
| 513 | 9411516 | 176 | 695 | 17 | 3 | 1 |
| 514 | 9411517 | 249 | 1067 | 26 | 6 | 3 |
| 515 | 9411518 | 228 | 1009 | 12 | 2 | 5 |
| 516 | 9411519 | 206 | 801 | 18 | 2 | 4 |
| 517 | 9411520 | 317 | 1249 | 35 | 2 | 5 |
| 518 | 9411521 | 208 | 860 | 24 | 6 | 4 |
| 519 | 9411522 | 292 | 1371 | 18 | 2 | 2 |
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
| 544 | 9411547 | 309 | 1504 | 42 | 9 | 3 |
| 545 | 9411548 | 236 | 1124 | 20 | 4 | 0 |
| 546 | 9411549 | 246 | 965 | 20 | 7 | 2 |
| 547 | 9411550 | 276 | 978 | 29 | 10 | 3 |
| 548 | 9411551 | 259 | 1117 | 23 | 1 | 3 |
| 549 | 9411552 | 219 | 894 | 24 | 1 | 2 |
| 550 | 9411553 | 195 | 825 | 18 | 2 | 1 |
| 551 | 9411554 | 237 | 1053 | 22 | 4 | 3 |
| 552 | 9411555 | 315 | 1100 | 36 | 1 | 5 |
| 553 | 9411556 | 280 | 1472 | 14 | 3 | 3 |
| 554 | 9411557 | 299 | 1005 | 25 | 3 | 5 |
| 555 | 9411558 | 277 | 1339 | 30 | 6 | 3 |
| 556 | 9411559 | 215 | 998 | 26 | 0 | 4 |
| 557 | 9411560 | 228 | 732 | 20 | 0 | 4 |
| 558 | 9411561 | 279 | 930 | 10 | 2 | 1 |
| 559 | 9411562 | 195 | 831 | 19 | 2 | 3 |
| 560 | 9411563 | 283 | 1331 | 27 | 5 | 5 |
| 561 | 9411564 | 263 | 986 | 22 | 4 | 3 |
| 562 | 9411565 | 229 | 896 | 18 | 6 | 1 |
| 563 | 9411566 | 306 | 1357 | 35 | 4 | 5 |
| 564 | 9411567 | 261 | 1117 | 36 | 2 | 5 |
| 565 | 9411568 | 218 | 806 | 15 | 3 | 3 |
| 566 | 9411569 | 352 | 1386 | 37 | 3 | 5 |
| 567 | 9411570 | 234 | 988 | 15 | 0 | 5 |
| 568 | 9411571 | 194 | 747 | 21 | 2 | 2 |
| 569 | 9411572 | 247 | 930 | 27 | 0 | 5 |
| 570 | 9411573 | 287 | 1522 | 28 | 3 | 2 |
| 571 | 9411574 | 240 | 1113 | 29 | 4 | 4 |
| 572 | 9411575 | 246 | 1236 | 23 | 0 | 3 |
| 573 | 9411576 | 183 | 683 | 21 | 1 | 2 |
| 574 | 9411577 | 298 | 1312 | 31 | 3 | 3 |
| 575 | 9411578 | 212 | 1036 | 25 | 2 | 3 |
| 576 | 9411579 | 270 | 871 | 31 | 7 | 4 |
| 577 | 9411580 | 179 | 664 | 16 | 2 | 3 |
| 578 | 9411581 | 189 | 776 | 21 | 1 | 4 |
| 579 | 9411582 | 226 | 754 | 21 | 3 | 3 |
| 580 | 9411583 | 375 | 1234 | 33 | 3 | 6 |
| 581 | 9411584 | 315 | 1188 | 35 | 2 | 5 |
| 582 | 9411585 | 229 | 863 | 28 | 1 | 4 |
| 583 | 9411586 | 309 | 1158 | 31 | 0 | 3 |
| 584 | 9411587 | 338 | 1520 | 38 | 1 | 3 |
| 585 | 9411588 | 216 | 879 | 20 | 4 | 3 |
| 586 | 9411589 | 251 | 1084 | 29 | 0 | 2 |
| 587 | 9411590 | 207 | 877 | 24 | 2 | 2 |
| 588 | 9411591 | 213 | 931 | 19 | 5 | 3 |
| 589 | 9411592 | 234 | 978 | 26 | 3 | 4 |
| 590 | 9411593 | 221 | 822 | 20 | 0 | 2 |
| 591 | 9411594 | 242 | 1019 | 32 | 2 | 4 |
| 592 | 9411595 | 214 | 1089 | 19 | 5 | 2 |
| 593 | 9411596 | 179 | 752 | 12 | 1 | 2 |
| 594 | 9411597 | 331 | 1510 | 25 | 1 | 2 |
| 595 | 9411598 | 217 | 1019 | 31 | 5 | 4 |
| 596 | 9411599 | 263 | 1078 | 23 | 0 | 2 |
| 597 | 9411600 | 235 | 868 | 18 | 6 | 1 |
| 598 | 9411601 | 270 | 1001 | 38 | 4 | 4 |
| 599 | 9411602 | 178 | 710 | 12 | 4 | 2 |
| 600 | 9411603 | 238 | 1220 | 26 | 8 | 4 |
| 601 | 9411604 | 500 | 2103 | 66 | 8 | 6 |
| 602 | 9411605 | 332 | 1398 | 28 | 3 | 3 |
| 603 | 9411606 | 313 | 1791 | 37 | 2 | 5 |
| 604 | 9411607 | 236 | 939 | 19 | 4 | 3 |
| 605 | 9411608 | 281 | 1383 | 37 | 3 | 4 |
| 606 | 9411609 | 258 | 1243 | 18 | 2 | 5 |
| 607 | 9411610 | 332 | 1775 | 26 | 0 | 3 |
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
| 632 | 9411635 | 198 | 920 | 21 | 0 | 3 |
| 633 | 9411636 | 204 | 739 | 21 | 4 | 4 |
| 634 | 9411637 | 240 | 1056 | 14 | 12 | 3 |
| 635 | 9411638 | 199 | 914 | 19 | 2 | 1 |
| 636 | 9411639 | 208 | 941 | 4 | 6 | 2 |
| 637 | 9411640 | 208 | 1023 | 23 | 4 | 1 |
| 638 | 9411641 | 294 | 1238 | 26 | 7 | 3 |
| 639 | 9411642 | 240 | 1076 | 18 | 6 | 2 |
| 640 | 9411643 | 221 | 969 | 20 | 3 | 5 |
| 641 | 9411644 | 300 | 1315 | 31 | 5 | 4 |
| 642 | 9411645 | 212 | 920 | 22 | 4 | 2 |
| 643 | 9411646 | 313 | 1211 | 46 | 1 | 5 |
| 644 | 9411647 | 239 | 1061 | 20 | 3 | 4 |
| 645 | 9411648 | 334 | 1648 | 31 | 0 | 4 |
| 646 | 9411649 | 235 | 1062 | 30 | 2 | 2 |
| 647 | 9411650 | 288 | 1095 | 26 | 5 | 5 |
| 648 | 9411651 | 280 | 1243 | 15 | 1 | 3 |
| 649 | 9411652 | 262 | 940 | 12 | 6 | 5 |
| 650 | 9411653 | 281 | 978 | 19 | 5 | 6 |
| 651 | 9411654 | 262 | 903 | 19 | 5 | 3 |
| 652 | 9411655 | 228 | 940 | 15 | 2 | 2 |
| 653 | 9411656 | 411 | 1875 | 53 | 5 | 6 |
| 654 | 9411657 | 263 | 1154 | 13 | 2 | 6 |
| 655 | 9411658 | 309 | 1038 | 28 | 2 | 4 |
| 656 | 9411659 | 223 | 706 | 16 | 1 | 2 |
| 657 | 9411660 | 317 | 1404 | 27 | 3 | 4 |
| 658 | 9411661 | 235 | 942 | 18 | 4 | 2 |
| 659 | 9411662 | 170 | 726 | 20 | 1 | 2 |
| 660 | 9411663 | 257 | 1315 | 35 | 3 | 3 |
| 661 | 9411664 | 203 | 863 | 16 | 4 | 2 |
| 662 | 9411665 | 283 | 809 | 37 | 5 | 4 |
| 663 | 9411666 | 220 | 907 | 13 | 1 | 3 |
| 664 | 9411667 | 242 | 1003 | 32 | 2 | 4 |
| 665 | 9411668 | 279 | 937 | 31 | 7 | 3 |
| 666 | 9411669 | 242 | 1178 | 32 | 1 | 3 |
| 667 | 9411670 | 286 | 1186 | 29 | 1 | 4 |
| 668 | 9411671 | 282 | 1136 | 26 | 1 | 4 |
| 669 | 9411672 | 230 | 862 | 23 | 1 | 3 |
| 670 | 9411673 | 247 | 1011 | 21 | 0 | 4 |
| 671 | 9411674 | 178 | 698 | 23 | 5 | 1 |
| 672 | 9411675 | 283 | 1268 | 44 | 2 | 6 |
| 673 | 9411676 | 190 | 783 | 16 | 1 | 0 |
| 674 | 9411677 | 500 | 2412 | 45 | 1 | 3 |
| 675 | 9411678 | 237 | 1057 | 34 | 2 | 3 |
| 676 | 9411679 | 403 | 1741 | 37 | 2 | 3 |
| 677 | 9411680 | 187 | 748 | 20 | 3 | 1 |
| 678 | 9411681 | 221 | 822 | 17 | 1 | 3 |
| 679 | 9411682 | 230 | 895 | 20 | 2 | 3 |
| 680 | 9411683 | 367 | 1423 | 41 | 2 | 4 |
| 681 | 9411684 | 338 | 1784 | 45 | 7 | 3 |
| 682 | 9411685 | 210 | 1068 | 28 | 1 | 3 |
| 683 | 9411686 | 285 | 1530 | 34 | 6 | 3 |
| 684 | 9411687 | 237 | 1047 | 20 | 3 | 3 |
| 685 | 9411688 | 279 | 1299 | 37 | 4 | 2 |
| 686 | 9411689 | 411 | 1701 | 45 | 8 | 2 |
| 687 | 9411690 | 243 | 1413 | 37 | 3 | 1 |
| 688 | 9411691 | 178 | 632 | 17 | 2 | 2 |
| 689 | 9411692 | 215 | 859 | 13 | 9 | 1 |
| 690 | 9411693 | 267 | 1199 | 27 | 3 | 2 |
| 691 | 9411694 | 185 | 860 | 16 | 1 | 2 |
| 692 | 9411695 | 255 | 1005 | 35 | 5 | 4 |
| 693 | 9411696 | 305 | 1333 | 25 | 4 | 4 |
| 694 | 9411697 | 245 | 850 | 22 | 5 | 2 |
| 695 | 9411698 | 225 | 947 | 15 | 0 | 4 |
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
| 720 | 9411723 | 217 | 749 | 24 | 2 | 3 |
| 721 | 9411724 | 247 | 1025 | 21 | 2 | 5 |
| 722 | 9411725 | 254 | 942 | 26 | 2 | 2 |
| 723 | 9411726 | 265 | 1151 | 17 | 9 | 5 |
| 724 | 9411727 | 287 | 921 | 23 | 1 | 3 |
| 725 | 9411728 | 204 | 717 | 19 | 4 | 4 |
| 726 | 9411729 | 306 | 1349 | 33 | 6 | 4 |
| 727 | 9411730 | 255 | 1018 | 19 | 3 | 3 |
| 728 | 9411731 | 269 | 1167 | 25 | 1 | 3 |
| 729 | 9411732 | 359 | 1605 | 33 | 1 | 5 |
| 730 | 9411733 | 171 | 645 | 13 | 4 | 1 |
| 731 | 9411734 | 283 | 922 | 13 | 6 | 5 |
| 732 | 9411735 | 192 | 745 | 17 | 2 | 3 |
| 733 | 9411736 | 235 | 922 | 11 | 10 | 2 |
| 734 | 9411737 | 166 | 611 | 6 | 3 | 1 |
| 735 | 9411738 | 266 | 1325 | 19 | 5 | 5 |
| 736 | 9411739 | 229 | 821 | 16 | 0 | 3 |
| 737 | 9411740 | 246 | 1217 | 26 | 5 | 3 |
| 738 | 9411741 | 452 | 1960 | 41 | 0 | 4 |
| 739 | 9411742 | 192 | 788 | 14 | 0 | 3 |
| 740 | 9411743 | 236 | 1093 | 32 | 2 | 4 |
| 741 | 9411744 | 240 | 1002 | 19 | 5 | 5 |
| 742 | 9411745 | 233 | 1035 | 24 | 3 | 3 |
| 743 | 9411746 | 288 | 1007 | 25 | 2 | 3 |
| 744 | 9411747 | 224 | 1025 | 21 | 2 | 2 |
| 745 | 9411748 | 292 | 1479 | 35 | 4 | 3 |
| 746 | 9411749 | 291 | 802 | 20 | 0 | 4 |
| 747 | 9411750 | 283 | 1123 | 32 | 2 | 4 |
| 748 | 9411751 | 237 | 1023 | 30 | 3 | 1 |
| 749 | 9411752 | 239 | 1117 | 29 | 2 | 2 |
| 750 | 9411753 | 463 | 1729 | 47 | 2 | 4 |
| 751 | 9411754 | 264 | 1024 | 27 | 1 | 3 |
| 752 | 9411755 | 235 | 970 | 22 | 0 | 2 |
| 753 | 9411756 | 276 | 1078 | 21 | 2 | 4 |
| 754 | 9411757 | 296 | 1332 | 38 | 0 | 4 |
| 755 | 9411758 | 249 | 1079 | 27 | 1 | 2 |
| 756 | 9411759 | 199 | 824 | 20 | 2 | 2 |
| 757 | 9411760 | 186 | 737 | 20 | 1 | 2 |
| 758 | 9411761 | 289 | 1508 | 36 | 5 | 3 |
| 759 | 9411762 | 309 | 1290 | 38 | 3 | 3 |
| 760 | 9411763 | 287 | 1060 | 36 | 1 | 6 |
| 761 | 9411764 | 220 | 966 | 19 | 1 | 4 |
| 762 | 9411765 | 242 | 1006 | 32 | 9 | 3 |
| 763 | 9411766 | 254 | 1024 | 23 | 3 | 2 |
| 764 | 9411767 | 236 | 912 | 23 | 8 | 0 |
| 765 | 9411768 | 211 | 848 | 23 | 8 | 2 |
| 766 | 9411769 | 267 | 1208 | 32 | 10 | 4 |
| 767 | 9411770 | 229 | 804 | 18 | 3 | 1 |
| 768 | 9411771 | 286 | 1423 | 47 | 4 | 4 |
| 769 | 9411772 | 258 | 1198 | 23 | 4 | 2 |
| 770 | 9411773 | 270 | 1103 | 33 | 4 | 3 |
| 771 | 9411774 | 254 | 1111 | 18 | 5 | 4 |
| 772 | 9411775 | 212 | 817 | 22 | 6 | 5 |
| 773 | 9411776 | 270 | 1247 | 34 | 3 | 3 |
| 774 | 9411777 | 225 | 1060 | 24 | 3 | 3 |
| 775 | 9411778 | 208 | 857 | 19 | 4 | 3 |
| 776 | 9411779 | 246 | 1015 | 21 | 1 | 4 |
| 777 | 9411780 | 426 | 1736 | 54 | 7 | 5 |
| 778 | 9411781 | 231 | 1087 | 27 | 4 | 3 |
| 779 | 9411782 | 174 | 722 | 19 | 4 | 4 |
| 780 | 9411783 | 217 | 963 | 25 | 2 | 4 |
| 781 | 9411784 | 329 | 1816 | 41 | 10 | 4 |
| 782 | 9411785 | 283 | 1470 | 27 | 6 | 5 |
| 783 | 9411786 | 258 | 1186 | 20 | 4 | 4 |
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
| 808 | 9411811 | 241 | 1026 | 28 | 2 | 4 |
| 809 | 9411812 | 295 | 1330 | 25 | 1 | 4 |
| 810 | 9411813 | 216 | 921 | 19 | 7 | 2 |
| 811 | 9411814 | 361 | 1852 | 40 | 7 | 3 |
| 812 | 9411815 | 192 | 795 | 19 | 5 | 3 |
| 813 | 9411816 | 267 | 1206 | 26 | 4 | 3 |
| 814 | 9411817 | 198 | 807 | 19 | 8 | 3 |
| 815 | 9411818 | 252 | 1072 | 27 | 3 | 3 |
| 816 | 9411819 | 239 | 926 | 8 | 2 | 4 |
| 817 | 9411820 | 373 | 1748 | 31 | 0 | 4 |
| 818 | 9411821 | 244 | 841 | 17 | 3 | 4 |
| 819 | 9411822 | 229 | 729 | 15 | 5 | 5 |
| 820 | 9411823 | 256 | 1151 | 20 | 6 | 4 |
| 821 | 9411824 | 337 | 1433 | 42 | 9 | 4 |
| 822 | 9411825 | 324 | 1465 | 31 | 4 | 4 |
| 823 | 9411826 | 235 | 1036 | 20 | 3 | 3 |
| 824 | 9411827 | 272 | 1107 | 12 | 1 | 2 |
| 825 | 9411828 | 252 | 897 | 19 | 2 | 4 |
| 826 | 9411829 | 230 | 971 | 16 | 2 | 4 |
| 827 | 9411830 | 215 | 761 | 21 | 1 | 4 |
| 828 | 9411831 | 319 | 1470 | 28 | 0 | 3 |
| 829 | 9411832 | 276 | 1159 | 30 | 2 | 4 |
| 830 | 9411833 | 290 | 855 | 27 | 5 | 4 |
| 831 | 9411834 | 357 | 1625 | 33 | 2 | 3 |
| 832 | 9411835 | 324 | 1175 | 26 | 2 | 3 |
| 833 | 9411836 | 207 | 772 | 29 | 2 | 4 |
| 834 | 9411837 | 326 | 1475 | 29 | 1 | 3 |
| 835 | 9411838 | 345 | 1418 | 39 | 4 | 3 |
| 836 | 9411839 | 330 | 1577 | 40 | 3 | 3 |
| 837 | 9411840 | 183 | 713 | 10 | 6 | 3 |
| 838 | 9411841 | 299 | 1097 | 17 | 0 | 2 |
| 839 | 9411842 | 255 | 1065 | 26 | 1 | 3 |
| 840 | 9411843 | 247 | 1018 | 35 | 1 | 3 |
| 841 | 9411844 | 256 | 1006 | 33 | 1 | 3 |
| 842 | 9411845 | 338 | 1259 | 41 | 3 | 4 |
| 843 | 9411846 | 311 | 1358 | 30 | 1 | 2 |
| 844 | 9411847 | 298 | 1434 | 35 | 0 | 3 |
| 845 | 9411848 | 191 | 576 | 11 | 4 | 2 |
| 846 | 9411849 | 223 | 988 | 25 | 0 | 3 |
| 847 | 9411850 | 215 | 881 | 26 | 1 | 2 |
| 848 | 9411851 | 273 | 1339 | 33 | 7 | 2 |
| 849 | 9411852 | 193 | 714 | 7 | 5 | 2 |
| 850 | 9411853 | 257 | 1015 | 32 | 3 | 4 |
| 851 | 9411854 | 269 | 1168 | 29 | 3 | 4 |
| 852 | 9411855 | 284 | 1320 | 38 | 5 | 3 |
| 853 | 9411856 | 208 | 977 | 24 | 0 | 2 |
| 854 | 9411857 | 271 | 1295 | 30 | 1 | 1 |
| 855 | 9411858 | 243 | 854 | 27 | 2 | 4 |
| 856 | 9411859 | 256 | 1114 | 21 | 10 | 3 |
| 857 | 9411860 | 288 | 1418 | 28 | 4 | 3 |
| 858 | 9411861 | 275 | 1306 | 23 | 6 | 4 |
| 859 | 9411862 | 204 | 737 | 20 | 1 | 3 |
| 860 | 9411863 | 240 | 1055 | 29 | 3 | 3 |
| 861 | 9411864 | 277 | 1385 | 29 | 2 | 1 |
| 862 | 9411865 | 239 | 1083 | 28 | 1 | 2 |
| 863 | 9411866 | 260 | 1300 | 26 | 3 | 2 |
| 864 | 9411867 | 259 | 1260 | 31 | 1 | 4 |
| 865 | 9411868 | 257 | 1169 | 24 | 3 | 2 |
| 866 | 9411869 | 275 | 1272 | 32 | 11 | 2 |
| 867 | 9411870 | 305 | 1199 | 21 | 2 | 1 |
| 868 | 9411871 | 287 | 1316 | 18 | 5 | 3 |
| 869 | 9411872 | 297 | 1183 | 34 | 1 | 4 |
| 870 | 9411873 | 256 | 1066 | 27 | 3 | 4 |
| 871 | 9411874 | 405 | 1844 | 45 | 2 | 5 |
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
| 896 | 9411899 | 237 | 1095 | 19 | 2 | 2 |
| 897 | 9411900 | 238 | 892 | 13 | 2 | 3 |
| 898 | 9411901 | 282 | 1301 | 25 | 1 | 6 |
| 899 | 9411902 | 226 | 826 | 33 | 4 | 3 |
| 900 | 9411903 | 228 | 1178 | 32 | 4 | 2 |
| 901 | 9411904 | 238 | 922 | 38 | 8 | 3 |
| 902 | 9411905 | 211 | 864 | 24 | 2 | 3 |
| 903 | 9411906 | 203 | 981 | 24 | 2 | 2 |
| 904 | 9411907 | 246 | 810 | 17 | 8 | 3 |
| 905 | 9411908 | 220 | 659 | 19 | 1 | 3 |
| 906 | 9411909 | 271 | 1290 | 27 | 5 | 4 |
| 907 | 9411910 | 434 | 1961 | 55 | 3 | 6 |
| 908 | 9411911 | 274 | 1239 | 23 | 6 | 3 |
| 909 | 9411912 | 298 | 975 | 31 | 2 | 5 |
| 910 | 9411913 | 294 | 1097 | 31 | 4 | 4 |
| 911 | 9411914 | 250 | 1171 | 30 | 6 | 2 |
| 912 | 9411915 | 193 | 734 | 18 | 0 | 1 |
| 913 | 9411916 | 343 | 1167 | 28 | 3 | 4 |
| 914 | 9411917 | 299 | 1124 | 36 | 2 | 4 |
| 915 | 9411918 | 338 | 1466 | 31 | 4 | 3 |
| 916 | 9411919 | 339 | 1450 | 27 | 2 | 5 |
| 917 | 9411920 | 345 | 1438 | 23 | 3 | 5 |
| 918 | 9411921 | 222 | 991 | 17 | 0 | 1 |
| 919 | 9411922 | 319 | 1182 | 27 | 2 | 3 |
| 920 | 9411923 | 262 | 1070 | 31 | 3 | 3 |
| 921 | 9411924 | 203 | 792 | 16 | 3 | 3 |
| 922 | 9411925 | 212 | 915 | 16 | 4 | 1 |
| 923 | 9411926 | 374 | 1493 | 29 | 0 | 5 |
| 924 | 9411927 | 275 | 1121 | 26 | 2 | 3 |
| 925 | 9411928 | 215 | 710 | 21 | 5 | 2 |
| 926 | 9411929 | 358 | 1427 | 37 | 3 | 4 |
| 927 | 9411930 | 267 | 1248 | 30 | 4 | 3 |
| 928 | 9411931 | 174 | 655 | 20 | 1 | 2 |
| 929 | 9411932 | 249 | 851 | 18 | 0 | 2 |
| 930 | 9411933 | 225 | 820 | 17 | 1 | 2 |
| 931 | 9411934 | 243 | 743 | 26 | 2 | 2 |
| 932 | 9411935 | 226 | 804 | 26 | 2 | 3 |
| 933 | 9411936 | 268 | 916 | 28 | 4 | 4 |
| 934 | 9411937 | 321 | 1350 | 47 | 4 | 3 |
| 935 | 9411938 | 235 | 827 | 22 | 0 | 4 |
| 936 | 9411939 | 168 | 700 | 18 | 4 | 2 |
| 937 | 9411940 | 249 | 1109 | 39 | 6 | 4 |
| 938 | 9411941 | 265 | 1127 | 28 | 2 | 2 |
| 939 | 9411942 | 231 | 874 | 26 | 4 | 2 |
| 940 | 9411943 | 366 | 1460 | 50 | 4 | 4 |
| 941 | 9411944 | 209 | 1115 | 40 | 4 | 2 |
| 942 | 9411945 | 204 | 936 | 23 | 6 | 1 |
| 943 | 9411946 | 253 | 1113 | 25 | 3 | 3 |
| 944 | 9411947 | 211 | 887 | 21 | 5 | 1 |
| 945 | 9411948 | 358 | 1474 | 45 | 5 | 4 |
| 946 | 9411949 | 251 | 1084 | 27 | 1 | 3 |
| 947 | 9411950 | 212 | 905 | 19 | 7 | 2 |
| 948 | 9411951 | 266 | 1019 | 26 | 2 | 4 |
| 949 | 9411952 | 219 | 913 | 24 | 0 | 2 |
| 950 | 9411953 | 248 | 973 | 30 | 3 | 3 |
| 951 | 9411954 | 210 | 986 | 21 | 1 | 2 |
| 952 | 9411955 | 209 | 860 | 20 | 6 | 1 |
| 953 | 9411956 | 255 | 1186 | 29 | 3 | 4 |
| 954 | 9411957 | 217 | 975 | 23 | 4 | 2 |
| 955 | 9411958 | 212 | 1030 | 9 | 7 | 2 |
| 956 | 9411959 | 326 | 1464 | 37 | 4 | 4 |
| 957 | 9411960 | 257 | 1175 | 20 | 2 | 2 |
| 958 | 9411961 | 261 | 1305 | 43 | 3 | 5 |
| 959 | 9411962 | 304 | 1430 | 41 | 0 | 4 |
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
| 984 | 9411987 | 238 | 1103 | 23 | 5 | 3 |
| 985 | 9411988 | 186 | 789 | 21 | 4 | 2 |
| 986 | 9411989 | 241 | 862 | 19 | 0 | 3 |
| 987 | 9411990 | 228 | 867 | 21 | 6 | 2 |
| 988 | 9411991 | 273 | 1103 | 29 | 9 | 5 |
| 989 | 9411992 | 231 | 947 | 33 | 5 | 5 |
| 990 | 9411993 | 262 | 1092 | 19 | 4 | 5 |
| 991 | 9411994 | 212 | 969 | 16 | 1 | 3 |
| 992 | 9411995 | 250 | 1064 | 21 | 3 | 1 |
| 993 | 9411996 | 272 | 1420 | 25 | 3 | 5 |
| 994 | 9411997 | 231 | 844 | 21 | 1 | 1 |
| 995 | 9411998 | 247 | 1180 | 25 | 1 | 3 |
| 996 | 9411999 | 256 | 1077 | 15 | 6 | 3 |
| 997 | 9412000 | 200 | 612 | 17 | 2 | 4 |
| 998 | 9412001 | 238 | 882 | 12 | 2 | 4 |
| 999 | 9412002 | 293 | 1083 | 37 | 4 | 4 |
| 1000 | 9412003 | 216 | 853 | 8 | 1 | 4 |
| 1001 | 9412004 | 242 | 1254 | 11 | 6 | 4 |
| 1002 | 9412005 | 183 | 644 | 14 | 1 | 3 |
| 1003 | 9412006 | 222 | 1005 | 3 | 3 | 4 |
| 1004 | 9412007 | 307 | 981 | 34 | 4 | 5 |
| 1005 | 9412008 | 239 | 1144 | 32 | 0 | 4 |
| 1006 | 9412009 | 331 | 1404 | 25 | 0 | 4 |
| 1007 | 9412010 | 234 | 810 | 25 | 6 | 3 |
| 1008 | 9412011 | 208 | 930 | 20 | 1 | 1 |
| 1009 | 9412012 | 298 | 1140 | 37 | 1 | 4 |
| 1010 | 9412013 | 238 | 1042 | 27 | 0 | 2 |
| 1011 | 9412014 | 210 | 774 | 18 | 2 | 3 |
| 1012 | 9412015 | 300 | 1082 | 28 | 0 | 4 |
| 1013 | 9412016 | 347 | 1369 | 32 | 3 | 5 |
| 1014 | 9412017 | 335 | 1072 | 32 | 3 | 3 |
| 1015 | 9412018 | 396 | 1525 | 49 | 1 | 5 |
| 1016 | 9412019 | 210 | 808 | 27 | 2 | 4 |
| 1017 | 9412020 | 186 | 762 | 18 | 6 | 1 |
| 1018 | 9412021 | 335 | 1251 | 30 | 1 | 4 |
| 1019 | 9412022 | 238 | 946 | 34 | 3 | 4 |
| 1020 | 9412023 | 188 | 926 | 23 | 1 | 3 |
| 1021 | 9412024 | 238 | 856 | 23 | 0 | 3 |
| 1022 | 9412025 | 330 | 1243 | 50 | 5 | 5 |
| 1023 | 9412026 | 230 | 1026 | 21 | 1 | 3 |
| 1024 | 9412027 | 198 | 786 | 17 | 5 | 2 |
| 1025 | 9412028 | 207 | 822 | 20 | 6 | 2 |
| 1026 | 9412029 | 257 | 1123 | 35 | 4 | 4 |
| 1027 | 9412030 | 230 | 1185 | 15 | 4 | 2 |
| 1028 | 9412031 | 255 | 1050 | 28 | 2 | 2 |
| 1029 | 9412032 | 253 | 774 | 21 | 1 | 2 |
| 1030 | 9412033 | 304 | 1642 | 42 | 3 | 4 |
| 1031 | 9412034 | 219 | 1013 | 31 | 6 | 4 |
| 1032 | 9412035 | 227 | 958 | 24 | 9 | 2 |
| 1033 | 9412036 | 211 | 861 | 20 | 4 | 4 |
| 1034 | 9412037 | 229 | 1093 | 19 | 2 | 3 |
| 1035 | 9412038 | 182 | 800 | 7 | 5 | 2 |
| 1036 | 9412039 | 242 | 1273 | 18 | 6 | 4 |
| 1037 | 9412040 | 254 | 1282 | 30 | 8 | 2 |
| 1038 | 9412041 | 247 | 1236 | 16 | 0 | 3 |
| 1039 | 9412042 | 228 | 1013 | 20 | 8 | 2 |
| 1040 | 9412043 | 258 | 1145 | 29 | 3 | 2 |
| 1041 | 9412044 | 182 | 767 | 18 | 5 | 2 |
| 1042 | 9412045 | 179 | 777 | 11 | 1 | 2 |
| 1043 | 9412046 | 251 | 1215 | 21 | 4 | 4 |
| 1044 | 9412047 | 231 | 1253 | 24 | 0 | 2 |
| 1045 | 9412048 | 236 | 1169 | 14 | 4 | 4 |
| 1046 | 9412049 | 403 | 1753 | 39 | 2 | 4 |
| 1047 | 9412050 | 287 | 932 | 34 | 3 | 5 |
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
| 1072 | 9412075 | 257 | 1018 | 28 | 3 | 3 |
| 1073 | 9412076 | 262 | 945 | 27 | 2 | 4 |
| 1074 | 9412077 | 205 | 551 | 15 | 4 | 2 |
| 1075 | 9412078 | 226 | 1055 | 22 | 2 | 4 |
| 1076 | 9412079 | 251 | 954 | 20 | 3 | 2 |
| 1077 | 9412080 | 262 | 1052 | 29 | 6 | 5 |
| 1078 | 9412081 | 264 | 1001 | 22 | 3 | 2 |
| 1079 | 9412082 | 189 | 930 | 15 | 4 | 5 |
| 1080 | 9412083 | 268 | 1198 | 24 | 3 | 1 |
| 1081 | 9412084 | 318 | 1250 | 23 | 3 | 5 |
| 1082 | 9412085 | 190 | 734 | 13 | 2 | 1 |
| 1083 | 9412086 | 251 | 882 | 25 | 4 | 4 |
| 1084 | 9412087 | 199 | 851 | 27 | 2 | 4 |
| 1085 | 9412088 | 248 | 924 | 20 | 5 | 5 |
| 1086 | 9412089 | 250 | 1019 | 24 | 1 | 3 |
| 1087 | 9412090 | 258 | 1159 | 28 | 1 | 2 |
| 1088 | 9412091 | 284 | 1210 | 31 | 1 | 3 |
| 1089 | 9412092 | 292 | 1350 | 34 | 2 | 3 |
| 1090 | 9412093 | 229 | 1023 | 22 | 2 | 2 |
| 1091 | 9412094 | 474 | 1543 | 42 | 7 | 6 |
| 1092 | 9412095 | 234 | 875 | 27 | 4 | 4 |
| 1093 | 9412096 | 278 | 971 | 36 | 1 | 5 |
| 1094 | 9412097 | 239 | 907 | 11 | 3 | 2 |
| 1095 | 9412098 | 202 | 830 | 16 | 7 | 3 |
| 1096 | 9412099 | 303 | 1531 | 29 | 1 | 4 |
| 1097 | 9412100 | 284 | 1160 | 20 | 0 | 3 |
| 1098 | 9412101 | 406 | 1518 | 48 | 3 | 3 |
| 1099 | 9412102 | 223 | 777 | 15 | 6 | 3 |
| 1100 | 9412103 | 229 | 725 | 22 | 2 | 5 |
| 1101 | 9412104 | 235 | 902 | 19 | 1 | 3 |
| 1102 | 9412105 | 247 | 1067 | 20 | 2 | 3 |
| 1103 | 9412106 | 309 | 1367 | 43 | 2 | 5 |
| 1104 | 9412107 | 279 | 1223 | 42 | 2 | 4 |
| 1105 | 9412108 | 261 | 965 | 26 | 1 | 5 |
| 1106 | 9412109 | 290 | 1196 | 31 | 4 | 3 |
| 1107 | 9412110 | 269 | 1272 | 29 | 5 | 3 |
| 1108 | 9412111 | 217 | 724 | 24 | 2 | 3 |
| 1109 | 9412112 | 192 | 825 | 24 | 3 | 4 |
| 1110 | 9412113 | 258 | 886 | 30 | 0 | 4 |
| 1111 | 9412114 | 252 | 1143 | 20 | 3 | 3 |
| 1112 | 9412115 | 243 | 1026 | 25 | 2 | 4 |
| 1113 | 9412116 | 207 | 834 | 21 | 1 | 3 |
| 1114 | 9412117 | 192 | 1010 | 23 | 0 | 1 |
| 1115 | 9412118 | 213 | 898 | 18 | 4 | 2 |
| 1116 | 9412119 | 232 | 1203 | 29 | 8 | 2 |
| 1117 | 9412120 | 228 | 1050 | 27 | 2 | 3 |
| 1118 | 9412121 | 216 | 1063 | 14 | 7 | 1 |
| 1119 | 9412122 | 208 | 738 | 13 | 1 | 1 |
| 1120 | 9412123 | 224 | 969 | 15 | 6 | 0 |
| 1121 | 9412124 | 265 | 1121 | 24 | 5 | 3 |
| 1122 | 9412125 | 233 | 1123 | 19 | 4 | 3 |
| 1123 | 9412126 | 247 | 985 | 17 | 5 | 1 |
| 1124 | 9412127 | 241 | 1346 | 24 | 3 | 3 |
| 1125 | 9412128 | 205 | 1037 | 21 | 2 | 4 |
| 1126 | 9412129 | 213 | 920 | 6 | 3 | 2 |
| 1127 | 9412130 | 287 | 1342 | 37 | 5 | 3 |
| 1128 | 9412131 | 239 | 1211 | 22 | 9 | 2 |
| 1129 | 9412132 | 311 | 1093 | 34 | 4 | 4 |
| 1130 | 9412133 | 204 | 999 | 22 | 4 | 2 |
| 1131 | 9412134 | 209 | 894 | 26 | 6 | 2 |
| 1132 | 9412135 | 254 | 1311 | 26 | 2 | 3 |
| 1133 | 9412136 | 232 | 955 | 21 | 2 | 3 |
| 1134 | 9412137 | 258 | 1233 | 31 | 4 | 4 |
| 1135 | 9412138 | 228 | 955 | 20 | 2 | 3 |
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
| 1160 | 9412163 | 201 | 695 | 16 | 4 | 2 |
| 1161 | 9412164 | 238 | 923 | 28 | 3 | 4 |
| 1162 | 9412165 | 215 | 963 | 16 | 2 | 5 |
| 1163 | 9412166 | 223 | 832 | 13 | 8 | 4 |
| 1164 | 9412167 | 195 | 760 | 23 | 1 | 3 |
| 1165 | 9412168 | 251 | 1320 | 34 | 2 | 3 |
| 1166 | 9412169 | 220 | 885 | 17 | 3 | 3 |
| 1167 | 9412170 | 230 | 719 | 15 | 1 | 3 |
| 1168 | 9412171 | 281 | 1103 | 35 | 1 | 4 |
| 1169 | 9412172 | 285 | 960 | 28 | 3 | 6 |
| 1170 | 9412173 | 231 | 843 | 16 | 1 | 3 |
| 1171 | 9412174 | 303 | 1354 | 32 | 3 | 4 |
| 1172 | 9412175 | 204 | 817 | 19 | 0 | 2 |
| 1173 | 9412176 | 259 | 1243 | 29 | 5 | 3 |
| 1174 | 9412177 | 261 | 1199 | 41 | 4 | 3 |
| 1175 | 9412178 | 167 | 688 | 12 | 1 | 3 |
| 1176 | 9412179 | 210 | 994 | 15 | 4 | 3 |
| 1177 | 9412180 | 368 | 1358 | 21 | 3 | 5 |
| 1178 | 9412181 | 269 | 1081 | 27 | 4 | 3 |
| 1179 | 9412182 | 287 | 994 | 35 | 6 | 6 |
| 1180 | 9412183 | 285 | 1107 | 27 | 0 | 4 |
| 1181 | 9412184 | 239 | 836 | 17 | 3 | 5 |
| 1182 | 9412185 | 257 | 933 | 21 | 0 | 3 |
| 1183 | 9412186 | 221 | 986 | 18 | 2 | 1 |
| 1184 | 9412187 | 239 | 893 | 24 | 5 | 4 |
| 1185 | 9412188 | 157 | 650 | 11 | 6 | 2 |
| 1186 | 9412189 | 355 | 1300 | 29 | 2 | 3 |
| 1187 | 9412190 | 297 | 1106 | 27 | 0 | 4 |
| 1188 | 9412191 | 361 | 1233 | 41 | 3 | 6 |
| 1189 | 9412192 | 344 | 1174 | 42 | 2 | 5 |
| 1190 | 9412193 | 500 | 1550 | 35 | 5 | 6 |
| 1191 | 9412194 | 311 | 1272 | 46 | 2 | 5 |
| 1192 | 9412195 | 216 | 796 | 27 | 1 | 4 |
| 1193 | 9412196 | 301 | 953 | 35 | 4 | 4 |
| 1194 | 9412197 | 454 | 1583 | 44 | 0 | 5 |
| 1195 | 9412198 | 277 | 1227 | 32 | 3 | 4 |
| 1196 | 9412199 | 282 | 1119 | 28 | 0 | 4 |
| 1197 | 9412200 | 185 | 791 | 17 | 1 | 3 |
| 1198 | 9412201 | 183 | 857 | 22 | 3 | 1 |
| 1199 | 9412202 | 257 | 1056 | 32 | 2 | 1 |
| 1200 | 9412203 | 383 | 1677 | 45 | 4 | 3 |
| 1201 | 9412204 | 500 | 1572 | 53 | 5 | 6 |
| 1202 | 9412205 | 220 | 1079 | 23 | 4 | 4 |
| 1203 | 9412206 | 280 | 1223 | 32 | 4 | 3 |
| 1204 | 9412207 | 324 | 1434 | 25 | 1 | 1 |
| 1205 | 9412208 | 209 | 999 | 20 | 2 | 0 |
| 1206 | 9412209 | 252 | 1331 | 25 | 7 | 2 |
| 1207 | 9412210 | 224 | 922 | 42 | 3 | 3 |
| 1208 | 9412211 | 243 | 1231 | 25 | 5 | 2 |
| 1209 | 9412212 | 275 | 1407 | 30 | 13 | 4 |
| 1210 | 9412213 | 318 | 1539 | 37 | 3 | 4 |
| 1211 | 9412214 | 272 | 1224 | 37 | 6 | 4 |
| 1212 | 9412215 | 209 | 852 | 20 | 8 | 0 |
| 1213 | 9412216 | 238 | 1188 | 20 | 3 | 4 |
| 1214 | 9412217 | 325 | 1500 | 46 | 6 | 2 |
| 1215 | 9412218 | 236 | 1187 | 21 | 4 | 4 |
| 1216 | 9412219 | 252 | 938 | 14 | 4 | 3 |
| 1217 | 9412220 | 387 | 1631 | 48 | 4 | 5 |
| 1218 | 9412221 | 237 | 1070 | 14 | 4 | 4 |
| 1219 | 9412222 | 160 | 651 | 14 | 5 | 2 |
| 1220 | 9412223 | 207 | 999 | 25 | 2 | 2 |
| 1221 | 9412224 | 206 | 730 | 10 | 1 | 3 |
| 1222 | 9412225 | 293 | 1074 | 29 | 3 | 4 |
| 1223 | 9412226 | 283 | 1023 | 27 | 0 | 3 |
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
| 1248 | 9412251 | 285 | 1087 | 31 | 8 | 5 |
| 1249 | 9412252 | 242 | 1116 | 23 | 7 | 4 |
| 1250 | 9412253 | 232 | 1048 | 26 | 2 | 4 |
| 1251 | 9412254 | 251 | 894 | 26 | 3 | 3 |
| 1252 | 9412255 | 291 | 1256 | 26 | 3 | 4 |
| 1253 | 9412256 | 213 | 898 | 22 | 7 | 5 |
| 1254 | 9412257 | 194 | 759 | 22 | 4 | 3 |
| 1255 | 9412258 | 248 | 1170 | 28 | 16 | 2 |
| 1256 | 9412259 | 252 | 877 | 33 | 0 | 5 |
| 1257 | 9412260 | 266 | 1083 | 13 | 2 | 5 |
| 1258 | 9412261 | 195 | 782 | 14 | 2 | 4 |
| 1259 | 9412262 | 333 | 1274 | 31 | 4 | 3 |
| 1260 | 9412263 | 271 | 1069 | 30 | 2 | 3 |
| 1261 | 9412264 | 326 | 1492 | 29 | 0 | 4 |
| 1262 | 9412265 | 323 | 1227 | 21 | 1 | 4 |
| 1263 | 9412266 | 291 | 983 | 32 | 0 | 5 |
| 1264 | 9412267 | 292 | 1018 | 25 | 0 | 4 |
| 1265 | 9412268 | 209 | 665 | 14 | 2 | 2 |
| 1266 | 9412269 | 201 | 749 | 18 | 1 | 4 |
| 1267 | 9412270 | 274 | 1174 | 31 | 2 | 5 |
| 1268 | 9412271 | 224 | 655 | 18 | 4 | 3 |
| 1269 | 9412272 | 257 | 1128 | 36 | 3 | 4 |
| 1270 | 9412273 | 272 | 1138 | 34 | 3 | 5 |
| 1271 | 9412274 | 274 | 933 | 16 | 4 | 6 |
| 1272 | 9412275 | 310 | 1320 | 46 | 5 | 3 |
| 1273 | 9412276 | 243 | 1207 | 32 | 1 | 4 |
| 1274 | 9412277 | 301 | 1359 | 38 | 2 | 3 |
| 1275 | 9412278 | 232 | 867 | 19 | 1 | 2 |
| 1276 | 9412279 | 285 | 1180 | 31 | 6 | 3 |
| 1277 | 9412280 | 200 | 714 | 22 | 0 | 3 |
| 1278 | 9412281 | 353 | 1532 | 34 | 3 | 4 |
| 1279 | 9412282 | 398 | 1754 | 50 | 3 | 3 |
| 1280 | 9412283 | 193 | 561 | 13 | 4 | 2 |
| 1281 | 9412284 | 219 | 918 | 18 | 5 | 2 |
| 1282 | 9412285 | 345 | 1439 | 30 | 4 | 4 |
| 1283 | 9412286 | 275 | 1363 | 29 | 1 | 2 |
| 1284 | 9412287 | 273 | 691 | 17 | 4 | 2 |
| 1285 | 9412288 | 222 | 966 | 20 | 1 | 3 |
| 1286 | 9412289 | 290 | 1286 | 35 | 5 | 5 |
| 1287 | 9412290 | 250 | 763 | 23 | 5 | 4 |
| 1288 | 9412291 | 288 | 1324 | 42 | 1 | 3 |
| 1289 | 9412292 | 210 | 958 | 23 | 6 | 2 |
| 1290 | 9412293 | 289 | 1509 | 36 | 1 | 3 |
| 1291 | 9412294 | 218 | 891 | 27 | 1 | 3 |
| 1292 | 9412295 | 236 | 1025 | 34 | 0 | 2 |
| 1293 | 9412296 | 229 | 1042 | 32 | 5 | 5 |
| 1294 | 9412297 | 193 | 839 | 12 | 2 | 2 |
| 1295 | 9412298 | 247 | 1087 | 31 | 3 | 4 |
| 1296 | 9412299 | 238 | 1048 | 30 | 5 | 2 |
| 1297 | 9412300 | 219 | 953 | 17 | 4 | 2 |
| 1298 | 9412301 | 349 | 1529 | 40 | 10 | 5 |
| 1299 | 9412302 | 224 | 1078 | 25 | 4 | 2 |
| 1300 | 9412303 | 244 | 1112 | 33 | 2 | 2 |
| 1301 | 9412304 | 222 | 1161 | 22 | 0 | 2 |
| 1302 | 9412305 | 225 | 1119 | 18 | 0 | 3 |
| 1303 | 9412306 | 352 | 1524 | 43 | 4 | 4 |
| 1304 | 9412307 | 239 | 1062 | 19 | 3 | 3 |
| 1305 | 9412308 | 259 | 1020 | 27 | 1 | 2 |
| 1306 | 9412309 | 231 | 957 | 16 | 6 | 4 |
| 1307 | 9412310 | 315 | 1592 | 46 | 5 | 4 |
| 1308 | 9412311 | 208 | 793 | 16 | 5 | 2 |
| 1309 | 9412312 | 196 | 805 | 16 | 4 | 2 |
| 1310 | 9412313 | 233 | 962 | 19 | 3 | 3 |
| 1311 | 9412314 | 244 | 1141 | 19 | 3 | 4 |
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
| 1336 | 9412339 | 293 | 1273 | 38 | 1 | 3 |
| 1337 | 9412340 | 204 | 738 | 18 | 4 | 4 |
| 1338 | 9412341 | 234 | 914 | 17 | 1 | 3 |
| 1339 | 9412342 | 218 | 867 | 30 | 7 | 3 |
| 1340 | 9412343 | 274 | 1115 | 28 | 3 | 4 |
| 1341 | 9412344 | 252 | 1273 | 23 | 7 | 3 |
| 1342 | 9412345 | 201 | 731 | 24 | 6 | 3 |
| 1343 | 9412346 | 292 | 1169 | 35 | 2 | 4 |
| 1344 | 9412347 | 207 | 728 | 24 | 5 | 4 |
| 1345 | 9412348 | 183 | 767 | 18 | 0 | 2 |
| 1346 | 9412349 | 176 | 639 | 8 | 1 | 1 |
| 1347 | 9412350 | 245 | 928 | 26 | 2 | 4 |
| 1348 | 9412351 | 258 | 1005 | 17 | 1 | 6 |
| 1349 | 9412352 | 206 | 720 | 14 | 1 | 3 |
| 1350 | 9412353 | 302 | 1065 | 29 | 5 | 3 |
| 1351 | 9412354 | 186 | 793 | 8 | 2 | 3 |
| 1352 | 9412355 | 246 | 997 | 25 | 0 | 3 |
| 1353 | 9412356 | 308 | 1197 | 20 | 3 | 5 |
| 1354 | 9412357 | 215 | 934 | 18 | 0 | 1 |
| 1355 | 9412358 | 261 | 1074 | 29 | 0 | 3 |
| 1356 | 9412359 | 278 | 823 | 26 | 4 | 5 |
| 1357 | 9412360 | 290 | 850 | 27 | 2 | 5 |
| 1358 | 9412361 | 303 | 1164 | 27 | 5 | 5 |
| 1359 | 9412362 | 223 | 979 | 18 | 1 | 5 |
| 1360 | 9412363 | 172 | 621 | 15 | 1 | 1 |
| 1361 | 9412364 | 281 | 868 | 24 | 1 | 5 |
| 1362 | 9412365 | 322 | 1261 | 36 | 4 | 4 |
| 1363 | 9412366 | 282 | 1171 | 24 | 2 | 3 |
| 1364 | 9412367 | 243 | 932 | 16 | 4 | 3 |
| 1365 | 9412368 | 340 | 1621 | 50 | 5 | 5 |
| 1366 | 9412369 | 248 | 916 | 20 | 1 | 2 |
| 1367 | 9412370 | 318 | 987 | 32 | 1 | 5 |
| 1368 | 9412371 | 195 | 812 | 17 | 2 | 2 |
| 1369 | 9412372 | 293 | 1249 | 31 | 0 | 3 |
| 1370 | 9412373 | 206 | 921 | 27 | 2 | 2 |
| 1371 | 9412374 | 248 | 1039 | 24 | 4 | 3 |
| 1372 | 9412375 | 266 | 994 | 22 | 4 | 4 |
| 1373 | 9412376 | 229 | 1031 | 34 | 3 | 2 |
| 1374 | 9412377 | 258 | 1211 | 21 | 2 | 1 |
| 1375 | 9412378 | 182 | 669 | 20 | 2 | 2 |
| 1376 | 9412379 | 239 | 1244 | 37 | 2 | 3 |
| 1377 | 9412380 | 192 | 1012 | 18 | 3 | 1 |
| 1378 | 9412381 | 364 | 1679 | 59 | 5 | 4 |
| 1379 | 9412382 | 250 | 1096 | 31 | 3 | 3 |
| 1380 | 9412383 | 336 | 1387 | 51 | 4 | 1 |
| 1381 | 9412384 | 263 | 1221 | 39 | 3 | 3 |
| 1382 | 9412385 | 274 | 1238 | 36 | 5 | 2 |
| 1383 | 9412386 | 189 | 860 | 23 | 7 | 1 |
| 1384 | 9412387 | 245 | 944 | 23 | 4 | 2 |
| 1385 | 9412388 | 267 | 1471 | 17 | 3 | 3 |
| 1386 | 9412389 | 361 | 1658 | 46 | 5 | 4 |
| 1387 | 9412390 | 335 | 1637 | 38 | 9 | 3 |
| 1388 | 9412391 | 249 | 1186 | 19 | 8 | 3 |
| 1389 | 9412392 | 277 | 1408 | 33 | 3 | 5 |
| 1390 | 9412393 | 232 | 1259 | 18 | 3 | 1 |
| 1391 | 9412394 | 243 | 1257 | 24 | 2 | 3 |
| 1392 | 9412395 | 173 | 665 | 14 | 1 | 3 |
| 1393 | 9412396 | 227 | 999 | 34 | 4 | 2 |
| 1394 | 9412397 | 209 | 824 | 20 | 1 | 3 |
| 1395 | 9412398 | 172 | 909 | 13 | 2 | 1 |
| 1396 | 9412399 | 265 | 1109 | 21 | 2 | 5 |
| 1397 | 9412400 | 304 | 1267 | 45 | 3 | 5 |
| 1398 | 9412401 | 265 | 1215 | 30 | 7 | 3 |
| 1399 | 9412402 | 199 | 898 | 19 | 2 | 3 |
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
| 1424 | 9412427 | 282 | 1179 | 32 | 6 | 4 |
| 1425 | 9412428 | 242 | 956 | 21 | 7 | 4 |
| 1426 | 9412429 | 205 | 524 | 15 | 2 | 3 |
| 1427 | 9412430 | 251 | 1023 | 30 | 6 | 3 |
| 1428 | 9412431 | 287 | 1252 | 31 | 0 | 3 |
| 1429 | 9412432 | 251 | 1100 | 29 | 2 | 3 |
| 1430 | 9412433 | 365 | 1277 | 36 | 0 | 4 |
| 1431 | 9412434 | 205 | 824 | 13 | 8 | 3 |
| 1432 | 9412435 | 303 | 1479 | 22 | 7 | 5 |
| 1433 | 9412436 | 308 | 1334 | 23 | 2 | 3 |
| 1434 | 9412437 | 219 | 958 | 19 | 3 | 1 |
| 1435 | 9412438 | 221 | 819 | 15 | 4 | 4 |
| 1436 | 9412439 | 263 | 937 | 27 | 0 | 4 |
| 1437 | 9412440 | 277 | 1170 | 28 | 6 | 1 |
| 1438 | 9412441 | 252 | 840 | 20 | 1 | 5 |
| 1439 | 9412442 | 277 | 1083 | 17 | 1 | 4 |
| 1440 | 9412443 | 283 | 884 | 36 | 2 | 6 |
| 1441 | 9412444 | 248 | 961 | 22 | 4 | 5 |
| 1442 | 9412445 | 288 | 1038 | 16 | 1 | 3 |
| 1443 | 9412446 | 235 | 991 | 36 | 2 | 5 |
| 1444 | 9412447 | 290 | 1301 | 35 | 5 | 2 |
| 1445 | 9412448 | 299 | 1437 | 40 | 3 | 4 |
| 1446 | 9412449 | 253 | 1203 | 30 | 1 | 3 |
| 1447 | 9412450 | 456 | 1717 | 42 | 1 | 5 |
| 1448 | 9412451 | 303 | 1247 | 29 | 5 | 5 |
| 1449 | 9412452 | 235 | 851 | 29 | 2 | 4 |
| 1450 | 9412453 | 227 | 996 | 28 | 1 | 3 |
| 1451 | 9412454 | 484 | 1674 | 50 | 6 | 4 |
| 1452 | 9412455 | 272 | 1083 | 35 | 3 | 3 |
| 1453 | 9412456 | 210 | 778 | 22 | 1 | 2 |
| 1454 | 9412457 | 180 | 555 | 20 | 1 | 4 |
| 1455 | 9412458 | 201 | 927 | 20 | 0 | 2 |
| 1456 | 9412459 | 318 | 1306 | 31 | 2 | 4 |
| 1457 | 9412460 | 193 | 775 | 15 | 2 | 2 |
| 1458 | 9412461 | 217 | 812 | 19 | 1 | 4 |
| 1459 | 9412462 | 198 | 759 | 24 | 3 | 3 |
| 1460 | 9412463 | 259 | 1016 | 30 | 3 | 4 |
| 1461 | 9412464 | 343 | 1335 | 49 | 1 | 5 |
| 1462 | 9412465 | 233 | 844 | 23 | 0 | 3 |
| 1463 | 9412466 | 302 | 1312 | 39 | 5 | 3 |
| 1464 | 9412467 | 392 | 1891 | 62 | 3 | 5 |
| 1465 | 9412468 | 358 | 1551 | 39 | 6 | 4 |
| 1466 | 9412469 | 196 | 699 | 11 | 6 | 2 |
| 1467 | 9412470 | 189 | 767 | 18 | 3 | 2 |
| 1468 | 9412471 | 244 | 1136 | 23 | 2 | 1 |
| 1469 | 9412472 | 216 | 988 | 32 | 3 | 2 |
| 1470 | 9412473 | 224 | 951 | 32 | 0 | 4 |
| 1471 | 9412474 | 289 | 1242 | 34 | 1 | 3 |
| 1472 | 9412475 | 214 | 696 | 24 | 1 | 2 |
| 1473 | 9412476 | 227 | 1203 | 29 | 6 | 3 |
| 1474 | 9412477 | 224 | 979 | 32 | 2 | 2 |
| 1475 | 9412478 | 214 | 937 | 15 | 6 | 2 |
| 1476 | 9412479 | 256 | 1295 | 14 | 9 | 5 |
| 1477 | 9412480 | 291 | 1715 | 32 | 2 | 4 |
| 1478 | 9412481 | 217 | 926 | 19 | 4 | 5 |
| 1479 | 9412482 | 237 | 939 | 20 | 2 | 3 |
| 1480 | 9412483 | 244 | 1284 | 26 | 5 | 4 |
| 1481 | 9412484 | 314 | 1464 | 35 | 6 | 3 |
| 1482 | 9412485 | 278 | 1532 | 43 | 0 | 3 |
| 1483 | 9412486 | 337 | 1605 | 35 | 3 | 2 |
| 1484 | 9412487 | 254 | 1233 | 38 | 5 | 3 |
| 1485 | 9412488 | 268 | 1168 | 15 | 6 | 1 |
| 1486 | 9412489 | 290 | 1409 | 34 | 3 | 5 |
| 1487 | 9412490 | 232 | 1047 | 29 | 3 | 2 |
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
| 1512 | 9412515 | 184 | 812 | 14 | 2 | 2 |
| 1513 | 9412516 | 249 | 1027 | 31 | 1 | 5 |
| 1514 | 9412517 | 219 | 821 | 26 | 1 | 4 |
| 1515 | 9412518 | 231 | 691 | 14 | 7 | 1 |
| 1516 | 9412519 | 309 | 1293 | 38 | 7 | 4 |
| 1517 | 9412520 | 219 | 925 | 20 | 3 | 2 |
| 1518 | 9412521 | 262 | 1120 | 16 | 8 | 2 |
| 1519 | 9412522 | 184 | 956 | 21 | 3 | 4 |
| 1520 | 9412523 | 280 | 1040 | 26 | 4 | 4 |
| 1521 | 9412524 | 215 | 878 | 20 | 4 | 3 |
| 1522 | 9412525 | 246 | 808 | 21 | 1 | 2 |
| 1523 | 9412526 | 206 | 920 | 20 | 5 | 2 |
| 1524 | 9412527 | 226 | 1049 | 13 | 2 | 4 |
| 1525 | 9412528 | 364 | 1507 | 42 | 1 | 4 |
| 1526 | 9412529 | 214 | 844 | 18 | 0 | 3 |
| 1527 | 9412530 | 248 | 1071 | 30 | 3 | 5 |
| 1528 | 9412531 | 336 | 1557 | 27 | 4 | 3 |
| 1529 | 9412532 | 242 | 985 | 22 | 1 | 3 |
| 1530 | 9412533 | 238 | 853 | 27 | 6 | 4 |
| 1531 | 9412534 | 297 | 1076 | 31 | 2 | 3 |
| 1532 | 9412535 | 248 | 945 | 16 | 2 | 3 |
| 1533 | 9412536 | 239 | 974 | 18 | 5 | 2 |
| 1534 | 9412537 | 302 | 1232 | 36 | 0 | 4 |
| 1535 | 9412538 | 243 | 1137 | 20 | 2 | 3 |
| 1536 | 9412539 | 262 | 1125 | 28 | 2 | 4 |
| 1537 | 9412540 | 255 | 862 | 22 | 4 | 2 |
| 1538 | 9412541 | 271 | 937 | 26 | 0 | 4 |
| 1539 | 9412542 | 274 | 1211 | 32 | 4 | 5 |
| 1540 | 9412543 | 234 | 915 | 27 | 0 | 3 |
| 1541 | 9412544 | 291 | 1144 | 30 | 1 | 3 |
| 1542 | 9412545 | 224 | 1065 | 24 | 2 | 2 |
| 1543 | 9412546 | 299 | 1304 | 35 | 2 | 4 |
| 1544 | 9412547 | 305 | 1152 | 45 | 3 | 6 |
| 1545 | 9412548 | 296 | 1188 | 22 | 2 | 4 |
| 1546 | 9412549 | 241 | 810 | 28 | 2 | 5 |
| 1547 | 9412550 | 336 | 892 | 31 | 0 | 5 |
| 1548 | 9412551 | 272 | 1106 | 41 | 2 | 5 |
| 1549 | 9412552 | 271 | 1235 | 30 | 4 | 3 |
| 1550 | 9412553 | 260 | 737 | 27 | 0 | 2 |
| 1551 | 9412554 | 212 | 859 | 15 | 1 | 2 |
| 1552 | 9412555 | 228 | 910 | 24 | 6 | 5 |
| 1553 | 9412556 | 229 | 1120 | 37 | 2 | 3 |
| 1554 | 9412557 | 214 | 925 | 19 | 5 | 2 |
| 1555 | 9412558 | 217 | 1025 | 16 | 2 | 2 |
| 1556 | 9412559 | 234 | 1115 | 33 | 2 | 4 |
| 1557 | 9412560 | 228 | 1022 | 27 | 9 | 3 |
| 1558 | 9412561 | 196 | 952 | 29 | 2 | 2 |
| 1559 | 9412562 | 271 | 1110 | 31 | 2 | 5 |
| 1560 | 9412563 | 220 | 836 | 22 | 4 | 3 |
| 1561 | 9412564 | 293 | 1013 | 25 | 9 | 2 |
| 1562 | 9412565 | 225 | 971 | 25 | 3 | 3 |
| 1563 | 9412566 | 223 | 1071 | 22 | 2 | 2 |
| 1564 | 9412567 | 307 | 1400 | 38 | 7 | 6 |
| 1565 | 9412568 | 257 | 1283 | 28 | 9 | 2 |
| 1566 | 9412569 | 204 | 913 | 13 | 5 | 2 |
| 1567 | 9412570 | 192 | 821 | 20 | 3 | 3 |
| 1568 | 9412571 | 230 | 1081 | 20 | 1 | 4 |
| 1569 | 9412572 | 225 | 1156 | 17 | 4 | 3 |
| 1570 | 9412573 | 225 | 614 | 15 | 1 | 3 |
| 1571 | 9412574 | 219 | 965 | 24 | 4 | 2 |
| 1572 | 9412575 | 256 | 1159 | 27 | 7 | 3 |
| 1573 | 9412576 | 193 | 810 | 16 | 1 | 3 |
| 1574 | 9412577 | 303 | 1183 | 25 | 6 | 4 |
| 1575 | 9412578 | 275 | 1295 | 31 | 5 | 3 |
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
| 1600 | 9412603 | 188 | 717 | 19 | 3 | 3 |
| 1601 | 9412604 | 196 | 835 | 16 | 3 | 2 |
| 1602 | 9412605 | 282 | 1168 | 36 | 11 | 4 |
| 1603 | 9412606 | 235 | 1151 | 29 | 3 | 2 |
| 1604 | 9412607 | 314 | 1304 | 27 | 6 | 6 |
| 1605 | 9412608 | 240 | 1086 | 15 | 2 | 3 |
| 1606 | 9412609 | 221 | 997 | 30 | 4 | 4 |
| 1607 | 9412610 | 238 | 922 | 19 | 4 | 2 |
| 1608 | 9412611 | 275 | 1408 | 32 | 4 | 2 |
| 1609 | 9412612 | 296 | 1305 | 25 | 3 | 4 |
| 1610 | 9412613 | 235 | 989 | 22 | 1 | 3 |
| 1611 | 9412614 | 323 | 1416 | 27 | 5 | 4 |
| 1612 | 9412615 | 186 | 721 | 16 | 3 | 2 |
| 1613 | 9412616 | 272 | 913 | 22 | 5 | 4 |
| 1614 | 9412617 | 210 | 768 | 22 | 4 | 2 |
| 1615 | 9412618 | 177 | 661 | 14 | 2 | 3 |
| 1616 | 9412619 | 240 | 766 | 24 | 5 | 4 |
| 1617 | 9412620 | 260 | 975 | 14 | 4 | 3 |
| 1618 | 9412621 | 284 | 1093 | 29 | 5 | 3 |
| 1619 | 9412622 | 334 | 1127 | 35 | 3 | 4 |
| 1620 | 9412623 | 243 | 1062 | 32 | 0 | 4 |
| 1621 | 9412624 | 277 | 1216 | 17 | 0 | 4 |
| 1622 | 9412625 | 277 | 1347 | 29 | 5 | 1 |
| 1623 | 9412626 | 338 | 1654 | 27 | 5 | 3 |
| 1624 | 9412627 | 222 | 1053 | 27 | 5 | 3 |
| 1625 | 9412628 | 215 | 843 | 18 | 4 | 3 |
| 1626 | 9412629 | 204 | 634 | 15 | 4 | 4 |
| 1627 | 9412630 | 236 | 749 | 17 | 1 | 4 |
| 1628 | 9412631 | 259 | 1146 | 29 | 5 | 4 |
| 1629 | 9412632 | 213 | 910 | 31 | 2 | 2 |
| 1630 | 9412633 | 270 | 1142 | 23 | 4 | 4 |
| 1631 | 9412634 | 173 | 700 | 11 | 3 | 3 |
| 1632 | 9412635 | 181 | 729 | 19 | 0 | 3 |
| 1633 | 9412636 | 266 | 1054 | 32 | 0 | 5 |
| 1634 | 9412637 | 222 | 1208 | 30 | 0 | 3 |
| 1635 | 9412638 | 220 | 799 | 24 | 0 | 4 |
| 1636 | 9412639 | 198 | 1011 | 21 | 3 | 1 |
| 1637 | 9412640 | 326 | 1387 | 34 | 2 | 3 |
| 1638 | 9412641 | 252 | 907 | 18 | 1 | 3 |
| 1639 | 9412642 | 271 | 1120 | 37 | 4 | 3 |
| 1640 | 9412643 | 330 | 1411 | 43 | 0 | 3 |
| 1641 | 9412644 | 190 | 875 | 18 | 1 | 2 |
| 1642 | 9412645 | 183 | 841 | 16 | 1 | 2 |
| 1643 | 9412646 | 234 | 827 | 19 | 4 | 5 |
| 1644 | 9412647 | 278 | 1211 | 32 | 0 | 3 |
| 1645 | 9412648 | 198 | 1067 | 25 | 3 | 3 |
| 1646 | 9412649 | 277 | 1069 | 36 | 9 | 3 |
| 1647 | 9412650 | 203 | 1000 | 37 | 2 | 4 |
| 1648 | 9412651 | 183 | 666 | 18 | 5 | 3 |
| 1649 | 9412652 | 262 | 1260 | 21 | 9 | 3 |
| 1650 | 9412653 | 270 | 1204 | 41 | 3 | 3 |
| 1651 | 9412654 | 266 | 1105 | 22 | 1 | 3 |
| 1652 | 9412655 | 233 | 1156 | 26 | 4 | 2 |
| 1653 | 9412656 | 190 | 857 | 15 | 3 | 2 |
| 1654 | 9412657 | 304 | 1276 | 21 | 1 | 2 |
| 1655 | 9412658 | 233 | 1069 | 16 | 1 | 1 |
| 1656 | 9412659 | 195 | 880 | 4 | 2 | 1 |
| 1657 | 9412660 | 299 | 1585 | 14 | 5 | 1 |
| 1658 | 9412661 | 238 | 954 | 25 | 2 | 4 |
| 1659 | 9412662 | 206 | 1093 | 18 | 0 | 4 |
| 1660 | 9412663 | 264 | 1214 | 26 | 2 | 1 |
| 1661 | 9412664 | 313 | 1329 | 42 | 3 | 1 |
| 1662 | 9412665 | 176 | 835 | 23 | 5 | 2 |
| 1663 | 9412666 | 207 | 791 | 18 | 3 | 1 |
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
| 1688 | 9412691 | 230 | 1071 | 22 | 4 | 2 |
| 1689 | 9412692 | 291 | 1458 | 40 | 2 | 2 |
| 1690 | 9412693 | 280 | 1139 | 29 | 2 | 3 |
| 1691 | 9412694 | 210 | 1016 | 23 | 3 | 1 |
| 1692 | 9412695 | 296 | 1264 | 28 | 13 | 3 |
| 1693 | 9412696 | 273 | 1213 | 25 | 1 | 4 |
| 1694 | 9412697 | 268 | 1106 | 24 | 5 | 5 |
| 1695 | 9412698 | 177 | 814 | 21 | 3 | 2 |
| 1696 | 9412699 | 240 | 1006 | 34 | 0 | 3 |
| 1697 | 9412700 | 212 | 888 | 27 | 5 | 5 |
| 1698 | 9412701 | 231 | 1170 | 27 | 1 | 3 |
| 1699 | 9412702 | 246 | 848 | 11 | 2 | 5 |
| 1700 | 9412703 | 280 | 986 | 20 | 4 | 2 |
| 1701 | 9412704 | 311 | 1290 | 19 | 5 | 5 |
| 1702 | 9412705 | 228 | 1092 | 27 | 2 | 3 |
| 1703 | 9412706 | 250 | 858 | 23 | 5 | 4 |
| 1704 | 9412707 | 231 | 757 | 27 | 4 | 6 |
| 1705 | 9412708 | 396 | 1472 | 41 | 4 | 5 |
| 1706 | 9412709 | 434 | 1861 | 41 | 0 | 5 |
| 1707 | 9412710 | 240 | 793 | 23 | 1 | 4 |
| 1708 | 9412711 | 278 | 1106 | 33 | 3 | 3 |
| 1709 | 9412712 | 289 | 1175 | 19 | 8 | 6 |
| 1710 | 9412713 | 363 | 1802 | 30 | 0 | 5 |
| 1711 | 9412714 | 344 | 1356 | 25 | 1 | 2 |
| 1712 | 9412715 | 254 | 870 | 18 | 1 | 2 |
| 1713 | 9412716 | 235 | 841 | 19 | 1 | 4 |
| 1714 | 9412717 | 252 | 1067 | 23 | 1 | 2 |
| 1715 | 9412718 | 202 | 800 | 18 | 2 | 5 |
| 1716 | 9412719 | 249 | 1129 | 32 | 4 | 2 |
| 1717 | 9412720 | 201 | 951 | 26 | 1 | 2 |
| 1718 | 9412721 | 260 | 962 | 32 | 2 | 2 |
| 1719 | 9412722 | 297 | 1083 | 35 | 4 | 4 |
| 1720 | 9412723 | 254 | 1181 | 21 | 3 | 1 |
| 1721 | 9412724 | 324 | 1187 | 35 | 3 | 5 |
| 1722 | 9412725 | 243 | 855 | 25 | 1 | 5 |
| 1723 | 9412726 | 235 | 905 | 26 | 0 | 4 |
| 1724 | 9412727 | 228 | 854 | 17 | 1 | 2 |
| 1725 | 9412728 | 250 | 937 | 28 | 6 | 1 |
| 1726 | 9412729 | 265 | 1104 | 36 | 5 | 4 |
| 1727 | 9412730 | 248 | 952 | 19 | 0 | 3 |
| 1728 | 9412731 | 373 | 1647 | 42 | 8 | 3 |
| 1729 | 9412732 | 237 | 1235 | 36 | 6 | 2 |
| 1730 | 9412733 | 186 | 837 | 13 | 2 | 1 |
| 1731 | 9412734 | 281 | 1055 | 25 | 2 | 3 |
| 1732 | 9412735 | 337 | 1563 | 42 | 0 | 3 |
| 1733 | 9412736 | 238 | 1101 | 29 | 4 | 4 |
| 1734 | 9412737 | 313 | 1420 | 43 | 2 | 2 |
| 1735 | 9412738 | 225 | 950 | 42 | 6 | 3 |
| 1736 | 9412739 | 271 | 1321 | 14 | 2 | 5 |
| 1737 | 9412740 | 198 | 634 | 13 | 7 | 4 |
| 1738 | 9412741 | 221 | 1087 | 31 | 7 | 3 |
| 1739 | 9412742 | 292 | 1487 | 40 | 3 | 2 |
| 1740 | 9412743 | 199 | 913 | 19 | 4 | 2 |
| 1741 | 9412744 | 282 | 1325 | 25 | 2 | 2 |
| 1742 | 9412745 | 329 | 1445 | 36 | 4 | 3 |
| 1743 | 9412746 | 196 | 769 | 20 | 2 | 2 |
| 1744 | 9412747 | 271 | 1317 | 30 | 0 | 4 |
| 1745 | 9412748 | 204 | 1027 | 20 | 2 | 2 |
| 1746 | 9412749 | 196 | 929 | 26 | 6 | 3 |
| 1747 | 9412750 | 298 | 1266 | 34 | 2 | 5 |
| 1748 | 9412751 | 306 | 1300 | 37 | 7 | 3 |
| 1749 | 9412752 | 303 | 1182 | 34 | 2 | 4 |
| 1750 | 9412753 | 260 | 1287 | 29 | 4 | 3 |
| 1751 | 9412754 | 243 | 1058 | 13 | 4 | 6 |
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
| 1776 | 9412779 | 309 | 1291 | 22 | 3 | 3 |
| 1777 | 9412780 | 182 | 681 | 14 | 5 | 3 |
| 1778 | 9412781 | 255 | 994 | 35 | 0 | 4 |
| 1779 | 9412782 | 234 | 837 | 27 | 0 | 3 |
| 1780 | 9412783 | 261 | 922 | 28 | 5 | 4 |
| 1781 | 9412784 | 243 | 1130 | 32 | 1 | 4 |
| 1782 | 9412785 | 262 | 1037 | 27 | 6 | 3 |
| 1783 | 9412786 | 242 | 1131 | 15 | 9 | 4 |
| 1784 | 9412787 | 260 | 1257 | 31 | 0 | 4 |
| 1785 | 9412788 | 184 | 641 | 17 | 4 | 4 |
| 1786 | 9412789 | 296 | 1128 | 24 | 4 | 3 |
| 1787 | 9412790 | 301 | 1213 | 39 | 3 | 6 |
| 1788 | 9412791 | 317 | 1030 | 31 | 5 | 6 |
| 1789 | 9412792 | 208 | 877 | 28 | 3 | 4 |
| 1790 | 9412793 | 324 | 1247 | 21 | 3 | 5 |
| 1791 | 9412794 | 354 | 1392 | 41 | 2 | 4 |
| 1792 | 9412795 | 343 | 1186 | 39 | 2 | 5 |
| 1793 | 9412796 | 480 | 2096 | 23 | 1 | 4 |
| 1794 | 9412797 | 256 | 1077 | 32 | 2 | 3 |
| 1795 | 9412798 | 257 | 1144 | 23 | 0 | 4 |
| 1796 | 9412799 | 252 | 611 | 24 | 2 | 4 |
| 1797 | 9412800 | 409 | 1794 | 44 | 6 | 3 |
| 1798 | 9412801 | 322 | 1490 | 38 | 3 | 4 |
| 1799 | 9412802 | 264 | 871 | 28 | 2 | 3 |
| 1800 | 9412803 | 219 | 1080 | 20 | 5 | 2 |
| 1801 | 9412804 | 308 | 1019 | 25 | 3 | 4 |
| 1802 | 9412805 | 214 | 1116 | 30 | 3 | 3 |
| 1803 | 9412806 | 407 | 1225 | 33 | 0 | 2 |
| 1804 | 9412807 | 220 | 949 | 25 | 0 | 4 |
| 1805 | 9412808 | 232 | 1009 | 31 | 0 | 2 |
| 1806 | 9412809 | 475 | 1718 | 54 | 3 | 6 |
| 1807 | 9412810 | 218 | 1042 | 26 | 6 | 2 |
| 1808 | 9412811 | 264 | 1285 | 27 | 0 | 1 |
| 1809 | 9412812 | 240 | 996 | 25 | 4 | 3 |
| 1810 | 9412813 | 216 | 676 | 21 | 5 | 2 |
| 1811 | 9412814 | 291 | 928 | 41 | 2 | 6 |
| 1812 | 9412815 | 218 | 985 | 27 | 1 | 2 |
| 1813 | 9412816 | 194 | 731 | 13 | 0 | 2 |
| 1814 | 9412817 | 223 | 895 | 20 | 0 | 1 |
| 1815 | 9412818 | 241 | 976 | 21 | 7 | 4 |
| 1816 | 9412819 | 257 | 1212 | 43 | 5 | 4 |
| 1817 | 9412820 | 247 | 903 | 21 | 3 | 3 |
| 1818 | 9412821 | 359 | 1600 | 56 | 2 | 4 |
| 1819 | 9412822 | 213 | 1022 | 21 | 3 | 3 |
| 1820 | 9412823 | 221 | 1270 | 20 | 2 | 2 |
| 1821 | 9412824 | 239 | 1097 | 29 | 5 | 3 |
| 1822 | 9412825 | 259 | 1204 | 33 | 0 | 3 |
| 1823 | 9412826 | 215 | 930 | 28 | 5 | 3 |
| 1824 | 9412827 | 313 | 1340 | 27 | 3 | 2 |
| 1825 | 9412828 | 238 | 1096 | 21 | 2 | 4 |
| 1826 | 9412829 | 208 | 992 | 24 | 3 | 4 |
| 1827 | 9412830 | 246 | 1178 | 18 | 0 | 2 |
| 1828 | 9412831 | 252 | 1046 | 28 | 3 | 5 |
| 1829 | 9412832 | 244 | 1342 | 34 | 3 | 2 |
| 1830 | 9412833 | 175 | 655 | 9 | 3 | 2 |
| 1831 | 9412834 | 221 | 1138 | 29 | 3 | 4 |
| 1832 | 9412835 | 268 | 1406 | 28 | 5 | 4 |
| 1833 | 9412836 | 263 | 1243 | 29 | 1 | 3 |
| 1834 | 9412837 | 213 | 957 | 19 | 6 | 2 |
| 1835 | 9412838 | 287 | 886 | 35 | 6 | 3 |
| 1836 | 9412839 | 278 | 1013 | 30 | 14 | 4 |
| 1837 | 9412840 | 226 | 1055 | 20 | 2 | 2 |
| 1838 | 9412841 | 300 | 1461 | 38 | 3 | 3 |
| 1839 | 9412842 | 294 | 1325 | 45 | 2 | 3 |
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
| 1864 | 9412867 | 200 | 681 | 17 | 1 | 2 |
| 1865 | 9412868 | 189 | 901 | 14 | 5 | 1 |
| 1866 | 9412869 | 328 | 1464 | 32 | 4 | 3 |
| 1867 | 9412870 | 192 | 698 | 13 | 4 | 2 |
| 1868 | 9412871 | 189 | 748 | 19 | 1 | 2 |
| 1869 | 9412872 | 251 | 1254 | 18 | 1 | 3 |
| 1870 | 9412873 | 221 | 907 | 16 | 3 | 3 |
| 1871 | 9412874 | 287 | 1461 | 31 | 3 | 2 |
| 1872 | 9412875 | 242 | 924 | 13 | 2 | 6 |
| 1873 | 9412876 | 249 | 943 | 22 | 1 | 4 |
| 1874 | 9412877 | 278 | 1169 | 17 | 2 | 5 |
| 1875 | 9412878 | 246 | 820 | 20 | 4 | 4 |
| 1876 | 9412879 | 204 | 744 | 22 | 0 | 3 |
| 1877 | 9412880 | 203 | 974 | 17 | 2 | 4 |
| 1878 | 9412881 | 256 | 1094 | 24 | 1 | 4 |
| 1879 | 9412882 | 217 | 747 | 19 | 6 | 4 |
| 1880 | 9412883 | 263 | 929 | 14 | 3 | 3 |
| 1881 | 9412884 | 272 | 1012 | 15 | 4 | 5 |
| 1882 | 9412885 | 207 | 692 | 21 | 3 | 4 |
| 1883 | 9412886 | 261 | 1076 | 29 | 3 | 3 |
| 1884 | 9412887 | 296 | 1014 | 34 | 2 | 4 |
| 1885 | 9412888 | 264 | 981 | 23 | 3 | 4 |
| 1886 | 9412889 | 333 | 961 | 24 | 0 | 5 |
| 1887 | 9412890 | 479 | 1823 | 56 | 1 | 5 |
| 1888 | 9412891 | 232 | 754 | 22 | 1 | 2 |
| 1889 | 9412892 | 220 | 788 | 28 | 2 | 4 |
| 1890 | 9412893 | 233 | 864 | 19 | 1 | 2 |
| 1891 | 9412894 | 298 | 1193 | 36 | 0 | 2 |
| 1892 | 9412895 | 304 | 1434 | 38 | 3 | 3 |
| 1893 | 9412896 | 182 | 874 | 21 | 2 | 4 |
| 1894 | 9412897 | 210 | 916 | 24 | 4 | 4 |
| 1895 | 9412898 | 198 | 686 | 18 | 2 | 3 |
| 1896 | 9412899 | 265 | 1082 | 23 | 1 | 1 |
| 1897 | 9412900 | 246 | 1093 | 34 | 2 | 5 |
| 1898 | 9412901 | 184 | 631 | 13 | 2 | 2 |
| 1899 | 9412902 | 185 | 786 | 24 | 1 | 3 |
| 1900 | 9412903 | 242 | 956 | 31 | 5 | 3 |
| 1901 | 9412904 | 201 | 786 | 17 | 4 | 1 |
| 1902 | 9412905 | 220 | 906 | 16 | 8 | 2 |
| 1903 | 9412906 | 282 | 1086 | 31 | 0 | 3 |
| 1904 | 9412907 | 215 | 958 | 31 | 8 | 5 |
| 1905 | 9412908 | 181 | 737 | 11 | 0 | 3 |
| 1906 | 9412909 | 203 | 858 | 23 | 4 | 2 |
| 1907 | 9412910 | 207 | 909 | 22 | 4 | 3 |
| 1908 | 9412911 | 223 | 914 | 17 | 4 | 1 |
| 1909 | 9412912 | 267 | 1235 | 33 | 0 | 2 |
| 1910 | 9412913 | 268 | 1061 | 37 | 1 | 2 |
| 1911 | 9412914 | 249 | 958 | 28 | 2 | 3 |
| 1912 | 9412915 | 359 | 1511 | 30 | 2 | 3 |
| 1913 | 9412916 | 436 | 2118 | 55 | 2 | 4 |
| 1914 | 9412917 | 235 | 1041 | 20 | 3 | 3 |
| 1915 | 9412918 | 218 | 753 | 18 | 8 | 2 |
| 1916 | 9412919 | 255 | 1281 | 39 | 2 | 3 |
| 1917 | 9412920 | 207 | 924 | 11 | 3 | 4 |
| 1918 | 9412921 | 318 | 1616 | 39 | 6 | 3 |
| 1919 | 9412922 | 195 | 854 | 10 | 5 | 2 |
| 1920 | 9412923 | 288 | 1230 | 33 | 10 | 4 |
| 1921 | 9412924 | 234 | 1015 | 21 | 3 | 3 |
| 1922 | 9412925 | 317 | 1291 | 28 | 2 | 2 |
| 1923 | 9412926 | 240 | 1027 | 13 | 3 | 2 |
| 1924 | 9412927 | 192 | 901 | 22 | 2 | 3 |
| 1925 | 9412928 | 206 | 959 | 23 | 0 | 2 |
| 1926 | 9412929 | 307 | 1538 | 37 | 3 | 3 |
| 1927 | 9412930 | 344 | 1881 | 18 | 5 | 4 |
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
| 1952 | 9412955 | 288 | 1220 | 19 | 3 | 6 |
| 1953 | 9412956 | 210 | 816 | 20 | 0 | 3 |
| 1954 | 9412957 | 294 | 1027 | 43 | 6 | 4 |
| 1955 | 9412958 | 259 | 1056 | 33 | 6 | 2 |
| 1956 | 9412959 | 204 | 848 | 27 | 4 | 4 |
| 1957 | 9412960 | 188 | 761 | 20 | 7 | 3 |
| 1958 | 9412961 | 190 | 777 | 25 | 1 | 4 |
| 1959 | 9412962 | 173 | 684 | 11 | 3 | 2 |
| 1960 | 9412963 | 301 | 1065 | 29 | 5 | 4 |
| 1961 | 9412964 | 259 | 759 | 24 | 3 | 6 |
| 1962 | 9412965 | 236 | 962 | 21 | 2 | 3 |
| 1963 | 9412966 | 259 | 818 | 14 | 3 | 3 |
| 1964 | 9412967 | 292 | 1203 | 30 | 5 | 5 |
| 1965 | 9412968 | 284 | 1070 | 22 | 3 | 3 |
| 1966 | 9412969 | 262 | 1183 | 34 | 6 | 4 |
| 1967 | 9412970 | 295 | 1298 | 27 | 1 | 4 |
| 1968 | 9412971 | 214 | 817 | 18 | 1 | 3 |
| 1969 | 9412972 | 293 | 1094 | 27 | 1 | 4 |
| 1970 | 9412973 | 257 | 1027 | 28 | 5 | 5 |
| 1971 | 9412974 | 297 | 1278 | 37 | 1 | 3 |
| 1972 | 9412975 | 204 | 906 | 18 | 0 | 2 |
| 1973 | 9412976 | 261 | 737 | 21 | 3 | 3 |
| 1974 | 9412977 | 238 | 897 | 27 | 3 | 4 |
| 1975 | 9412978 | 288 | 1206 | 22 | 5 | 4 |
| 1976 | 9412979 | 338 | 1612 | 40 | 0 | 6 |
| 1977 | 9412980 | 305 | 898 | 32 | 2 | 4 |
| 1978 | 9412981 | 196 | 850 | 15 | 5 | 2 |
| 1979 | 9412982 | 200 | 891 | 26 | 1 | 3 |
| 1980 | 9412983 | 342 | 1051 | 35 | 3 | 3 |
| 1981 | 9412984 | 264 | 1176 | 27 | 2 | 4 |
| 1982 | 9412985 | 251 | 952 | 20 | 4 | 4 |
| 1983 | 9412986 | 184 | 688 | 11 | 2 | 2 |
| 1984 | 9412987 | 244 | 1014 | 25 | 3 | 3 |
| 1985 | 9412988 | 254 | 1093 | 36 | 4 | 4 |
| 1986 | 9412989 | 319 | 1476 | 47 | 3 | 2 |
| 1987 | 9412990 | 309 | 1615 | 32 | 6 | 3 |
| 1988 | 9412991 | 301 | 1397 | 47 | 5 | 4 |
| 1989 | 9412992 | 236 | 869 | 26 | 2 | 3 |
| 1990 | 9412993 | 256 | 1186 | 44 | 3 | 3 |
| 1991 | 9412994 | 231 | 621 | 17 | 1 | 2 |
| 1992 | 9412995 | 229 | 1141 | 34 | 1 | 4 |
| 1993 | 9412996 | 272 | 1343 | 50 | 2 | 4 |
| 1994 | 9412997 | 226 | 1035 | 21 | 6 | 1 |
| 1995 | 9412998 | 199 | 507 | 14 | 8 | 1 |
| 1996 | 9412999 | 221 | 733 | 19 | 3 | 4 |
| 1997 | 9413000 | 250 | 1168 | 29 | 1 | 3 |
| 1998 | 9413001 | 336 | 1333 | 31 | 3 | 4 |
| 1999 | 9413002 | 219 | 1148 | 28 | 4 | 3 |
| 2000 | 9413003 | 303 | 1457 | 36 | 1 | 4 |
| 2001 | 9413004 | 280 | 1317 | 36 | 5 | 5 |
| 2002 | 9413005 | 212 | 894 | 15 | 3 | 2 |
| 2003 | 9413006 | 203 | 940 | 22 | 4 | 4 |
| 2004 | 9413007 | 248 | 1107 | 28 | 1 | 3 |
| 2005 | 9413008 | 229 | 960 | 20 | 0 | 3 |
| 2006 | 9413009 | 226 | 988 | 20 | 6 | 3 |
| 2007 | 9413010 | 337 | 1731 | 33 | 3 | 5 |
| 2008 | 9413011 | 218 | 773 | 24 | 3 | 2 |
| 2009 | 9413012 | 236 | 1249 | 20 | 0 | 4 |
| 2010 | 9413013 | 197 | 868 | 24 | 3 | 3 |
| 2011 | 9413014 | 259 | 1320 | 23 | 2 | 4 |
| 2012 | 9413015 | 353 | 1662 | 40 | 1 | 3 |
| 2013 | 9413016 | 223 | 853 | 27 | 5 | 3 |
| 2014 | 9413017 | 199 | 899 | 15 | 4 | 2 |
| 2015 | 9413018 | 296 | 1284 | 28 | 3 | 3 |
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
| 2040 | 9413043 | 249 | 980 | 27 | 4 | 4 |
| 2041 | 9413044 | 223 | 794 | 15 | 4 | 5 |
| 2042 | 9413045 | 236 | 1147 | 15 | 4 | 3 |
| 2043 | 9413046 | 263 | 1242 | 22 | 2 | 3 |
| 2044 | 9413047 | 237 | 1120 | 21 | 3 | 4 |
| 2045 | 9413048 | 289 | 1210 | 19 | 1 | 3 |
| 2046 | 9413049 | 378 | 1866 | 32 | 4 | 4 |
| 2047 | 9413050 | 207 | 856 | 13 | 4 | 4 |
| 2048 | 9413051 | 274 | 1198 | 19 | 4 | 2 |
| 2049 | 9413052 | 358 | 1181 | 33 | 5 | 6 |
| 2050 | 9413053 | 237 | 1053 | 27 | 0 | 3 |
| 2051 | 9413054 | 221 | 804 | 24 | 4 | 2 |
| 2052 | 9413055 | 275 | 1070 | 39 | 9 | 5 |
| 2053 | 9413056 | 255 | 1019 | 33 | 3 | 3 |
| 2054 | 9413057 | 184 | 779 | 14 | 3 | 3 |
| 2055 | 9413058 | 258 | 743 | 13 | 2 | 6 |
| 2056 | 9413059 | 211 | 913 | 11 | 3 | 1 |
| 2057 | 9413060 | 226 | 848 | 5 | 3 | 2 |
| 2058 | 9413061 | 291 | 1155 | 24 | 4 | 4 |
| 2059 | 9413062 | 253 | 1198 | 26 | 2 | 3 |
| 2060 | 9413063 | 267 | 979 | 30 | 1 | 3 |
| 2061 | 9413064 | 295 | 1376 | 33 | 3 | 5 |
| 2062 | 9413065 | 249 | 989 | 28 | 3 | 4 |
| 2063 | 9413066 | 231 | 866 | 29 | 5 | 4 |
| 2064 | 9413067 | 202 | 707 | 17 | 1 | 4 |
| 2065 | 9413068 | 315 | 1099 | 19 | 4 | 3 |
| 2066 | 9413069 | 255 | 1125 | 27 | 1 | 3 |
| 2067 | 9413070 | 201 | 776 | 20 | 0 | 4 |
| 2068 | 9413071 | 305 | 1332 | 32 | 0 | 3 |
| 2069 | 9413072 | 283 | 870 | 32 | 3 | 5 |
| 2070 | 9413073 | 254 | 1020 | 29 | 2 | 4 |
| 2071 | 9413074 | 298 | 1336 | 30 | 2 | 3 |
| 2072 | 9413075 | 294 | 1256 | 31 | 4 | 3 |
| 2073 | 9413076 | 146 | 321 | 4 | 2 | 2 |
| 2074 | 9413077 | 222 | 872 | 18 | 2 | 1 |
| 2075 | 9413078 | 218 | 1076 | 32 | 1 | 3 |
| 2076 | 9413079 | 219 | 816 | 27 | 0 | 3 |
| 2077 | 9413080 | 290 | 942 | 23 | 2 | 4 |
| 2078 | 9413081 | 244 | 924 | 18 | 2 | 2 |
| 2079 | 9413082 | 188 | 604 | 14 | 1 | 1 |
| 2080 | 9413083 | 273 | 1033 | 25 | 7 | 2 |
| 2081 | 9413084 | 226 | 1184 | 33 | 5 | 3 |
| 2082 | 9413085 | 326 | 1366 | 39 | 3 | 2 |
| 2083 | 9413086 | 179 | 676 | 16 | 3 | 1 |
| 2084 | 9413087 | 225 | 980 | 25 | 6 | 1 |
| 2085 | 9413088 | 271 | 1162 | 31 | 2 | 4 |
| 2086 | 9413089 | 207 | 839 | 15 | 4 | 2 |
| 2087 | 9413090 | 266 | 1047 | 32 | 9 | 4 |
| 2088 | 9413091 | 174 | 770 | 18 | 3 | 2 |
| 2089 | 9413092 | 214 | 705 | 24 | 2 | 5 |
| 2090 | 9413093 | 222 | 959 | 16 | 5 | 2 |
| 2091 | 9413094 | 253 | 1143 | 39 | 2 | 5 |
| 2092 | 9413095 | 293 | 1271 | 43 | 6 | 4 |
| 2093 | 9413096 | 203 | 991 | 20 | 2 | 3 |
| 2094 | 9413097 | 190 | 591 | 15 | 5 | 1 |
| 2095 | 9413098 | 212 | 910 | 18 | 3 | 2 |
| 2096 | 9413099 | 271 | 1164 | 20 | 2 | 4 |
| 2097 | 9413100 | 229 | 887 | 14 | 6 | 4 |
| 2098 | 9413101 | 223 | 972 | 26 | 5 | 3 |
| 2099 | 9413102 | 258 | 1314 | 18 | 7 | 4 |
| 2100 | 9413103 | 285 | 1340 | 42 | 7 | 4 |
| 2101 | 9413104 | 247 | 1071 | 15 | 5 | 2 |
| 2102 | 9413105 | 212 | 1028 | 19 | 3 | 2 |
| 2103 | 9413106 | 267 | 1271 | 27 | 3 | 5 |
| 2104 | 9413107 | 359 | 1487 | 51 | 5 | 5 |
| 2105 | 9413108 | 254 | 1071 | 19 | 1 | 3 |
| 2106 | 9413109 | 243 | 1085 | 16 | 5 | 3 |
| 2107 | 9413110 | 320 | 1477 | 34 | 0 | 5 |
| 2108 | 9413111 | 197 | 810 | 17 | 0 | 1 |
| 2109 | 9413112 | 218 | 809 | 11 | 1 | 3 |
| 2110 | 9413113 | 222 | 881 | 11 | 8 | 3 |
| 2111 | 9413114 | 247 | 1325 | 8 | 5 | 5 |

## Throughput

- Turns simulated: 539160 (first play of each game)
- Aggregate: 297.2 turns/s over 1814.3s wall
- Per game thread: 37.3 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
