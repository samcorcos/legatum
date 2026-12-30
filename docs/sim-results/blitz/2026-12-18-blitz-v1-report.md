# Simulation: blitz-v1 (2026-12-18)

> Historical. Blitz was removed on 2026-12-29 ([decision](../../design/decisions/2026-12/29-remove-blitz.md)). The mode, code and commands described here are no longer in the game.

1300 games, first seed 30001, brain `scripted`, turn limit 40, safety cap 1200, 16 threads, started 2026-12-18T22:58:25Z. Wall time 27.3s.

Source checkout at run start: `06ec68d20b385e4a63d3cb03a1e055d46017fed3`; dirty: yes. Map 40×26, 4 initial seats. `first_setup` and exact binary argv are recorded in JSON. Ordinary games use seed + i (wrapping); the strategy tournament schedule is specified below. Seat factions follow the recorded command below; with no faction option, the seeded default draws distinct factions from the original nine, with any Proxy rotation described below.

Command argv: `["./target/release/legatum-sim","--blitz","--games","1300","--seed","30001","--players","4","--map-size","small","--difficulty","hard","--random-all-factions","--label","blitz-v1"]`

## Overview

| Metric | Value |
| --- | --- |
| Games (non-panic) | 1300 of 1300 |
| Game length, turns (mean / median / min-max) | 40.0 / 40 / 40-40 |
| Win reason mix | Turn limit 100.0% |
| Median end turn | 40 |
| Ending shares of played games (capitals / VP hold / turn limit / other) | 0.0% / 0.0% / 100.0% / 0.0% |
| Games reaching the World War era (any empire) | 0 of 1300 (0.0%) |
| VP hold length | 10 turn ends (the reaching turn counts) |
| Holds started / broken / completed / unfinished | 0 / 0 / 0 / 0 |
| Hold break rate | 0.0% of started; 0.0% of resolved (broken / (broken + completed)) |
| Hold wins | 0 |
| First reach to win, turns (mean / median / min-max) | - |
| Final hold start to win, turns | - |
| Comebacks (winner broke an earlier hold of its own) | 0 |
| Wins by a team another team beat to its target | 0 |

Game length by how the game ended (turns resolved; a stall is a safety-cap stop, never a win):

| Ended by | Games | Length mean / median / min-max |
| --- | --- | --- |
| Turn limit | 1300 | 40.0 / 40 / 40-40 |

Winner share by faction (wins of that faction's seats / all winning seats):

| Faction | Wins | Share of wins |
| --- | --- | --- |
| Switzerland | 84 | 6.5% |
| India | 248 | 19.1% |
| Byzantium | 64 | 4.9% |
| Germany | 57 | 4.4% |
| Celts | 116 | 8.9% |
| Mongols | 76 | 5.8% |
| Sparta | 105 | 8.1% |
| Athens | 111 | 8.5% |
| Aztecs | 78 | 6.0% |
| Egypt | 78 | 6.0% |
| Rome | 88 | 6.8% |
| Russia | 92 | 7.1% |
| Inca | 103 | 7.9% |

## Outcomes

| Outcome | Games | Share |
| --- | --- | --- |
| VP hold | 0 | 0.0% |
| Conquest | 0 | 0.0% |
| Capitals | 0 | 0.0% |
| Turn limit | 1300 | 100.0% |
| Draw | 0 | 0.0% |
| Stalled (safety cap) | 0 | 0.0% |
| Panic | 0 | 0.0% |

## Win rate by faction

Per seat: wins / seats of that faction. With 8 single-empire teams, an even game is 12.5% per seat.

| Faction | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Switzerland | 396 | 84 | 21.2% |
| India | 411 | 248 | 60.3% |
| Byzantium | 407 | 64 | 15.7% |
| Germany | 396 | 57 | 14.4% |
| Celts | 376 | 116 | 30.9% |
| Mongols | 395 | 76 | 19.2% |
| Sparta | 425 | 105 | 24.7% |
| Athens | 374 | 111 | 29.7% |
| Aztecs | 397 | 78 | 19.6% |
| Egypt | 401 | 78 | 19.5% |
| Rome | 405 | 88 | 21.7% |
| Russia | 422 | 92 | 21.8% |
| Inca | 395 | 103 | 26.1% |

## Win rate by difficulty

All initial seats in non-panicked games, including eliminated empires and cap stops. Determinism replays are not additional samples.

| Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- |
| Hard | 5200 | 1300 | 25.0% |

## Win rate by faction and difficulty

| Faction | Difficulty | Seats | Wins | Win rate |
| --- | --- | --- | --- | --- |
| Switzerland | Hard | 396 | 84 | 21.2% |
| India | Hard | 411 | 248 | 60.3% |
| Byzantium | Hard | 407 | 64 | 15.7% |
| Germany | Hard | 396 | 57 | 14.4% |
| Celts | Hard | 376 | 116 | 30.9% |
| Mongols | Hard | 395 | 76 | 19.2% |
| Sparta | Hard | 425 | 105 | 24.7% |
| Athens | Hard | 374 | 111 | 29.7% |
| Aztecs | Hard | 397 | 78 | 19.6% |
| Egypt | Hard | 401 | 78 | 19.5% |
| Rome | Hard | 405 | 88 | 21.7% |
| Russia | Hard | 422 | 92 | 21.8% |
| Inca | Hard | 395 | 103 | 26.1% |

## Faction goal progress

Per seat: how often the faction goal's VP was first awarded before the game ended (a goal that can later be lost still counts once), and the turn of that first award (over the seats that reached it). Seats are all initial empires of non-panicked games with telemetry, including eliminated empires and cap stops.

| Faction | Seats | Reached | Goal rate | Min | P10 | Median turn | P90 | Max |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Switzerland | 396 | 0 | 0.0% | - | - | - | - | - |
| India | 411 | 0 | 0.0% | - | - | - | - | - |
| Byzantium | 407 | 0 | 0.0% | - | - | - | - | - |
| Germany | 396 | 0 | 0.0% | - | - | - | - | - |
| Celts | 376 | 374 | 99.5% | 38 | 38 | 38 | 38 | 38 |
| Mongols | 395 | 0 | 0.0% | - | - | - | - | - |
| Sparta | 425 | 0 | 0.0% | - | - | - | - | - |
| Athens | 374 | 370 | 98.9% | 34 | 34 | 34 | 34 | 34 |
| Aztecs | 397 | 0 | 0.0% | - | - | - | - | - |
| Egypt | 401 | 70 | 17.5% | 38 | 38 | 38 | 39 | 39 |
| Rome | 405 | 0 | 0.0% | - | - | - | - | - |
| Russia | 422 | 0 | 0.0% | - | - | - | - | - |
| Inca | 395 | 0 | 0.0% | - | - | - | - | - |

## Goal cities (Rome's Colonia, Egypt's tomb)

Per seat of the faction: its goal city stood (median first turn), the seat scored it, held it at the end, a rival held it at the end, it changed hands. Rome: seats with a level-3 melee unit while the Colonia was open (median first turn) and the share of those seat-turns with no legal Colonia site on the map. Egypt: seats that started the work (median first start), work turns and pauses per starting seat.

| Faction | Seats | Stood | Turn | Scored | Held at end | Rival holds | Changed hands | Level 3 | Turn | No site | Started | Turn | Work turns | Pauses |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Egypt | 401 | 70 | 38 | 70 | 70 | 0 | 0 | 0 | - | - | 87 | 24 | 12.9 | 0.2 |
| Rome | 405 | 0 | - | 0 | 0 | 0 | 0 | 0 | - | - | 0 | - | - | - |

## Distributions

| Metric | Min | P10 | Median | P90 | Max |
| --- | --- | --- | --- | --- | --- |
| Observed game length (turns, including cap stops) | 40 | 40 | 40 | 40 | 40 |
| Winning team VP | 0 | 0 | 1 | 2 | 4 |
| First Soldier completed (turn, per empire) | 2 | 8 | 15 | 30 | 40 |
| First Settler completed (turn, per empire) | - | - | - | - | - |
| First city founded (turn, per empire) | 1 | 1 | 1 | 1 | 1 |
| Second city founded (turn, per empire) | 2 | 3 | 4 | 7 | 32 |

Safety-cap stops are censored observations, not completed game lengths.

Openings: 5200 observed empires in 1300 first plays; 0 games without opening telemetry excluded. Turn distributions include only empires that reached the milestone. Never means not reached by the end of observed play, including eliminated empires and safety-cap stops. Per-empire turns are in JSON (`games[].telemetry.openings`, keyed by player ID).

| Opening milestone | Reached empires | Never empires |
| --- | --- | --- |
| First Soldier completed | 4383 | 817 |
| First Settler completed | 0 | 5200 |
| First city founded | 5200 | 0 |
| Second city founded | 5185 | 15 |

Final VP per empire (all seats):

| VP | Empires |
| --- | --- |
| 0 | 2585 |
| 1 | 1628 |
| 2 | 688 |
| 3 | 279 |
| 4 | 20 |

## End state

- Average game length: 40.0 turns
- Average cities per empire: 3.83
- Average techs per empire: 14.29
- Average eliminations per game: 0.04

## Strategy diversity: observed behavior (classifier v2)

1300 finished games; 5200 player seats; 1300 winning seats. Excluded 0 unfinished/panicked games and 0 games with missing labels. Winner entropy: **0.5245** (normalized over 6 categories, including zero-win categories).

Thresholds, biases and denominators: [strategy-diversity.md](../strategy-diversity.md).

| Archetype | Players | Wins | Win rate | All-player frequency | Winner frequency |
| --- | ---: | ---: | ---: | ---: | ---: |
| Rush | 1686 | 201 | 11.9% | 32.4% | 15.5% |
| Wide | 374 | 189 | 50.5% | 7.2% | 14.5% |
| Science | 18 | 4 | 22.2% | 0.3% | 0.3% |
| Turtle/Wonder | 2895 | 876 | 30.3% | 55.7% | 67.4% |
| Economic | 0 | 0 | n/a | 0.0% | 0.0% |
| Generalist | 227 | 30 | 13.2% | 4.4% | 2.3% |

### Matchup matrix

Cell = strict ahead % / tied % (co-occurrence games). Each game has equal weight; all cross-team seat pairs within it share that weight. Rank: winning team first, then surviving empires by VP, then eliminated empires by later elimination turn. Equal ranks tie; no ID tiebreak. This is a multiplayer association, not a duel win rate.

| Row vs column | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rush | — | 15.5% / 17.8% (221) | 22.7% / 45.5% (11) | 21.5% / 25.0% (841) | n/a / n/a (0) | 46.0% / 32.3% (129) |
| Wide | 66.6% / 17.8% (221) | — | 75.0% / 0.0% (4) | 57.0% / 14.2% (318) | n/a / n/a (0) | 67.3% / 15.3% (49) |
| Science | 31.8% / 45.5% (11) | 25.0% / 0.0% (4) | — | 23.5% / 35.3% (17) | n/a / n/a (0) | 0.0% / 0.0% (1) |
| Turtle/Wonder | 53.4% / 25.0% (841) | 28.8% / 14.2% (318) | 41.2% / 35.3% (17) | — | n/a / n/a (0) | 61.3% / 22.8% (197) |
| Economic | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) | n/a / n/a (0) | — | n/a / n/a (0) |
| Generalist | 21.7% / 32.3% (129) | 17.3% / 15.3% (49) | 100.0% / 0.0% (1) | 15.9% / 22.8% (197) | n/a / n/a (0) | — |

### Faction wins by archetype

Cell = wins / seats; win rate in JSON.

| Faction | Rush | Wide | Science | Turtle/Wonder | Economic | Generalist |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Switzerland | 1 / 75 | 16 / 30 | 1 / 8 | 66 / 267 | 0 / 0 | 0 / 16 |
| India | 11 / 68 | 28 / 38 | 1 / 1 | 208 / 301 | 0 / 0 | 0 / 3 |
| Byzantium | 4 / 71 | 11 / 29 | 0 / 1 | 49 / 287 | 0 / 0 | 0 / 19 |
| Germany | 3 / 83 | 8 / 31 | 0 / 3 | 46 / 264 | 0 / 0 | 0 / 15 |
| Celts | 10 / 112 | 17 / 28 | 1 / 1 | 88 / 232 | 0 / 0 | 0 / 3 |
| Mongols | 41 / 252 | 6 / 12 | 0 / 2 | 0 / 0 | 0 / 0 | 29 / 129 |
| Sparta | 44 / 250 | 8 / 21 | 0 / 0 | 52 / 151 | 0 / 0 | 1 / 3 |
| Athens | 7 / 80 | 18 / 30 | 0 / 0 | 86 / 254 | 0 / 0 | 0 / 10 |
| Aztecs | 7 / 78 | 10 / 23 | 1 / 2 | 60 / 281 | 0 / 0 | 0 / 13 |
| Egypt | 22 / 124 | 9 / 19 | 0 / 0 | 47 / 251 | 0 / 0 | 0 / 7 |
| Rome | 31 / 250 | 23 / 48 | 0 / 0 | 34 / 106 | 0 / 0 | 0 / 1 |
| Russia | 12 / 149 | 12 / 24 | 0 / 0 | 68 / 246 | 0 / 0 | 0 / 3 |
| Inca | 8 / 94 | 23 / 41 | 0 / 0 | 72 / 255 | 0 / 0 | 0 / 5 |

Guardrail: **Fail**. Entropy minimum 0.80; at least 20 games per strategy pair. Dominant by observed score: none. Without an observed counter (all pairs covered): none. Sampled but never won: none. Unobserved: Economic. Under-sampled pairs: 9.

- insufficient evidence: 9 under-sampled matchups; 1300 winning seats

- winner entropy below 0.80

## Battle and capture telemetry

1300 observed first plays; 0 records without telemetry excluded.

| Event | Total / observed games | Mean per game | Games with event / observed games |
| --- | --- | --- | --- |
| War declarations | 2217/1300 | 1.705 | 1106/1300 (85.1%) |
| Peace offers | 3967/1300 | 3.052 | 1076/1300 (82.8%) |
| Peace agreements | 1118/1300 | 0.860 | 756/1300 (58.2%) |
| Battles | 45078/1300 | 34.675 | 1290/1300 (99.2%) |
| City captures | 1750/1300 | 1.346 | 754/1300 (58.0%) |
| Settler captures | 871/1300 | 0.670 | 635/1300 (48.8%) |
| Eliminations | 46/1300 | 0.035 | 46/1300 (3.5%) |

## Terminal VP sources

1300 finished games. Columns are separate populations; totals across columns must not be added. Every cell is VP / population observations.

| Source | All players | All teams | Winning teams |
| --- | --- | --- | --- |
| Held Great Works | 38/5200 | 38/5200 | 36/1300 |
| Faction goals | 1618/5200 | 1618/5200 | 462/1300 |
| Era objectives | 2101/5200 | 2101/5200 | 694/1300 |
| Capitals taken | 164/5200 | 164/5200 | 96/1300 |
| Total VP | 3921/5200 | 3921/5200 | 1288/1300 |

Reconciliation failures: 0 player observations, 0 team observations.

## Turn-50 team leaders

| Cohort | Eventual leader-set wins / eligible games | Draws (included) |
| --- | --- | --- |
| Unique leader | 0/0 (n/a) | 0 |
| Tied leaders (winner in set) | 0/0 (n/a) | 0 |
| Any leader set | 0/0 (n/a) | 0 |

Excluded: 1300 games ended before turn 50, 0 unfinished games, 0 snapshots without teams, 0 records without telemetry.

## Era pacing

Resolved turn each empire entered each era. `Winner vs median` is the winning team's seats' entry turn minus the median entry of the empires that entered it in the same finished game (negative: winners got there first).

| Era | Entered / seats | Fastest | p10 | Median | p90 | Slowest | Winner vs median (mean, n) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Classical | 5029/5200 | 7 | 19 | 27 | 34 | 40 | -4.0 (1298) |
| Medieval | 3572/5200 | 13 | 31 | 36 | 40 | 40 | -2.2 (1100) |
| Renaissance | 86/5200 | 35 | 36 | 39 | 40 | 40 | -0.2 (45) |
| Industrial | 0/5200 | n/a | n/a | n/a | n/a | n/a | n/a |
| Machine Age | 0/5200 | n/a | n/a | n/a | n/a | n/a | n/a |
| World War | 0/5200 | n/a | n/a | n/a | n/a | n/a | n/a |
| Modern | 0/5200 | n/a | n/a | n/a | n/a | n/a | n/a |
| Future | 0/5200 | n/a | n/a | n/a | n/a | n/a | n/a |

Research idle turns (techs left, no research set): 3095, of which stalled (two or more in a row): 875.

## Tech pace against the calendar

Median resolved turn each technology was learned, the display year of that turn (`calendar::calendar_label`) and the year the technology really arrived (n/a when no single year is established). Empires that never learned it are left out.

| Era | Technology | Learned / seats | Median turn | Median year | Real year |
| --- | --- | --- | --- | --- | --- |
| Ancient | Irrigation | 5193/5200 | 8 | 3276 BC | 6000 BC |
| Ancient | Bronze Working | 4797/5200 | 9 | 3173 BC | 3300 BC |
| Ancient | Masonry | 5189/5200 | 6 | 3483 BC | 3000 BC |
| Ancient | Sailing | 5080/5200 | 24 | 1621 BC | 3100 BC |
| Ancient | Currency | 4697/5200 | 24 | 1621 BC | 600 BC |
| Ancient | Writing | 5191/5200 | 14 | 2656 BC | 3200 BC |
| Classical | Mathematics | 5167/5200 | 20 | 2035 BC | 300 BC |
| Classical | Engineering | 5040/5200 | 27 | 1311 BC | n/a |
| Classical | Iron Working | 5190/5200 | 13 | 2759 BC | 1200 BC |
| Classical | Horsemanship | 3918/5200 | 35 | 751 BC | n/a |
| Classical | Code of Laws | 4363/5200 | 35 | 751 BC | 1754 BC |
| Classical | Philosophy | 4961/5200 | 26 | 1414 BC | 500 BC |
| Medieval | Feudalism | 2929/5200 | 36 | 701 BC | n/a |
| Medieval | Machinery | 4396/5200 | 33 | 851 BC | n/a |
| Medieval | Guilds | 438/5200 | 38 | 601 BC | n/a |
| Medieval | Chivalry | 923/5200 | 39 | 551 BC | n/a |
| Medieval | Education | 3574/5200 | 35 | 751 BC | 1088 AD |
| Medieval | Crop Rotation | 225/5200 | 35 | 751 BC | n/a |
| Renaissance | Gunpowder | 719/5200 | 38 | 601 BC | n/a |
| Renaissance | Metallurgy | 31/5200 | 39 | 551 BC | n/a |
| Renaissance | Military Engineering | 36/5200 | 39 | 551 BC | n/a |
| Renaissance | Banking | 4/5200 | 38 | 601 BC | 1397 AD |
| Renaissance | Printing Press | 279/5200 | 36 | 701 BC | 1440 AD |
| Industrial | Rifling | 0/5200 | n/a | n/a | n/a |
| Industrial | Military Science | 0/5200 | n/a | n/a | n/a |
| Industrial | Ballistics | 0/5200 | n/a | n/a | n/a |
| Industrial | Industrialization | 0/5200 | n/a | n/a | 1769 AD |
| Industrial | Steam Power | 0/5200 | n/a | n/a | n/a |
| Industrial | Railways | 0/5200 | n/a | n/a | 1825 AD |
| Machine Age | Replaceable Parts | 0/5200 | n/a | n/a | 1800 AD |
| Machine Age | Combustion | 0/5200 | n/a | n/a | 1876 AD |
| Machine Age | Steel | 0/5200 | n/a | n/a | 1856 AD |
| Machine Age | Assembly Line | 0/5200 | n/a | n/a | 1913 AD |
| Machine Age | Flight | 0/5200 | n/a | n/a | 1903 AD |
| Machine Age | Electricity | 0/5200 | n/a | n/a | 1879 AD |
| World War | Mass Mobilisation | 0/5200 | n/a | n/a | n/a |
| World War | Heavy Ordnance | 0/5200 | n/a | n/a | 1926 AD |
| World War | Armoured Warfare | 0/5200 | n/a | n/a | 1916 AD |
| World War | Air Power | 0/5200 | n/a | n/a | n/a |
| World War | Electronics | 0/5200 | n/a | n/a | n/a |
| Modern | Mechanised Warfare | 0/5200 | n/a | n/a | n/a |
| Modern | Composite Armour | 0/5200 | n/a | n/a | n/a |
| Modern | Guided Missiles | 0/5200 | n/a | n/a | n/a |
| Modern | Jet Engines | 0/5200 | n/a | n/a | 1939 AD |
| Modern | Green Revolution | 0/5200 | n/a | n/a | n/a |
| Future | Autonomous Systems | 0/5200 | n/a | n/a | n/a |
| Future | Robotics | 0/5200 | n/a | n/a | n/a |
| Future | Fusion Power | 0/5200 | n/a | n/a | n/a |
| Future | Stealth Technology | 0/5200 | n/a | n/a | n/a |
| Future | Recursive AI | 0/5200 | n/a | n/a | n/a |

## Metric definitions

One Event::Battle, including Scout encounters, ranged shots and meeting engagements; not a war, siege or submitted attack order.

City captures use the existing GameRecord.city_captures count of Event::CityCaptured (recaptures count again). Settler captures count Event::SettlerCaptured separately; neither is inferred from ownership or unit losses.

Count the existing GameRecord.eliminations entries, one per Event::PlayerEliminated; telemetry.elimination_count is their length. Never infer from final alive flags.

Final-state VP: scored World Age cards are banked; held rival capitals count for their holder; Great Works and faction goals use their held core VpSource entries for the current holder. Player sources reconcile to core vp_total; team sources sum each member once and reconcile to core team_vp. Player, team and winning-team populations are separate views, never added together. Eliminated members retain banked VP, as in core scoring.

After resolution AND scoring of turn 50, when GameState.turn is 51, before turn-51 orders. Rank all initial TEAMS by core team_vp (sum every member once), matching the probe's all-seat population. Equal VP preserves the entire leader set: no population or ID tie-break. Games ending on turn 50 are eligible; games ending earlier are excluded. Turn-75 replay comeback data is independent.

Per initial empire, record the resolved turn (turn 1 is the first turn) of its first Event::ProductionCompleted for Soldier and Settler, and its second Event::CityFounded. Starting units and captured units do not count as production; purchases count only when production actually completes. City captures do not count as founding, and losing a city does not reset the founding count. Null means never reached by the end of observed play. Distributions pool reached empires only, using the report's existing percentile convention; reached and never counts include eliminated empires and safety-cap stops. Cap stops are censored, not proof a milestone could never happen. Only first plays count; panics and legacy records without opening telemetry are excluded, not never observations.

A team wins by VP only after standing at its VP target at data::VP_HOLD_TURNS consecutive turn ends (10 Standard); the turn it reaches the target is the first held turn. Started = Event::VictoryHoldStarted; broken = Event::VictoryHoldBroken (dropped below the target or was eliminated); completed = the hold reached the full count (a VP win, or a draw when several teams complete with identical standings); unfinished = still running when the game ended otherwise (conquest, turn limit, safety cap). started = broken + completed + unfinished. Break rate = broken / started, and broken / (broken + completed) over resolved holds. First reach to win = win turn minus the first turn the winner ever stood at its target (includes broken holds); final hold start to win is always turns_needed - 1. A comeback is a hold win by a team that broke an earlier hold of its own; wins not first to reach are hold wins where another team first stood at its target strictly earlier. Only games with games[].telemetry.victory_holds count; panics and older reports are excluded, not zero. Outcome `vp` means a completed hold: a winner at or above its target at the turn limit without a completed hold is `turn_limit`.

Event totals and incidence use first plays with telemetry, including runner-stopped games; panics and legacy records without telemetry are excluded, not zeros. Terminal score populations use finished games only. Snowball cohorts use finished games with a turn-50 snapshot and at least one team; unique and tied leaders are separate. Draws stay in each eligible denominator and count as no leader win. Unfinished games have no eventual result and are excluded. Empty denominators are reported as 0/0 (no rate).

Definitions reuse [balance-probe-1](../analysis/balance-probe-1.md) and [the probe's definitions](../../tools/analysis/README.md); this report is a fresh simulation sample, not a rerun of those campaigns.

## Promotions

1300 games with promotion telemetry. Promotions are UnitPromoted events by the level reached; final units are military units alive when the game ended.

| Level | Promotions / game | Final units / game |
| --- | --- | --- |
| 0 | 0.00 | 32.47 |
| 1 | 2.31 | 3.57 |
| 2 | 0.59 | 0.36 |
| 3 | 0.05 | 0.04 |
| 4 | 0.00 | 0.00 |
| 5 | 0.00 | 0.00 |

## Per-game events

Each row is one observed first play; unavailable telemetry is shown as n/a. Full per-player/team score sources and turn-50 standings are in JSON.

| Game | Seed | Resolved turns | Battles | City captures | Settler captures | Eliminations |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 30001 | 40 | 21 | 0 | 0 | 0 |
| 1 | 30002 | 40 | 45 | 2 | 0 | 0 |
| 2 | 30003 | 40 | 69 | 2 | 1 | 0 |
| 3 | 30004 | 40 | 26 | 1 | 0 | 0 |
| 4 | 30005 | 40 | 46 | 1 | 0 | 0 |
| 5 | 30006 | 40 | 46 | 1 | 1 | 0 |
| 6 | 30007 | 40 | 23 | 0 | 1 | 0 |
| 7 | 30008 | 40 | 0 | 0 | 0 | 0 |
| 8 | 30009 | 40 | 33 | 2 | 0 | 0 |
| 9 | 30010 | 40 | 29 | 0 | 0 | 0 |
| 10 | 30011 | 40 | 23 | 1 | 0 | 0 |
| 11 | 30012 | 40 | 14 | 0 | 1 | 0 |
| 12 | 30013 | 40 | 17 | 0 | 0 | 0 |
| 13 | 30014 | 40 | 42 | 1 | 1 | 0 |
| 14 | 30015 | 40 | 36 | 2 | 1 | 0 |
| 15 | 30016 | 40 | 7 | 0 | 1 | 0 |
| 16 | 30017 | 40 | 33 | 1 | 0 | 0 |
| 17 | 30018 | 40 | 21 | 0 | 1 | 0 |
| 18 | 30019 | 40 | 59 | 3 | 0 | 0 |
| 19 | 30020 | 40 | 77 | 3 | 0 | 0 |
| 20 | 30021 | 40 | 21 | 0 | 0 | 0 |
| 21 | 30022 | 40 | 50 | 3 | 0 | 0 |
| 22 | 30023 | 40 | 56 | 3 | 1 | 0 |
| 23 | 30024 | 40 | 11 | 0 | 2 | 0 |
| 24 | 30025 | 40 | 38 | 0 | 1 | 0 |
| 25 | 30026 | 40 | 51 | 1 | 0 | 0 |
| 26 | 30027 | 40 | 36 | 2 | 0 | 0 |
| 27 | 30028 | 40 | 15 | 1 | 0 | 0 |
| 28 | 30029 | 40 | 55 | 1 | 1 | 0 |
| 29 | 30030 | 40 | 13 | 0 | 1 | 0 |
| 30 | 30031 | 40 | 58 | 0 | 0 | 0 |
| 31 | 30032 | 40 | 18 | 0 | 1 | 0 |
| 32 | 30033 | 40 | 40 | 0 | 0 | 0 |
| 33 | 30034 | 40 | 16 | 0 | 0 | 0 |
| 34 | 30035 | 40 | 58 | 4 | 0 | 0 |
| 35 | 30036 | 40 | 29 | 0 | 0 | 0 |
| 36 | 30037 | 40 | 93 | 7 | 2 | 0 |
| 37 | 30038 | 40 | 17 | 0 | 0 | 0 |
| 38 | 30039 | 40 | 12 | 0 | 0 | 0 |
| 39 | 30040 | 40 | 37 | 2 | 1 | 0 |
| 40 | 30041 | 40 | 42 | 1 | 0 | 0 |
| 41 | 30042 | 40 | 39 | 3 | 0 | 0 |
| 42 | 30043 | 40 | 80 | 3 | 1 | 0 |
| 43 | 30044 | 40 | 20 | 1 | 1 | 0 |
| 44 | 30045 | 40 | 17 | 0 | 1 | 0 |
| 45 | 30046 | 40 | 43 | 1 | 1 | 0 |
| 46 | 30047 | 40 | 61 | 2 | 2 | 0 |
| 47 | 30048 | 40 | 29 | 1 | 1 | 0 |
| 48 | 30049 | 40 | 32 | 4 | 0 | 0 |
| 49 | 30050 | 40 | 63 | 3 | 0 | 0 |
| 50 | 30051 | 40 | 32 | 0 | 1 | 0 |
| 51 | 30052 | 40 | 6 | 0 | 0 | 0 |
| 52 | 30053 | 40 | 63 | 3 | 1 | 1 |
| 53 | 30054 | 40 | 25 | 1 | 0 | 0 |
| 54 | 30055 | 40 | 21 | 0 | 3 | 0 |
| 55 | 30056 | 40 | 30 | 1 | 0 | 1 |
| 56 | 30057 | 40 | 59 | 3 | 0 | 0 |
| 57 | 30058 | 40 | 31 | 4 | 1 | 1 |
| 58 | 30059 | 40 | 38 | 1 | 0 | 0 |
| 59 | 30060 | 40 | 71 | 2 | 0 | 0 |
| 60 | 30061 | 40 | 43 | 3 | 1 | 0 |
| 61 | 30062 | 40 | 42 | 4 | 1 | 0 |
| 62 | 30063 | 40 | 14 | 0 | 1 | 0 |
| 63 | 30064 | 40 | 69 | 7 | 1 | 0 |
| 64 | 30065 | 40 | 8 | 0 | 2 | 0 |
| 65 | 30066 | 40 | 5 | 0 | 0 | 0 |
| 66 | 30067 | 40 | 15 | 0 | 1 | 0 |
| 67 | 30068 | 40 | 69 | 3 | 0 | 0 |
| 68 | 30069 | 40 | 21 | 1 | 1 | 0 |
| 69 | 30070 | 40 | 43 | 3 | 0 | 0 |
| 70 | 30071 | 40 | 38 | 1 | 0 | 0 |
| 71 | 30072 | 40 | 67 | 3 | 0 | 0 |
| 72 | 30073 | 40 | 14 | 0 | 0 | 0 |
| 73 | 30074 | 40 | 67 | 0 | 1 | 0 |
| 74 | 30075 | 40 | 11 | 0 | 0 | 0 |
| 75 | 30076 | 40 | 14 | 0 | 0 | 0 |
| 76 | 30077 | 40 | 31 | 1 | 1 | 0 |
| 77 | 30078 | 40 | 34 | 1 | 1 | 0 |
| 78 | 30079 | 40 | 23 | 0 | 1 | 0 |
| 79 | 30080 | 40 | 67 | 4 | 0 | 0 |
| 80 | 30081 | 40 | 21 | 0 | 1 | 0 |
| 81 | 30082 | 40 | 9 | 0 | 0 | 0 |
| 82 | 30083 | 40 | 41 | 1 | 0 | 0 |
| 83 | 30084 | 40 | 5 | 0 | 2 | 0 |
| 84 | 30085 | 40 | 37 | 1 | 1 | 0 |
| 85 | 30086 | 40 | 6 | 0 | 0 | 0 |
| 86 | 30087 | 40 | 41 | 1 | 1 | 0 |
| 87 | 30088 | 40 | 83 | 3 | 0 | 0 |
| 88 | 30089 | 40 | 48 | 2 | 2 | 0 |
| 89 | 30090 | 40 | 46 | 2 | 0 | 1 |
| 90 | 30091 | 40 | 25 | 0 | 3 | 0 |
| 91 | 30092 | 40 | 75 | 6 | 1 | 0 |
| 92 | 30093 | 40 | 22 | 1 | 1 | 0 |
| 93 | 30094 | 40 | 25 | 0 | 1 | 0 |
| 94 | 30095 | 40 | 12 | 0 | 1 | 0 |
| 95 | 30096 | 40 | 23 | 0 | 1 | 0 |
| 96 | 30097 | 40 | 12 | 0 | 1 | 0 |
| 97 | 30098 | 40 | 27 | 0 | 2 | 0 |
| 98 | 30099 | 40 | 39 | 4 | 0 | 0 |
| 99 | 30100 | 40 | 6 | 0 | 1 | 0 |
| 100 | 30101 | 40 | 42 | 1 | 1 | 0 |
| 101 | 30102 | 40 | 9 | 0 | 0 | 0 |
| 102 | 30103 | 40 | 75 | 3 | 0 | 0 |
| 103 | 30104 | 40 | 69 | 5 | 1 | 0 |
| 104 | 30105 | 40 | 7 | 0 | 0 | 0 |
| 105 | 30106 | 40 | 22 | 0 | 1 | 0 |
| 106 | 30107 | 40 | 17 | 0 | 0 | 0 |
| 107 | 30108 | 40 | 50 | 1 | 0 | 0 |
| 108 | 30109 | 40 | 2 | 0 | 1 | 0 |
| 109 | 30110 | 40 | 26 | 1 | 0 | 0 |
| 110 | 30111 | 40 | 53 | 0 | 0 | 0 |
| 111 | 30112 | 40 | 49 | 2 | 1 | 0 |
| 112 | 30113 | 40 | 33 | 1 | 0 | 0 |
| 113 | 30114 | 40 | 37 | 1 | 1 | 0 |
| 114 | 30115 | 40 | 86 | 5 | 0 | 0 |
| 115 | 30116 | 40 | 24 | 1 | 1 | 0 |
| 116 | 30117 | 40 | 23 | 0 | 0 | 0 |
| 117 | 30118 | 40 | 65 | 1 | 2 | 0 |
| 118 | 30119 | 40 | 78 | 4 | 1 | 0 |
| 119 | 30120 | 40 | 48 | 3 | 0 | 0 |
| 120 | 30121 | 40 | 52 | 1 | 2 | 0 |
| 121 | 30122 | 40 | 35 | 2 | 1 | 0 |
| 122 | 30123 | 40 | 43 | 0 | 0 | 0 |
| 123 | 30124 | 40 | 26 | 1 | 1 | 0 |
| 124 | 30125 | 40 | 41 | 2 | 0 | 0 |
| 125 | 30126 | 40 | 33 | 0 | 0 | 0 |
| 126 | 30127 | 40 | 23 | 0 | 1 | 0 |
| 127 | 30128 | 40 | 6 | 0 | 0 | 0 |
| 128 | 30129 | 40 | 27 | 0 | 3 | 0 |
| 129 | 30130 | 40 | 3 | 0 | 1 | 0 |
| 130 | 30131 | 40 | 21 | 1 | 0 | 0 |
| 131 | 30132 | 40 | 7 | 0 | 0 | 0 |
| 132 | 30133 | 40 | 15 | 0 | 3 | 0 |
| 133 | 30134 | 40 | 40 | 0 | 2 | 0 |
| 134 | 30135 | 40 | 47 | 1 | 0 | 0 |
| 135 | 30136 | 40 | 42 | 2 | 1 | 0 |
| 136 | 30137 | 40 | 53 | 5 | 2 | 0 |
| 137 | 30138 | 40 | 7 | 0 | 0 | 0 |
| 138 | 30139 | 40 | 27 | 0 | 0 | 0 |
| 139 | 30140 | 40 | 16 | 0 | 3 | 0 |
| 140 | 30141 | 40 | 15 | 0 | 1 | 0 |
| 141 | 30142 | 40 | 46 | 1 | 0 | 0 |
| 142 | 30143 | 40 | 38 | 3 | 1 | 1 |
| 143 | 30144 | 40 | 43 | 5 | 2 | 0 |
| 144 | 30145 | 40 | 23 | 0 | 1 | 0 |
| 145 | 30146 | 40 | 31 | 1 | 1 | 0 |
| 146 | 30147 | 40 | 33 | 1 | 1 | 0 |
| 147 | 30148 | 40 | 47 | 2 | 1 | 0 |
| 148 | 30149 | 40 | 32 | 1 | 1 | 0 |
| 149 | 30150 | 40 | 17 | 0 | 0 | 0 |
| 150 | 30151 | 40 | 32 | 3 | 0 | 0 |
| 151 | 30152 | 40 | 10 | 1 | 1 | 0 |
| 152 | 30153 | 40 | 50 | 3 | 0 | 0 |
| 153 | 30154 | 40 | 31 | 0 | 2 | 0 |
| 154 | 30155 | 40 | 37 | 5 | 1 | 1 |
| 155 | 30156 | 40 | 38 | 2 | 0 | 0 |
| 156 | 30157 | 40 | 19 | 0 | 0 | 0 |
| 157 | 30158 | 40 | 24 | 0 | 0 | 0 |
| 158 | 30159 | 40 | 0 | 0 | 0 | 0 |
| 159 | 30160 | 40 | 42 | 3 | 1 | 0 |
| 160 | 30161 | 40 | 48 | 4 | 0 | 1 |
| 161 | 30162 | 40 | 26 | 0 | 1 | 0 |
| 162 | 30163 | 40 | 43 | 0 | 0 | 0 |
| 163 | 30164 | 40 | 28 | 1 | 1 | 0 |
| 164 | 30165 | 40 | 14 | 0 | 2 | 0 |
| 165 | 30166 | 40 | 20 | 0 | 1 | 0 |
| 166 | 30167 | 40 | 59 | 3 | 1 | 0 |
| 167 | 30168 | 40 | 29 | 2 | 1 | 0 |
| 168 | 30169 | 40 | 38 | 3 | 1 | 0 |
| 169 | 30170 | 40 | 43 | 2 | 1 | 0 |
| 170 | 30171 | 40 | 6 | 0 | 0 | 0 |
| 171 | 30172 | 40 | 26 | 1 | 0 | 0 |
| 172 | 30173 | 40 | 24 | 0 | 1 | 0 |
| 173 | 30174 | 40 | 34 | 2 | 1 | 0 |
| 174 | 30175 | 40 | 32 | 1 | 2 | 0 |
| 175 | 30176 | 40 | 58 | 6 | 0 | 0 |
| 176 | 30177 | 40 | 75 | 3 | 1 | 0 |
| 177 | 30178 | 40 | 33 | 1 | 1 | 0 |
| 178 | 30179 | 40 | 12 | 0 | 2 | 0 |
| 179 | 30180 | 40 | 42 | 1 | 0 | 0 |
| 180 | 30181 | 40 | 61 | 4 | 1 | 0 |
| 181 | 30182 | 40 | 20 | 1 | 0 | 0 |
| 182 | 30183 | 40 | 7 | 0 | 0 | 0 |
| 183 | 30184 | 40 | 28 | 1 | 0 | 0 |
| 184 | 30185 | 40 | 30 | 2 | 0 | 0 |
| 185 | 30186 | 40 | 3 | 0 | 0 | 0 |
| 186 | 30187 | 40 | 50 | 2 | 0 | 0 |
| 187 | 30188 | 40 | 46 | 1 | 1 | 0 |
| 188 | 30189 | 40 | 17 | 0 | 0 | 0 |
| 189 | 30190 | 40 | 47 | 4 | 1 | 0 |
| 190 | 30191 | 40 | 35 | 1 | 0 | 0 |
| 191 | 30192 | 40 | 18 | 0 | 0 | 0 |
| 192 | 30193 | 40 | 2 | 0 | 2 | 0 |
| 193 | 30194 | 40 | 72 | 6 | 0 | 0 |
| 194 | 30195 | 40 | 9 | 0 | 1 | 0 |
| 195 | 30196 | 40 | 42 | 1 | 0 | 0 |
| 196 | 30197 | 40 | 50 | 6 | 2 | 1 |
| 197 | 30198 | 40 | 63 | 3 | 0 | 1 |
| 198 | 30199 | 40 | 16 | 0 | 2 | 0 |
| 199 | 30200 | 40 | 51 | 3 | 0 | 0 |
| 200 | 30201 | 40 | 26 | 1 | 0 | 0 |
| 201 | 30202 | 40 | 50 | 3 | 0 | 0 |
| 202 | 30203 | 40 | 25 | 1 | 2 | 0 |
| 203 | 30204 | 40 | 47 | 1 | 0 | 0 |
| 204 | 30205 | 40 | 56 | 3 | 1 | 0 |
| 205 | 30206 | 40 | 38 | 1 | 0 | 0 |
| 206 | 30207 | 40 | 51 | 0 | 3 | 0 |
| 207 | 30208 | 40 | 42 | 2 | 2 | 0 |
| 208 | 30209 | 40 | 13 | 0 | 0 | 0 |
| 209 | 30210 | 40 | 85 | 2 | 1 | 0 |
| 210 | 30211 | 40 | 5 | 0 | 3 | 0 |
| 211 | 30212 | 40 | 11 | 0 | 1 | 0 |
| 212 | 30213 | 40 | 49 | 0 | 0 | 0 |
| 213 | 30214 | 40 | 15 | 0 | 0 | 0 |
| 214 | 30215 | 40 | 49 | 3 | 1 | 0 |
| 215 | 30216 | 40 | 27 | 1 | 1 | 0 |
| 216 | 30217 | 40 | 13 | 0 | 0 | 0 |
| 217 | 30218 | 40 | 16 | 0 | 0 | 0 |
| 218 | 30219 | 40 | 38 | 3 | 1 | 0 |
| 219 | 30220 | 40 | 56 | 5 | 1 | 0 |
| 220 | 30221 | 40 | 32 | 1 | 0 | 0 |
| 221 | 30222 | 40 | 68 | 3 | 0 | 0 |
| 222 | 30223 | 40 | 54 | 4 | 1 | 1 |
| 223 | 30224 | 40 | 44 | 1 | 0 | 0 |
| 224 | 30225 | 40 | 73 | 3 | 2 | 0 |
| 225 | 30226 | 40 | 14 | 0 | 1 | 0 |
| 226 | 30227 | 40 | 28 | 0 | 0 | 0 |
| 227 | 30228 | 40 | 63 | 5 | 0 | 0 |
| 228 | 30229 | 40 | 43 | 0 | 0 | 0 |
| 229 | 30230 | 40 | 22 | 1 | 1 | 0 |
| 230 | 30231 | 40 | 25 | 0 | 0 | 0 |
| 231 | 30232 | 40 | 66 | 2 | 0 | 0 |
| 232 | 30233 | 40 | 23 | 0 | 0 | 0 |
| 233 | 30234 | 40 | 45 | 1 | 0 | 0 |
| 234 | 30235 | 40 | 7 | 0 | 1 | 0 |
| 235 | 30236 | 40 | 9 | 0 | 0 | 0 |
| 236 | 30237 | 40 | 66 | 1 | 0 | 0 |
| 237 | 30238 | 40 | 38 | 2 | 2 | 0 |
| 238 | 30239 | 40 | 0 | 0 | 0 | 0 |
| 239 | 30240 | 40 | 63 | 3 | 0 | 0 |
| 240 | 30241 | 40 | 57 | 3 | 0 | 0 |
| 241 | 30242 | 40 | 13 | 1 | 0 | 0 |
| 242 | 30243 | 40 | 23 | 2 | 0 | 0 |
| 243 | 30244 | 40 | 14 | 0 | 0 | 0 |
| 244 | 30245 | 40 | 30 | 1 | 2 | 0 |
| 245 | 30246 | 40 | 29 | 1 | 1 | 0 |
| 246 | 30247 | 40 | 2 | 0 | 0 | 0 |
| 247 | 30248 | 40 | 3 | 0 | 0 | 0 |
| 248 | 30249 | 40 | 13 | 0 | 0 | 0 |
| 249 | 30250 | 40 | 59 | 4 | 0 | 0 |
| 250 | 30251 | 40 | 3 | 0 | 1 | 0 |
| 251 | 30252 | 40 | 31 | 0 | 0 | 0 |
| 252 | 30253 | 40 | 11 | 0 | 1 | 0 |
| 253 | 30254 | 40 | 20 | 1 | 0 | 0 |
| 254 | 30255 | 40 | 55 | 2 | 2 | 0 |
| 255 | 30256 | 40 | 30 | 0 | 3 | 0 |
| 256 | 30257 | 40 | 57 | 3 | 0 | 0 |
| 257 | 30258 | 40 | 16 | 0 | 1 | 0 |
| 258 | 30259 | 40 | 84 | 5 | 0 | 0 |
| 259 | 30260 | 40 | 40 | 2 | 0 | 0 |
| 260 | 30261 | 40 | 27 | 0 | 0 | 0 |
| 261 | 30262 | 40 | 10 | 0 | 0 | 0 |
| 262 | 30263 | 40 | 42 | 5 | 1 | 0 |
| 263 | 30264 | 40 | 53 | 2 | 0 | 0 |
| 264 | 30265 | 40 | 9 | 0 | 0 | 0 |
| 265 | 30266 | 40 | 19 | 0 | 1 | 0 |
| 266 | 30267 | 40 | 66 | 5 | 0 | 0 |
| 267 | 30268 | 40 | 41 | 1 | 2 | 0 |
| 268 | 30269 | 40 | 55 | 1 | 0 | 0 |
| 269 | 30270 | 40 | 5 | 0 | 0 | 0 |
| 270 | 30271 | 40 | 46 | 4 | 2 | 0 |
| 271 | 30272 | 40 | 15 | 1 | 1 | 0 |
| 272 | 30273 | 40 | 62 | 1 | 0 | 0 |
| 273 | 30274 | 40 | 50 | 1 | 2 | 0 |
| 274 | 30275 | 40 | 34 | 0 | 0 | 0 |
| 275 | 30276 | 40 | 45 | 1 | 0 | 0 |
| 276 | 30277 | 40 | 48 | 1 | 0 | 0 |
| 277 | 30278 | 40 | 51 | 2 | 2 | 0 |
| 278 | 30279 | 40 | 16 | 0 | 0 | 0 |
| 279 | 30280 | 40 | 33 | 3 | 3 | 0 |
| 280 | 30281 | 40 | 54 | 2 | 1 | 0 |
| 281 | 30282 | 40 | 37 | 1 | 1 | 0 |
| 282 | 30283 | 40 | 41 | 2 | 2 | 0 |
| 283 | 30284 | 40 | 21 | 0 | 0 | 0 |
| 284 | 30285 | 40 | 38 | 1 | 1 | 0 |
| 285 | 30286 | 40 | 24 | 0 | 0 | 0 |
| 286 | 30287 | 40 | 31 | 2 | 0 | 0 |
| 287 | 30288 | 40 | 18 | 0 | 2 | 0 |
| 288 | 30289 | 40 | 86 | 5 | 0 | 0 |
| 289 | 30290 | 40 | 48 | 3 | 0 | 0 |
| 290 | 30291 | 40 | 30 | 1 | 0 | 0 |
| 291 | 30292 | 40 | 36 | 0 | 0 | 0 |
| 292 | 30293 | 40 | 17 | 0 | 1 | 0 |
| 293 | 30294 | 40 | 79 | 2 | 1 | 0 |
| 294 | 30295 | 40 | 0 | 0 | 1 | 0 |
| 295 | 30296 | 40 | 34 | 3 | 0 | 0 |
| 296 | 30297 | 40 | 20 | 3 | 1 | 0 |
| 297 | 30298 | 40 | 6 | 0 | 3 | 0 |
| 298 | 30299 | 40 | 43 | 4 | 1 | 1 |
| 299 | 30300 | 40 | 45 | 3 | 1 | 1 |
| 300 | 30301 | 40 | 26 | 0 | 1 | 0 |
| 301 | 30302 | 40 | 74 | 1 | 1 | 0 |
| 302 | 30303 | 40 | 51 | 3 | 1 | 0 |
| 303 | 30304 | 40 | 50 | 5 | 0 | 1 |
| 304 | 30305 | 40 | 61 | 0 | 0 | 0 |
| 305 | 30306 | 40 | 30 | 0 | 0 | 0 |
| 306 | 30307 | 40 | 41 | 1 | 1 | 0 |
| 307 | 30308 | 40 | 19 | 0 | 1 | 0 |
| 308 | 30309 | 40 | 42 | 5 | 1 | 0 |
| 309 | 30310 | 40 | 50 | 3 | 1 | 0 |
| 310 | 30311 | 40 | 26 | 1 | 0 | 0 |
| 311 | 30312 | 40 | 7 | 0 | 0 | 0 |
| 312 | 30313 | 40 | 28 | 2 | 1 | 0 |
| 313 | 30314 | 40 | 3 | 0 | 0 | 0 |
| 314 | 30315 | 40 | 41 | 2 | 1 | 0 |
| 315 | 30316 | 40 | 35 | 2 | 2 | 0 |
| 316 | 30317 | 40 | 16 | 0 | 1 | 0 |
| 317 | 30318 | 40 | 23 | 0 | 0 | 0 |
| 318 | 30319 | 40 | 14 | 0 | 1 | 0 |
| 319 | 30320 | 40 | 8 | 0 | 1 | 0 |
| 320 | 30321 | 40 | 47 | 0 | 1 | 0 |
| 321 | 30322 | 40 | 22 | 0 | 0 | 0 |
| 322 | 30323 | 40 | 52 | 3 | 1 | 0 |
| 323 | 30324 | 40 | 68 | 2 | 2 | 0 |
| 324 | 30325 | 40 | 32 | 0 | 1 | 0 |
| 325 | 30326 | 40 | 17 | 0 | 0 | 0 |
| 326 | 30327 | 40 | 45 | 3 | 1 | 0 |
| 327 | 30328 | 40 | 37 | 2 | 1 | 0 |
| 328 | 30329 | 40 | 56 | 3 | 1 | 0 |
| 329 | 30330 | 40 | 8 | 0 | 0 | 0 |
| 330 | 30331 | 40 | 38 | 0 | 1 | 0 |
| 331 | 30332 | 40 | 67 | 2 | 1 | 0 |
| 332 | 30333 | 40 | 72 | 7 | 0 | 0 |
| 333 | 30334 | 40 | 8 | 0 | 1 | 0 |
| 334 | 30335 | 40 | 11 | 0 | 1 | 0 |
| 335 | 30336 | 40 | 9 | 0 | 1 | 0 |
| 336 | 30337 | 40 | 10 | 0 | 0 | 0 |
| 337 | 30338 | 40 | 23 | 1 | 0 | 0 |
| 338 | 30339 | 40 | 56 | 2 | 1 | 0 |
| 339 | 30340 | 40 | 61 | 2 | 0 | 0 |
| 340 | 30341 | 40 | 13 | 0 | 0 | 0 |
| 341 | 30342 | 40 | 15 | 0 | 0 | 0 |
| 342 | 30343 | 40 | 12 | 0 | 1 | 0 |
| 343 | 30344 | 40 | 16 | 0 | 0 | 0 |
| 344 | 30345 | 40 | 50 | 1 | 0 | 0 |
| 345 | 30346 | 40 | 18 | 0 | 1 | 0 |
| 346 | 30347 | 40 | 54 | 1 | 2 | 0 |
| 347 | 30348 | 40 | 27 | 0 | 3 | 0 |
| 348 | 30349 | 40 | 17 | 0 | 0 | 0 |
| 349 | 30350 | 40 | 47 | 2 | 3 | 0 |
| 350 | 30351 | 40 | 49 | 1 | 1 | 0 |
| 351 | 30352 | 40 | 8 | 0 | 0 | 0 |
| 352 | 30353 | 40 | 19 | 0 | 0 | 0 |
| 353 | 30354 | 40 | 32 | 0 | 1 | 0 |
| 354 | 30355 | 40 | 30 | 1 | 1 | 0 |
| 355 | 30356 | 40 | 57 | 3 | 0 | 0 |
| 356 | 30357 | 40 | 3 | 0 | 0 | 0 |
| 357 | 30358 | 40 | 59 | 3 | 0 | 0 |
| 358 | 30359 | 40 | 11 | 0 | 1 | 0 |
| 359 | 30360 | 40 | 25 | 1 | 0 | 0 |
| 360 | 30361 | 40 | 19 | 0 | 0 | 0 |
| 361 | 30362 | 40 | 26 | 1 | 1 | 0 |
| 362 | 30363 | 40 | 40 | 2 | 0 | 0 |
| 363 | 30364 | 40 | 35 | 1 | 0 | 0 |
| 364 | 30365 | 40 | 29 | 0 | 1 | 0 |
| 365 | 30366 | 40 | 31 | 1 | 1 | 0 |
| 366 | 30367 | 40 | 5 | 1 | 0 | 0 |
| 367 | 30368 | 40 | 44 | 0 | 0 | 0 |
| 368 | 30369 | 40 | 58 | 4 | 1 | 1 |
| 369 | 30370 | 40 | 47 | 1 | 1 | 0 |
| 370 | 30371 | 40 | 68 | 2 | 3 | 0 |
| 371 | 30372 | 40 | 17 | 1 | 0 | 0 |
| 372 | 30373 | 40 | 46 | 2 | 1 | 0 |
| 373 | 30374 | 40 | 28 | 0 | 0 | 0 |
| 374 | 30375 | 40 | 36 | 1 | 1 | 0 |
| 375 | 30376 | 40 | 70 | 5 | 0 | 0 |
| 376 | 30377 | 40 | 71 | 4 | 0 | 1 |
| 377 | 30378 | 40 | 7 | 0 | 0 | 0 |
| 378 | 30379 | 40 | 2 | 0 | 0 | 0 |
| 379 | 30380 | 40 | 18 | 0 | 0 | 0 |
| 380 | 30381 | 40 | 18 | 1 | 2 | 0 |
| 381 | 30382 | 40 | 22 | 0 | 2 | 0 |
| 382 | 30383 | 40 | 22 | 0 | 2 | 0 |
| 383 | 30384 | 40 | 13 | 0 | 0 | 0 |
| 384 | 30385 | 40 | 49 | 2 | 1 | 0 |
| 385 | 30386 | 40 | 41 | 3 | 0 | 0 |
| 386 | 30387 | 40 | 33 | 2 | 0 | 0 |
| 387 | 30388 | 40 | 40 | 0 | 3 | 0 |
| 388 | 30389 | 40 | 25 | 0 | 0 | 0 |
| 389 | 30390 | 40 | 43 | 2 | 1 | 0 |
| 390 | 30391 | 40 | 40 | 0 | 2 | 0 |
| 391 | 30392 | 40 | 44 | 1 | 0 | 0 |
| 392 | 30393 | 40 | 19 | 0 | 2 | 0 |
| 393 | 30394 | 40 | 49 | 2 | 1 | 1 |
| 394 | 30395 | 40 | 10 | 0 | 1 | 0 |
| 395 | 30396 | 40 | 30 | 0 | 1 | 0 |
| 396 | 30397 | 40 | 29 | 1 | 0 | 0 |
| 397 | 30398 | 40 | 23 | 0 | 0 | 0 |
| 398 | 30399 | 40 | 55 | 3 | 0 | 0 |
| 399 | 30400 | 40 | 40 | 1 | 1 | 0 |
| 400 | 30401 | 40 | 84 | 4 | 0 | 0 |
| 401 | 30402 | 40 | 4 | 0 | 0 | 0 |
| 402 | 30403 | 40 | 60 | 1 | 0 | 0 |
| 403 | 30404 | 40 | 20 | 0 | 0 | 0 |
| 404 | 30405 | 40 | 32 | 0 | 1 | 0 |
| 405 | 30406 | 40 | 40 | 2 | 1 | 0 |
| 406 | 30407 | 40 | 6 | 0 | 0 | 0 |
| 407 | 30408 | 40 | 46 | 2 | 0 | 0 |
| 408 | 30409 | 40 | 24 | 0 | 0 | 0 |
| 409 | 30410 | 40 | 13 | 0 | 0 | 0 |
| 410 | 30411 | 40 | 28 | 2 | 2 | 0 |
| 411 | 30412 | 40 | 10 | 0 | 2 | 0 |
| 412 | 30413 | 40 | 29 | 0 | 1 | 0 |
| 413 | 30414 | 40 | 20 | 0 | 0 | 0 |
| 414 | 30415 | 40 | 40 | 2 | 1 | 0 |
| 415 | 30416 | 40 | 56 | 0 | 0 | 0 |
| 416 | 30417 | 40 | 22 | 2 | 3 | 1 |
| 417 | 30418 | 40 | 35 | 1 | 4 | 0 |
| 418 | 30419 | 40 | 26 | 1 | 1 | 0 |
| 419 | 30420 | 40 | 33 | 1 | 1 | 0 |
| 420 | 30421 | 40 | 30 | 2 | 1 | 0 |
| 421 | 30422 | 40 | 16 | 0 | 1 | 0 |
| 422 | 30423 | 40 | 16 | 0 | 1 | 0 |
| 423 | 30424 | 40 | 10 | 0 | 0 | 0 |
| 424 | 30425 | 40 | 41 | 2 | 0 | 0 |
| 425 | 30426 | 40 | 25 | 0 | 0 | 0 |
| 426 | 30427 | 40 | 2 | 0 | 0 | 0 |
| 427 | 30428 | 40 | 9 | 0 | 0 | 0 |
| 428 | 30429 | 40 | 33 | 1 | 1 | 0 |
| 429 | 30430 | 40 | 44 | 1 | 1 | 0 |
| 430 | 30431 | 40 | 12 | 0 | 1 | 0 |
| 431 | 30432 | 40 | 62 | 3 | 1 | 0 |
| 432 | 30433 | 40 | 71 | 3 | 1 | 0 |
| 433 | 30434 | 40 | 1 | 0 | 0 | 0 |
| 434 | 30435 | 40 | 46 | 0 | 0 | 0 |
| 435 | 30436 | 40 | 55 | 2 | 0 | 0 |
| 436 | 30437 | 40 | 17 | 0 | 1 | 0 |
| 437 | 30438 | 40 | 42 | 3 | 0 | 0 |
| 438 | 30439 | 40 | 38 | 1 | 0 | 0 |
| 439 | 30440 | 40 | 71 | 3 | 1 | 0 |
| 440 | 30441 | 40 | 45 | 2 | 1 | 0 |
| 441 | 30442 | 40 | 42 | 0 | 0 | 0 |
| 442 | 30443 | 40 | 19 | 0 | 2 | 0 |
| 443 | 30444 | 40 | 51 | 3 | 0 | 0 |
| 444 | 30445 | 40 | 49 | 2 | 1 | 0 |
| 445 | 30446 | 40 | 52 | 3 | 1 | 0 |
| 446 | 30447 | 40 | 37 | 2 | 1 | 0 |
| 447 | 30448 | 40 | 18 | 0 | 0 | 0 |
| 448 | 30449 | 40 | 34 | 2 | 1 | 0 |
| 449 | 30450 | 40 | 51 | 4 | 0 | 0 |
| 450 | 30451 | 40 | 34 | 2 | 0 | 0 |
| 451 | 30452 | 40 | 13 | 0 | 0 | 0 |
| 452 | 30453 | 40 | 30 | 1 | 1 | 0 |
| 453 | 30454 | 40 | 35 | 5 | 0 | 0 |
| 454 | 30455 | 40 | 27 | 0 | 0 | 0 |
| 455 | 30456 | 40 | 19 | 0 | 2 | 0 |
| 456 | 30457 | 40 | 36 | 1 | 2 | 0 |
| 457 | 30458 | 40 | 53 | 4 | 0 | 0 |
| 458 | 30459 | 40 | 34 | 1 | 1 | 0 |
| 459 | 30460 | 40 | 24 | 1 | 0 | 0 |
| 460 | 30461 | 40 | 11 | 0 | 3 | 0 |
| 461 | 30462 | 40 | 63 | 2 | 1 | 0 |
| 462 | 30463 | 40 | 31 | 0 | 0 | 0 |
| 463 | 30464 | 40 | 56 | 4 | 1 | 0 |
| 464 | 30465 | 40 | 10 | 0 | 0 | 0 |
| 465 | 30466 | 40 | 24 | 0 | 1 | 0 |
| 466 | 30467 | 40 | 16 | 0 | 0 | 0 |
| 467 | 30468 | 40 | 10 | 0 | 0 | 0 |
| 468 | 30469 | 40 | 7 | 0 | 0 | 0 |
| 469 | 30470 | 40 | 41 | 2 | 1 | 0 |
| 470 | 30471 | 40 | 27 | 1 | 0 | 0 |
| 471 | 30472 | 40 | 44 | 2 | 1 | 0 |
| 472 | 30473 | 40 | 58 | 6 | 0 | 0 |
| 473 | 30474 | 40 | 46 | 1 | 2 | 0 |
| 474 | 30475 | 40 | 43 | 1 | 0 | 0 |
| 475 | 30476 | 40 | 89 | 2 | 0 | 0 |
| 476 | 30477 | 40 | 33 | 1 | 0 | 0 |
| 477 | 30478 | 40 | 22 | 0 | 0 | 0 |
| 478 | 30479 | 40 | 30 | 0 | 0 | 0 |
| 479 | 30480 | 40 | 49 | 0 | 1 | 0 |
| 480 | 30481 | 40 | 39 | 1 | 1 | 0 |
| 481 | 30482 | 40 | 48 | 2 | 2 | 0 |
| 482 | 30483 | 40 | 7 | 0 | 1 | 0 |
| 483 | 30484 | 40 | 50 | 3 | 0 | 0 |
| 484 | 30485 | 40 | 41 | 0 | 0 | 0 |
| 485 | 30486 | 40 | 38 | 0 | 2 | 0 |
| 486 | 30487 | 40 | 20 | 0 | 0 | 0 |
| 487 | 30488 | 40 | 44 | 0 | 2 | 0 |
| 488 | 30489 | 40 | 48 | 0 | 2 | 0 |
| 489 | 30490 | 40 | 75 | 4 | 1 | 0 |
| 490 | 30491 | 40 | 27 | 1 | 1 | 0 |
| 491 | 30492 | 40 | 23 | 1 | 5 | 0 |
| 492 | 30493 | 40 | 22 | 0 | 0 | 0 |
| 493 | 30494 | 40 | 56 | 1 | 1 | 0 |
| 494 | 30495 | 40 | 10 | 0 | 1 | 0 |
| 495 | 30496 | 40 | 17 | 0 | 0 | 0 |
| 496 | 30497 | 40 | 24 | 0 | 1 | 0 |
| 497 | 30498 | 40 | 33 | 2 | 1 | 0 |
| 498 | 30499 | 40 | 26 | 0 | 0 | 0 |
| 499 | 30500 | 40 | 36 | 1 | 1 | 0 |
| 500 | 30501 | 40 | 25 | 0 | 1 | 0 |
| 501 | 30502 | 40 | 43 | 1 | 3 | 0 |
| 502 | 30503 | 40 | 75 | 3 | 0 | 0 |
| 503 | 30504 | 40 | 11 | 0 | 0 | 0 |
| 504 | 30505 | 40 | 39 | 2 | 0 | 0 |
| 505 | 30506 | 40 | 20 | 0 | 2 | 0 |
| 506 | 30507 | 40 | 26 | 1 | 0 | 0 |
| 507 | 30508 | 40 | 13 | 0 | 1 | 0 |
| 508 | 30509 | 40 | 46 | 3 | 3 | 0 |
| 509 | 30510 | 40 | 22 | 0 | 1 | 0 |
| 510 | 30511 | 40 | 44 | 1 | 0 | 0 |
| 511 | 30512 | 40 | 43 | 1 | 2 | 1 |
| 512 | 30513 | 40 | 22 | 1 | 1 | 0 |
| 513 | 30514 | 40 | 31 | 2 | 1 | 0 |
| 514 | 30515 | 40 | 53 | 1 | 0 | 0 |
| 515 | 30516 | 40 | 36 | 1 | 0 | 0 |
| 516 | 30517 | 40 | 76 | 6 | 0 | 0 |
| 517 | 30518 | 40 | 33 | 5 | 1 | 1 |
| 518 | 30519 | 40 | 21 | 0 | 0 | 0 |
| 519 | 30520 | 40 | 8 | 0 | 0 | 0 |
| 520 | 30521 | 40 | 23 | 1 | 1 | 0 |
| 521 | 30522 | 40 | 70 | 3 | 0 | 0 |
| 522 | 30523 | 40 | 8 | 0 | 0 | 0 |
| 523 | 30524 | 40 | 33 | 1 | 0 | 0 |
| 524 | 30525 | 40 | 81 | 3 | 1 | 0 |
| 525 | 30526 | 40 | 26 | 0 | 0 | 0 |
| 526 | 30527 | 40 | 49 | 3 | 0 | 0 |
| 527 | 30528 | 40 | 50 | 2 | 4 | 0 |
| 528 | 30529 | 40 | 55 | 2 | 1 | 0 |
| 529 | 30530 | 40 | 38 | 0 | 2 | 0 |
| 530 | 30531 | 40 | 17 | 0 | 0 | 0 |
| 531 | 30532 | 40 | 4 | 0 | 0 | 0 |
| 532 | 30533 | 40 | 18 | 0 | 0 | 0 |
| 533 | 30534 | 40 | 23 | 0 | 0 | 0 |
| 534 | 30535 | 40 | 75 | 3 | 0 | 0 |
| 535 | 30536 | 40 | 22 | 0 | 0 | 0 |
| 536 | 30537 | 40 | 4 | 0 | 0 | 0 |
| 537 | 30538 | 40 | 24 | 1 | 1 | 0 |
| 538 | 30539 | 40 | 70 | 3 | 0 | 1 |
| 539 | 30540 | 40 | 39 | 0 | 1 | 0 |
| 540 | 30541 | 40 | 52 | 4 | 0 | 0 |
| 541 | 30542 | 40 | 7 | 0 | 1 | 0 |
| 542 | 30543 | 40 | 27 | 2 | 2 | 0 |
| 543 | 30544 | 40 | 69 | 2 | 0 | 0 |
| 544 | 30545 | 40 | 62 | 4 | 0 | 0 |
| 545 | 30546 | 40 | 34 | 0 | 2 | 0 |
| 546 | 30547 | 40 | 52 | 5 | 2 | 0 |
| 547 | 30548 | 40 | 9 | 0 | 0 | 0 |
| 548 | 30549 | 40 | 91 | 3 | 0 | 0 |
| 549 | 30550 | 40 | 14 | 1 | 1 | 0 |
| 550 | 30551 | 40 | 18 | 1 | 2 | 0 |
| 551 | 30552 | 40 | 23 | 0 | 1 | 0 |
| 552 | 30553 | 40 | 3 | 0 | 0 | 0 |
| 553 | 30554 | 40 | 51 | 2 | 0 | 0 |
| 554 | 30555 | 40 | 12 | 0 | 0 | 0 |
| 555 | 30556 | 40 | 34 | 1 | 1 | 0 |
| 556 | 30557 | 40 | 33 | 1 | 1 | 0 |
| 557 | 30558 | 40 | 20 | 0 | 1 | 0 |
| 558 | 30559 | 40 | 61 | 6 | 0 | 1 |
| 559 | 30560 | 40 | 11 | 0 | 0 | 0 |
| 560 | 30561 | 40 | 39 | 1 | 0 | 0 |
| 561 | 30562 | 40 | 35 | 1 | 1 | 0 |
| 562 | 30563 | 40 | 33 | 1 | 0 | 0 |
| 563 | 30564 | 40 | 94 | 3 | 1 | 0 |
| 564 | 30565 | 40 | 40 | 0 | 1 | 0 |
| 565 | 30566 | 40 | 54 | 5 | 1 | 0 |
| 566 | 30567 | 40 | 32 | 0 | 0 | 0 |
| 567 | 30568 | 40 | 57 | 3 | 1 | 0 |
| 568 | 30569 | 40 | 70 | 3 | 2 | 0 |
| 569 | 30570 | 40 | 35 | 2 | 0 | 0 |
| 570 | 30571 | 40 | 39 | 1 | 1 | 0 |
| 571 | 30572 | 40 | 43 | 2 | 2 | 0 |
| 572 | 30573 | 40 | 29 | 1 | 0 | 0 |
| 573 | 30574 | 40 | 26 | 1 | 1 | 0 |
| 574 | 30575 | 40 | 52 | 3 | 1 | 0 |
| 575 | 30576 | 40 | 31 | 0 | 1 | 0 |
| 576 | 30577 | 40 | 58 | 2 | 2 | 0 |
| 577 | 30578 | 40 | 38 | 1 | 1 | 0 |
| 578 | 30579 | 40 | 11 | 0 | 0 | 0 |
| 579 | 30580 | 40 | 63 | 3 | 1 | 0 |
| 580 | 30581 | 40 | 52 | 3 | 0 | 0 |
| 581 | 30582 | 40 | 21 | 1 | 0 | 0 |
| 582 | 30583 | 40 | 46 | 1 | 0 | 0 |
| 583 | 30584 | 40 | 23 | 0 | 1 | 0 |
| 584 | 30585 | 40 | 18 | 0 | 0 | 0 |
| 585 | 30586 | 40 | 55 | 4 | 2 | 0 |
| 586 | 30587 | 40 | 35 | 1 | 0 | 0 |
| 587 | 30588 | 40 | 10 | 0 | 0 | 0 |
| 588 | 30589 | 40 | 31 | 1 | 1 | 0 |
| 589 | 30590 | 40 | 21 | 1 | 0 | 0 |
| 590 | 30591 | 40 | 20 | 1 | 2 | 0 |
| 591 | 30592 | 40 | 32 | 1 | 2 | 0 |
| 592 | 30593 | 40 | 25 | 1 | 0 | 0 |
| 593 | 30594 | 40 | 35 | 2 | 1 | 0 |
| 594 | 30595 | 40 | 35 | 0 | 1 | 0 |
| 595 | 30596 | 40 | 54 | 2 | 0 | 0 |
| 596 | 30597 | 40 | 35 | 1 | 1 | 0 |
| 597 | 30598 | 40 | 20 | 0 | 1 | 0 |
| 598 | 30599 | 40 | 0 | 0 | 1 | 0 |
| 599 | 30600 | 40 | 60 | 2 | 1 | 0 |
| 600 | 30601 | 40 | 68 | 4 | 0 | 0 |
| 601 | 30602 | 40 | 20 | 0 | 1 | 0 |
| 602 | 30603 | 40 | 18 | 0 | 1 | 0 |
| 603 | 30604 | 40 | 34 | 0 | 2 | 0 |
| 604 | 30605 | 40 | 12 | 0 | 0 | 0 |
| 605 | 30606 | 40 | 64 | 4 | 0 | 0 |
| 606 | 30607 | 40 | 32 | 0 | 0 | 0 |
| 607 | 30608 | 40 | 49 | 3 | 0 | 0 |
| 608 | 30609 | 40 | 43 | 2 | 1 | 0 |
| 609 | 30610 | 40 | 38 | 1 | 2 | 0 |
| 610 | 30611 | 40 | 6 | 0 | 1 | 0 |
| 611 | 30612 | 40 | 51 | 1 | 0 | 0 |
| 612 | 30613 | 40 | 10 | 0 | 0 | 0 |
| 613 | 30614 | 40 | 7 | 1 | 0 | 0 |
| 614 | 30615 | 40 | 49 | 1 | 1 | 0 |
| 615 | 30616 | 40 | 79 | 3 | 1 | 0 |
| 616 | 30617 | 40 | 25 | 1 | 0 | 0 |
| 617 | 30618 | 40 | 9 | 1 | 1 | 0 |
| 618 | 30619 | 40 | 40 | 1 | 0 | 0 |
| 619 | 30620 | 40 | 24 | 0 | 1 | 0 |
| 620 | 30621 | 40 | 43 | 1 | 1 | 0 |
| 621 | 30622 | 40 | 39 | 1 | 2 | 0 |
| 622 | 30623 | 40 | 27 | 0 | 0 | 0 |
| 623 | 30624 | 40 | 6 | 0 | 0 | 0 |
| 624 | 30625 | 40 | 8 | 0 | 1 | 0 |
| 625 | 30626 | 40 | 6 | 0 | 0 | 0 |
| 626 | 30627 | 40 | 38 | 1 | 1 | 0 |
| 627 | 30628 | 40 | 20 | 2 | 1 | 0 |
| 628 | 30629 | 40 | 67 | 3 | 0 | 0 |
| 629 | 30630 | 40 | 28 | 1 | 2 | 0 |
| 630 | 30631 | 40 | 4 | 0 | 1 | 0 |
| 631 | 30632 | 40 | 87 | 7 | 0 | 0 |
| 632 | 30633 | 40 | 15 | 0 | 0 | 0 |
| 633 | 30634 | 40 | 29 | 2 | 0 | 0 |
| 634 | 30635 | 40 | 47 | 2 | 0 | 0 |
| 635 | 30636 | 40 | 49 | 5 | 2 | 0 |
| 636 | 30637 | 40 | 52 | 1 | 0 | 0 |
| 637 | 30638 | 40 | 53 | 1 | 0 | 0 |
| 638 | 30639 | 40 | 13 | 0 | 0 | 0 |
| 639 | 30640 | 40 | 58 | 3 | 0 | 0 |
| 640 | 30641 | 40 | 28 | 0 | 0 | 0 |
| 641 | 30642 | 40 | 58 | 2 | 2 | 1 |
| 642 | 30643 | 40 | 26 | 1 | 1 | 0 |
| 643 | 30644 | 40 | 12 | 0 | 0 | 0 |
| 644 | 30645 | 40 | 54 | 3 | 1 | 0 |
| 645 | 30646 | 40 | 27 | 1 | 0 | 0 |
| 646 | 30647 | 40 | 18 | 0 | 0 | 0 |
| 647 | 30648 | 40 | 33 | 1 | 0 | 0 |
| 648 | 30649 | 40 | 44 | 1 | 1 | 0 |
| 649 | 30650 | 40 | 34 | 3 | 0 | 0 |
| 650 | 30651 | 40 | 14 | 0 | 0 | 0 |
| 651 | 30652 | 40 | 57 | 1 | 0 | 0 |
| 652 | 30653 | 40 | 22 | 0 | 0 | 0 |
| 653 | 30654 | 40 | 31 | 0 | 4 | 0 |
| 654 | 30655 | 40 | 23 | 0 | 0 | 0 |
| 655 | 30656 | 40 | 66 | 7 | 1 | 0 |
| 656 | 30657 | 40 | 27 | 0 | 1 | 0 |
| 657 | 30658 | 40 | 61 | 3 | 1 | 0 |
| 658 | 30659 | 40 | 48 | 2 | 1 | 0 |
| 659 | 30660 | 40 | 40 | 2 | 0 | 0 |
| 660 | 30661 | 40 | 62 | 5 | 0 | 0 |
| 661 | 30662 | 40 | 21 | 0 | 3 | 0 |
| 662 | 30663 | 40 | 33 | 1 | 1 | 0 |
| 663 | 30664 | 40 | 55 | 4 | 1 | 0 |
| 664 | 30665 | 40 | 4 | 0 | 0 | 0 |
| 665 | 30666 | 40 | 84 | 4 | 1 | 0 |
| 666 | 30667 | 40 | 19 | 1 | 1 | 0 |
| 667 | 30668 | 40 | 69 | 4 | 0 | 0 |
| 668 | 30669 | 40 | 64 | 3 | 0 | 0 |
| 669 | 30670 | 40 | 31 | 1 | 0 | 0 |
| 670 | 30671 | 40 | 33 | 3 | 1 | 1 |
| 671 | 30672 | 40 | 22 | 1 | 1 | 0 |
| 672 | 30673 | 40 | 44 | 4 | 2 | 1 |
| 673 | 30674 | 40 | 29 | 0 | 2 | 0 |
| 674 | 30675 | 40 | 55 | 6 | 1 | 0 |
| 675 | 30676 | 40 | 59 | 2 | 1 | 0 |
| 676 | 30677 | 40 | 6 | 0 | 0 | 0 |
| 677 | 30678 | 40 | 21 | 1 | 0 | 0 |
| 678 | 30679 | 40 | 14 | 0 | 0 | 0 |
| 679 | 30680 | 40 | 6 | 0 | 0 | 0 |
| 680 | 30681 | 40 | 23 | 0 | 1 | 0 |
| 681 | 30682 | 40 | 12 | 0 | 1 | 0 |
| 682 | 30683 | 40 | 21 | 1 | 0 | 0 |
| 683 | 30684 | 40 | 33 | 2 | 1 | 0 |
| 684 | 30685 | 40 | 49 | 3 | 0 | 0 |
| 685 | 30686 | 40 | 41 | 4 | 0 | 0 |
| 686 | 30687 | 40 | 2 | 0 | 0 | 0 |
| 687 | 30688 | 40 | 48 | 3 | 1 | 0 |
| 688 | 30689 | 40 | 50 | 3 | 2 | 0 |
| 689 | 30690 | 40 | 38 | 2 | 2 | 0 |
| 690 | 30691 | 40 | 52 | 3 | 1 | 0 |
| 691 | 30692 | 40 | 0 | 0 | 0 | 0 |
| 692 | 30693 | 40 | 28 | 0 | 0 | 0 |
| 693 | 30694 | 40 | 42 | 1 | 0 | 0 |
| 694 | 30695 | 40 | 14 | 0 | 2 | 0 |
| 695 | 30696 | 40 | 29 | 2 | 1 | 1 |
| 696 | 30697 | 40 | 32 | 1 | 0 | 0 |
| 697 | 30698 | 40 | 10 | 0 | 0 | 0 |
| 698 | 30699 | 40 | 1 | 0 | 0 | 0 |
| 699 | 30700 | 40 | 17 | 0 | 1 | 0 |
| 700 | 30701 | 40 | 12 | 1 | 2 | 0 |
| 701 | 30702 | 40 | 59 | 3 | 1 | 0 |
| 702 | 30703 | 40 | 39 | 3 | 1 | 0 |
| 703 | 30704 | 40 | 41 | 3 | 2 | 0 |
| 704 | 30705 | 40 | 52 | 1 | 2 | 0 |
| 705 | 30706 | 40 | 26 | 1 | 1 | 0 |
| 706 | 30707 | 40 | 17 | 0 | 1 | 0 |
| 707 | 30708 | 40 | 31 | 2 | 2 | 0 |
| 708 | 30709 | 40 | 32 | 2 | 1 | 0 |
| 709 | 30710 | 40 | 2 | 0 | 0 | 0 |
| 710 | 30711 | 40 | 45 | 0 | 0 | 0 |
| 711 | 30712 | 40 | 12 | 0 | 2 | 0 |
| 712 | 30713 | 40 | 44 | 0 | 0 | 0 |
| 713 | 30714 | 40 | 116 | 8 | 0 | 0 |
| 714 | 30715 | 40 | 32 | 0 | 1 | 0 |
| 715 | 30716 | 40 | 33 | 2 | 1 | 0 |
| 716 | 30717 | 40 | 76 | 4 | 1 | 0 |
| 717 | 30718 | 40 | 26 | 0 | 0 | 0 |
| 718 | 30719 | 40 | 4 | 0 | 0 | 0 |
| 719 | 30720 | 40 | 24 | 0 | 1 | 0 |
| 720 | 30721 | 40 | 12 | 1 | 0 | 0 |
| 721 | 30722 | 40 | 51 | 4 | 0 | 0 |
| 722 | 30723 | 40 | 15 | 0 | 0 | 0 |
| 723 | 30724 | 40 | 54 | 2 | 0 | 0 |
| 724 | 30725 | 40 | 39 | 3 | 0 | 0 |
| 725 | 30726 | 40 | 45 | 3 | 0 | 0 |
| 726 | 30727 | 40 | 68 | 2 | 0 | 0 |
| 727 | 30728 | 40 | 37 | 1 | 0 | 0 |
| 728 | 30729 | 40 | 71 | 2 | 0 | 0 |
| 729 | 30730 | 40 | 16 | 1 | 0 | 0 |
| 730 | 30731 | 40 | 43 | 1 | 0 | 0 |
| 731 | 30732 | 40 | 11 | 0 | 0 | 0 |
| 732 | 30733 | 40 | 43 | 2 | 2 | 0 |
| 733 | 30734 | 40 | 6 | 0 | 2 | 0 |
| 734 | 30735 | 40 | 18 | 0 | 0 | 0 |
| 735 | 30736 | 40 | 37 | 1 | 2 | 0 |
| 736 | 30737 | 40 | 36 | 2 | 1 | 0 |
| 737 | 30738 | 40 | 30 | 0 | 0 | 0 |
| 738 | 30739 | 40 | 39 | 4 | 1 | 0 |
| 739 | 30740 | 40 | 27 | 0 | 1 | 0 |
| 740 | 30741 | 40 | 6 | 0 | 2 | 0 |
| 741 | 30742 | 40 | 21 | 0 | 2 | 0 |
| 742 | 30743 | 40 | 31 | 0 | 0 | 0 |
| 743 | 30744 | 40 | 43 | 2 | 1 | 0 |
| 744 | 30745 | 40 | 67 | 4 | 0 | 0 |
| 745 | 30746 | 40 | 16 | 0 | 1 | 0 |
| 746 | 30747 | 40 | 43 | 1 | 1 | 0 |
| 747 | 30748 | 40 | 46 | 2 | 0 | 0 |
| 748 | 30749 | 40 | 58 | 1 | 0 | 0 |
| 749 | 30750 | 40 | 43 | 3 | 0 | 0 |
| 750 | 30751 | 40 | 51 | 6 | 0 | 1 |
| 751 | 30752 | 40 | 8 | 0 | 0 | 0 |
| 752 | 30753 | 40 | 52 | 3 | 0 | 0 |
| 753 | 30754 | 40 | 40 | 2 | 0 | 0 |
| 754 | 30755 | 40 | 29 | 1 | 1 | 0 |
| 755 | 30756 | 40 | 43 | 2 | 0 | 0 |
| 756 | 30757 | 40 | 19 | 0 | 0 | 0 |
| 757 | 30758 | 40 | 33 | 1 | 0 | 0 |
| 758 | 30759 | 40 | 24 | 0 | 2 | 0 |
| 759 | 30760 | 40 | 67 | 5 | 1 | 0 |
| 760 | 30761 | 40 | 67 | 2 | 0 | 0 |
| 761 | 30762 | 40 | 81 | 7 | 2 | 0 |
| 762 | 30763 | 40 | 45 | 1 | 1 | 0 |
| 763 | 30764 | 40 | 23 | 1 | 0 | 0 |
| 764 | 30765 | 40 | 28 | 1 | 1 | 0 |
| 765 | 30766 | 40 | 2 | 0 | 0 | 0 |
| 766 | 30767 | 40 | 8 | 0 | 2 | 0 |
| 767 | 30768 | 40 | 18 | 0 | 0 | 0 |
| 768 | 30769 | 40 | 29 | 0 | 1 | 0 |
| 769 | 30770 | 40 | 8 | 0 | 0 | 0 |
| 770 | 30771 | 40 | 7 | 0 | 0 | 0 |
| 771 | 30772 | 40 | 23 | 0 | 2 | 0 |
| 772 | 30773 | 40 | 59 | 5 | 1 | 0 |
| 773 | 30774 | 40 | 21 | 0 | 1 | 0 |
| 774 | 30775 | 40 | 91 | 4 | 1 | 0 |
| 775 | 30776 | 40 | 40 | 0 | 0 | 0 |
| 776 | 30777 | 40 | 15 | 1 | 0 | 0 |
| 777 | 30778 | 40 | 47 | 0 | 0 | 0 |
| 778 | 30779 | 40 | 22 | 1 | 2 | 0 |
| 779 | 30780 | 40 | 32 | 0 | 2 | 0 |
| 780 | 30781 | 40 | 7 | 0 | 0 | 0 |
| 781 | 30782 | 40 | 43 | 1 | 1 | 0 |
| 782 | 30783 | 40 | 41 | 0 | 1 | 0 |
| 783 | 30784 | 40 | 4 | 0 | 1 | 0 |
| 784 | 30785 | 40 | 35 | 1 | 1 | 0 |
| 785 | 30786 | 40 | 43 | 0 | 0 | 0 |
| 786 | 30787 | 40 | 15 | 0 | 0 | 0 |
| 787 | 30788 | 40 | 58 | 3 | 0 | 0 |
| 788 | 30789 | 40 | 19 | 0 | 0 | 0 |
| 789 | 30790 | 40 | 26 | 1 | 1 | 0 |
| 790 | 30791 | 40 | 44 | 2 | 2 | 1 |
| 791 | 30792 | 40 | 39 | 2 | 0 | 0 |
| 792 | 30793 | 40 | 5 | 0 | 1 | 0 |
| 793 | 30794 | 40 | 17 | 0 | 2 | 0 |
| 794 | 30795 | 40 | 22 | 2 | 1 | 0 |
| 795 | 30796 | 40 | 19 | 0 | 1 | 0 |
| 796 | 30797 | 40 | 9 | 0 | 0 | 0 |
| 797 | 30798 | 40 | 21 | 0 | 0 | 0 |
| 798 | 30799 | 40 | 11 | 0 | 2 | 0 |
| 799 | 30800 | 40 | 36 | 1 | 0 | 0 |
| 800 | 30801 | 40 | 39 | 2 | 1 | 0 |
| 801 | 30802 | 40 | 55 | 3 | 0 | 0 |
| 802 | 30803 | 40 | 43 | 3 | 2 | 0 |
| 803 | 30804 | 40 | 15 | 0 | 0 | 0 |
| 804 | 30805 | 40 | 14 | 0 | 1 | 0 |
| 805 | 30806 | 40 | 66 | 4 | 2 | 0 |
| 806 | 30807 | 40 | 56 | 1 | 1 | 0 |
| 807 | 30808 | 40 | 3 | 0 | 0 | 0 |
| 808 | 30809 | 40 | 48 | 3 | 0 | 0 |
| 809 | 30810 | 40 | 24 | 0 | 1 | 0 |
| 810 | 30811 | 40 | 74 | 3 | 0 | 0 |
| 811 | 30812 | 40 | 6 | 0 | 0 | 0 |
| 812 | 30813 | 40 | 19 | 0 | 1 | 0 |
| 813 | 30814 | 40 | 70 | 7 | 0 | 0 |
| 814 | 30815 | 40 | 56 | 3 | 0 | 0 |
| 815 | 30816 | 40 | 37 | 0 | 1 | 0 |
| 816 | 30817 | 40 | 23 | 0 | 1 | 0 |
| 817 | 30818 | 40 | 49 | 2 | 1 | 0 |
| 818 | 30819 | 40 | 35 | 3 | 1 | 0 |
| 819 | 30820 | 40 | 14 | 0 | 1 | 0 |
| 820 | 30821 | 40 | 62 | 0 | 2 | 0 |
| 821 | 30822 | 40 | 31 | 0 | 0 | 0 |
| 822 | 30823 | 40 | 33 | 0 | 0 | 0 |
| 823 | 30824 | 40 | 16 | 0 | 0 | 0 |
| 824 | 30825 | 40 | 52 | 0 | 3 | 0 |
| 825 | 30826 | 40 | 58 | 4 | 0 | 0 |
| 826 | 30827 | 40 | 56 | 2 | 3 | 0 |
| 827 | 30828 | 40 | 32 | 0 | 1 | 0 |
| 828 | 30829 | 40 | 72 | 6 | 0 | 0 |
| 829 | 30830 | 40 | 56 | 3 | 0 | 0 |
| 830 | 30831 | 40 | 2 | 0 | 0 | 0 |
| 831 | 30832 | 40 | 43 | 2 | 1 | 0 |
| 832 | 30833 | 40 | 54 | 5 | 0 | 1 |
| 833 | 30834 | 40 | 67 | 3 | 1 | 0 |
| 834 | 30835 | 40 | 43 | 1 | 0 | 0 |
| 835 | 30836 | 40 | 6 | 0 | 1 | 0 |
| 836 | 30837 | 40 | 24 | 0 | 1 | 0 |
| 837 | 30838 | 40 | 56 | 5 | 0 | 1 |
| 838 | 30839 | 40 | 6 | 0 | 0 | 0 |
| 839 | 30840 | 40 | 49 | 2 | 0 | 0 |
| 840 | 30841 | 40 | 40 | 1 | 0 | 0 |
| 841 | 30842 | 40 | 32 | 1 | 0 | 0 |
| 842 | 30843 | 40 | 15 | 0 | 1 | 0 |
| 843 | 30844 | 40 | 55 | 4 | 0 | 0 |
| 844 | 30845 | 40 | 49 | 4 | 0 | 0 |
| 845 | 30846 | 40 | 45 | 1 | 0 | 0 |
| 846 | 30847 | 40 | 37 | 2 | 0 | 1 |
| 847 | 30848 | 40 | 39 | 2 | 0 | 0 |
| 848 | 30849 | 40 | 72 | 4 | 1 | 0 |
| 849 | 30850 | 40 | 15 | 0 | 1 | 0 |
| 850 | 30851 | 40 | 22 | 0 | 0 | 0 |
| 851 | 30852 | 40 | 28 | 0 | 1 | 0 |
| 852 | 30853 | 40 | 69 | 1 | 0 | 0 |
| 853 | 30854 | 40 | 10 | 0 | 0 | 0 |
| 854 | 30855 | 40 | 76 | 5 | 0 | 0 |
| 855 | 30856 | 40 | 22 | 0 | 0 | 0 |
| 856 | 30857 | 40 | 24 | 0 | 1 | 0 |
| 857 | 30858 | 40 | 61 | 4 | 0 | 0 |
| 858 | 30859 | 40 | 53 | 3 | 0 | 0 |
| 859 | 30860 | 40 | 35 | 4 | 0 | 0 |
| 860 | 30861 | 40 | 15 | 0 | 0 | 0 |
| 861 | 30862 | 40 | 12 | 1 | 2 | 0 |
| 862 | 30863 | 40 | 13 | 0 | 0 | 0 |
| 863 | 30864 | 40 | 66 | 2 | 0 | 0 |
| 864 | 30865 | 40 | 6 | 0 | 1 | 0 |
| 865 | 30866 | 40 | 89 | 5 | 0 | 0 |
| 866 | 30867 | 40 | 21 | 0 | 0 | 0 |
| 867 | 30868 | 40 | 20 | 0 | 0 | 0 |
| 868 | 30869 | 40 | 13 | 0 | 0 | 0 |
| 869 | 30870 | 40 | 83 | 3 | 0 | 0 |
| 870 | 30871 | 40 | 36 | 3 | 1 | 0 |
| 871 | 30872 | 40 | 42 | 3 | 0 | 0 |
| 872 | 30873 | 40 | 42 | 3 | 3 | 0 |
| 873 | 30874 | 40 | 33 | 2 | 1 | 0 |
| 874 | 30875 | 40 | 85 | 4 | 1 | 0 |
| 875 | 30876 | 40 | 23 | 1 | 0 | 0 |
| 876 | 30877 | 40 | 35 | 0 | 0 | 0 |
| 877 | 30878 | 40 | 45 | 1 | 2 | 0 |
| 878 | 30879 | 40 | 35 | 1 | 0 | 0 |
| 879 | 30880 | 40 | 12 | 0 | 0 | 0 |
| 880 | 30881 | 40 | 50 | 2 | 0 | 0 |
| 881 | 30882 | 40 | 13 | 0 | 0 | 0 |
| 882 | 30883 | 40 | 21 | 0 | 0 | 0 |
| 883 | 30884 | 40 | 33 | 1 | 1 | 0 |
| 884 | 30885 | 40 | 28 | 1 | 1 | 0 |
| 885 | 30886 | 40 | 22 | 0 | 1 | 0 |
| 886 | 30887 | 40 | 4 | 0 | 0 | 0 |
| 887 | 30888 | 40 | 30 | 0 | 1 | 0 |
| 888 | 30889 | 40 | 21 | 0 | 1 | 0 |
| 889 | 30890 | 40 | 14 | 0 | 0 | 0 |
| 890 | 30891 | 40 | 69 | 3 | 3 | 1 |
| 891 | 30892 | 40 | 39 | 3 | 0 | 0 |
| 892 | 30893 | 40 | 31 | 1 | 0 | 0 |
| 893 | 30894 | 40 | 36 | 0 | 2 | 0 |
| 894 | 30895 | 40 | 48 | 3 | 0 | 0 |
| 895 | 30896 | 40 | 81 | 5 | 1 | 0 |
| 896 | 30897 | 40 | 6 | 0 | 1 | 0 |
| 897 | 30898 | 40 | 7 | 0 | 2 | 0 |
| 898 | 30899 | 40 | 31 | 1 | 0 | 0 |
| 899 | 30900 | 40 | 53 | 5 | 2 | 0 |
| 900 | 30901 | 40 | 28 | 3 | 0 | 0 |
| 901 | 30902 | 40 | 27 | 1 | 0 | 0 |
| 902 | 30903 | 40 | 12 | 0 | 0 | 0 |
| 903 | 30904 | 40 | 10 | 0 | 0 | 0 |
| 904 | 30905 | 40 | 23 | 0 | 0 | 0 |
| 905 | 30906 | 40 | 16 | 0 | 0 | 0 |
| 906 | 30907 | 40 | 33 | 1 | 1 | 0 |
| 907 | 30908 | 40 | 9 | 0 | 0 | 0 |
| 908 | 30909 | 40 | 45 | 2 | 3 | 0 |
| 909 | 30910 | 40 | 31 | 0 | 1 | 0 |
| 910 | 30911 | 40 | 35 | 3 | 0 | 0 |
| 911 | 30912 | 40 | 27 | 1 | 0 | 0 |
| 912 | 30913 | 40 | 41 | 3 | 0 | 0 |
| 913 | 30914 | 40 | 85 | 3 | 0 | 0 |
| 914 | 30915 | 40 | 65 | 2 | 0 | 0 |
| 915 | 30916 | 40 | 15 | 0 | 1 | 0 |
| 916 | 30917 | 40 | 6 | 0 | 0 | 0 |
| 917 | 30918 | 40 | 15 | 0 | 1 | 0 |
| 918 | 30919 | 40 | 34 | 0 | 0 | 0 |
| 919 | 30920 | 40 | 34 | 1 | 1 | 0 |
| 920 | 30921 | 40 | 37 | 3 | 1 | 0 |
| 921 | 30922 | 40 | 50 | 2 | 0 | 0 |
| 922 | 30923 | 40 | 54 | 4 | 4 | 1 |
| 923 | 30924 | 40 | 0 | 0 | 0 | 0 |
| 924 | 30925 | 40 | 40 | 2 | 0 | 0 |
| 925 | 30926 | 40 | 41 | 1 | 0 | 0 |
| 926 | 30927 | 40 | 75 | 4 | 1 | 0 |
| 927 | 30928 | 40 | 33 | 1 | 1 | 0 |
| 928 | 30929 | 40 | 1 | 0 | 0 | 0 |
| 929 | 30930 | 40 | 58 | 6 | 1 | 1 |
| 930 | 30931 | 40 | 24 | 0 | 0 | 0 |
| 931 | 30932 | 40 | 56 | 3 | 0 | 0 |
| 932 | 30933 | 40 | 54 | 2 | 1 | 0 |
| 933 | 30934 | 40 | 69 | 3 | 1 | 0 |
| 934 | 30935 | 40 | 69 | 2 | 0 | 0 |
| 935 | 30936 | 40 | 17 | 0 | 0 | 0 |
| 936 | 30937 | 40 | 62 | 5 | 0 | 0 |
| 937 | 30938 | 40 | 28 | 2 | 1 | 0 |
| 938 | 30939 | 40 | 43 | 1 | 0 | 0 |
| 939 | 30940 | 40 | 6 | 0 | 0 | 0 |
| 940 | 30941 | 40 | 12 | 0 | 0 | 0 |
| 941 | 30942 | 40 | 43 | 2 | 2 | 0 |
| 942 | 30943 | 40 | 38 | 0 | 1 | 0 |
| 943 | 30944 | 40 | 43 | 2 | 1 | 0 |
| 944 | 30945 | 40 | 16 | 0 | 0 | 0 |
| 945 | 30946 | 40 | 23 | 0 | 0 | 0 |
| 946 | 30947 | 40 | 37 | 4 | 0 | 1 |
| 947 | 30948 | 40 | 65 | 4 | 0 | 0 |
| 948 | 30949 | 40 | 39 | 3 | 0 | 0 |
| 949 | 30950 | 40 | 72 | 4 | 0 | 0 |
| 950 | 30951 | 40 | 26 | 1 | 0 | 0 |
| 951 | 30952 | 40 | 48 | 2 | 1 | 0 |
| 952 | 30953 | 40 | 82 | 6 | 2 | 1 |
| 953 | 30954 | 40 | 40 | 2 | 1 | 0 |
| 954 | 30955 | 40 | 37 | 1 | 0 | 0 |
| 955 | 30956 | 40 | 20 | 0 | 0 | 0 |
| 956 | 30957 | 40 | 51 | 1 | 2 | 0 |
| 957 | 30958 | 40 | 44 | 3 | 2 | 1 |
| 958 | 30959 | 40 | 42 | 1 | 0 | 0 |
| 959 | 30960 | 40 | 48 | 3 | 0 | 0 |
| 960 | 30961 | 40 | 33 | 0 | 1 | 0 |
| 961 | 30962 | 40 | 8 | 0 | 1 | 0 |
| 962 | 30963 | 40 | 41 | 2 | 3 | 0 |
| 963 | 30964 | 40 | 34 | 3 | 1 | 0 |
| 964 | 30965 | 40 | 18 | 0 | 0 | 0 |
| 965 | 30966 | 40 | 27 | 0 | 2 | 0 |
| 966 | 30967 | 40 | 60 | 4 | 0 | 0 |
| 967 | 30968 | 40 | 19 | 0 | 1 | 0 |
| 968 | 30969 | 40 | 34 | 1 | 0 | 0 |
| 969 | 30970 | 40 | 49 | 3 | 0 | 1 |
| 970 | 30971 | 40 | 4 | 0 | 0 | 0 |
| 971 | 30972 | 40 | 41 | 1 | 0 | 0 |
| 972 | 30973 | 40 | 7 | 0 | 1 | 0 |
| 973 | 30974 | 40 | 28 | 1 | 1 | 0 |
| 974 | 30975 | 40 | 43 | 1 | 0 | 0 |
| 975 | 30976 | 40 | 21 | 2 | 0 | 0 |
| 976 | 30977 | 40 | 15 | 0 | 0 | 0 |
| 977 | 30978 | 40 | 4 | 0 | 1 | 0 |
| 978 | 30979 | 40 | 18 | 0 | 0 | 0 |
| 979 | 30980 | 40 | 27 | 1 | 0 | 0 |
| 980 | 30981 | 40 | 63 | 3 | 0 | 0 |
| 981 | 30982 | 40 | 70 | 3 | 0 | 0 |
| 982 | 30983 | 40 | 21 | 1 | 3 | 0 |
| 983 | 30984 | 40 | 25 | 1 | 0 | 0 |
| 984 | 30985 | 40 | 79 | 3 | 0 | 0 |
| 985 | 30986 | 40 | 26 | 0 | 1 | 0 |
| 986 | 30987 | 40 | 42 | 2 | 1 | 0 |
| 987 | 30988 | 40 | 57 | 2 | 3 | 0 |
| 988 | 30989 | 40 | 44 | 1 | 1 | 0 |
| 989 | 30990 | 40 | 27 | 2 | 1 | 0 |
| 990 | 30991 | 40 | 35 | 0 | 1 | 0 |
| 991 | 30992 | 40 | 63 | 4 | 0 | 0 |
| 992 | 30993 | 40 | 43 | 1 | 2 | 0 |
| 993 | 30994 | 40 | 49 | 3 | 1 | 0 |
| 994 | 30995 | 40 | 42 | 1 | 0 | 0 |
| 995 | 30996 | 40 | 32 | 0 | 0 | 0 |
| 996 | 30997 | 40 | 33 | 3 | 1 | 0 |
| 997 | 30998 | 40 | 17 | 0 | 1 | 0 |
| 998 | 30999 | 40 | 23 | 0 | 2 | 0 |
| 999 | 31000 | 40 | 64 | 4 | 0 | 0 |
| 1000 | 31001 | 40 | 50 | 2 | 1 | 0 |
| 1001 | 31002 | 40 | 24 | 0 | 2 | 0 |
| 1002 | 31003 | 40 | 47 | 3 | 0 | 0 |
| 1003 | 31004 | 40 | 11 | 0 | 0 | 0 |
| 1004 | 31005 | 40 | 40 | 0 | 2 | 0 |
| 1005 | 31006 | 40 | 4 | 0 | 0 | 0 |
| 1006 | 31007 | 40 | 12 | 0 | 1 | 0 |
| 1007 | 31008 | 40 | 11 | 0 | 1 | 0 |
| 1008 | 31009 | 40 | 51 | 0 | 0 | 0 |
| 1009 | 31010 | 40 | 38 | 2 | 1 | 0 |
| 1010 | 31011 | 40 | 46 | 0 | 1 | 0 |
| 1011 | 31012 | 40 | 30 | 1 | 1 | 0 |
| 1012 | 31013 | 40 | 61 | 3 | 2 | 0 |
| 1013 | 31014 | 40 | 52 | 3 | 0 | 0 |
| 1014 | 31015 | 40 | 14 | 0 | 0 | 0 |
| 1015 | 31016 | 40 | 44 | 2 | 0 | 0 |
| 1016 | 31017 | 40 | 31 | 2 | 0 | 0 |
| 1017 | 31018 | 40 | 32 | 2 | 1 | 0 |
| 1018 | 31019 | 40 | 50 | 0 | 1 | 0 |
| 1019 | 31020 | 40 | 41 | 1 | 0 | 0 |
| 1020 | 31021 | 40 | 0 | 0 | 0 | 0 |
| 1021 | 31022 | 40 | 62 | 1 | 2 | 0 |
| 1022 | 31023 | 40 | 18 | 0 | 0 | 0 |
| 1023 | 31024 | 40 | 66 | 5 | 1 | 0 |
| 1024 | 31025 | 40 | 10 | 0 | 0 | 0 |
| 1025 | 31026 | 40 | 92 | 2 | 1 | 0 |
| 1026 | 31027 | 40 | 42 | 1 | 0 | 0 |
| 1027 | 31028 | 40 | 6 | 0 | 1 | 0 |
| 1028 | 31029 | 40 | 52 | 4 | 1 | 0 |
| 1029 | 31030 | 40 | 19 | 0 | 0 | 0 |
| 1030 | 31031 | 40 | 36 | 1 | 1 | 0 |
| 1031 | 31032 | 40 | 31 | 2 | 3 | 0 |
| 1032 | 31033 | 40 | 36 | 3 | 0 | 0 |
| 1033 | 31034 | 40 | 29 | 2 | 1 | 0 |
| 1034 | 31035 | 40 | 50 | 2 | 0 | 0 |
| 1035 | 31036 | 40 | 24 | 0 | 1 | 0 |
| 1036 | 31037 | 40 | 34 | 1 | 0 | 0 |
| 1037 | 31038 | 40 | 46 | 1 | 1 | 0 |
| 1038 | 31039 | 40 | 32 | 0 | 2 | 0 |
| 1039 | 31040 | 40 | 42 | 1 | 2 | 0 |
| 1040 | 31041 | 40 | 18 | 0 | 0 | 0 |
| 1041 | 31042 | 40 | 17 | 1 | 1 | 0 |
| 1042 | 31043 | 40 | 73 | 3 | 1 | 0 |
| 1043 | 31044 | 40 | 36 | 2 | 1 | 0 |
| 1044 | 31045 | 40 | 46 | 3 | 0 | 0 |
| 1045 | 31046 | 40 | 50 | 3 | 1 | 0 |
| 1046 | 31047 | 40 | 20 | 1 | 0 | 0 |
| 1047 | 31048 | 40 | 62 | 2 | 1 | 0 |
| 1048 | 31049 | 40 | 45 | 1 | 1 | 0 |
| 1049 | 31050 | 40 | 65 | 6 | 0 | 0 |
| 1050 | 31051 | 40 | 24 | 0 | 2 | 0 |
| 1051 | 31052 | 40 | 12 | 0 | 0 | 0 |
| 1052 | 31053 | 40 | 47 | 1 | 0 | 0 |
| 1053 | 31054 | 40 | 3 | 0 | 0 | 0 |
| 1054 | 31055 | 40 | 7 | 0 | 0 | 0 |
| 1055 | 31056 | 40 | 10 | 0 | 1 | 0 |
| 1056 | 31057 | 40 | 14 | 0 | 1 | 0 |
| 1057 | 31058 | 40 | 56 | 5 | 1 | 0 |
| 1058 | 31059 | 40 | 37 | 2 | 0 | 0 |
| 1059 | 31060 | 40 | 21 | 0 | 0 | 0 |
| 1060 | 31061 | 40 | 27 | 1 | 0 | 0 |
| 1061 | 31062 | 40 | 28 | 0 | 2 | 0 |
| 1062 | 31063 | 40 | 8 | 0 | 0 | 0 |
| 1063 | 31064 | 40 | 16 | 0 | 0 | 0 |
| 1064 | 31065 | 40 | 68 | 2 | 0 | 0 |
| 1065 | 31066 | 40 | 58 | 3 | 0 | 0 |
| 1066 | 31067 | 40 | 40 | 1 | 1 | 0 |
| 1067 | 31068 | 40 | 49 | 0 | 1 | 0 |
| 1068 | 31069 | 40 | 3 | 0 | 0 | 0 |
| 1069 | 31070 | 40 | 11 | 0 | 0 | 0 |
| 1070 | 31071 | 40 | 50 | 1 | 0 | 0 |
| 1071 | 31072 | 40 | 35 | 1 | 0 | 0 |
| 1072 | 31073 | 40 | 22 | 1 | 0 | 0 |
| 1073 | 31074 | 40 | 44 | 1 | 1 | 0 |
| 1074 | 31075 | 40 | 22 | 1 | 0 | 0 |
| 1075 | 31076 | 40 | 31 | 0 | 1 | 0 |
| 1076 | 31077 | 40 | 51 | 5 | 2 | 0 |
| 1077 | 31078 | 40 | 26 | 0 | 2 | 0 |
| 1078 | 31079 | 40 | 42 | 3 | 0 | 0 |
| 1079 | 31080 | 40 | 27 | 0 | 2 | 0 |
| 1080 | 31081 | 40 | 57 | 2 | 1 | 1 |
| 1081 | 31082 | 40 | 48 | 0 | 1 | 0 |
| 1082 | 31083 | 40 | 8 | 0 | 0 | 0 |
| 1083 | 31084 | 40 | 28 | 0 | 1 | 0 |
| 1084 | 31085 | 40 | 26 | 0 | 0 | 0 |
| 1085 | 31086 | 40 | 26 | 1 | 0 | 0 |
| 1086 | 31087 | 40 | 39 | 2 | 0 | 0 |
| 1087 | 31088 | 40 | 40 | 0 | 4 | 0 |
| 1088 | 31089 | 40 | 47 | 2 | 1 | 0 |
| 1089 | 31090 | 40 | 27 | 0 | 1 | 0 |
| 1090 | 31091 | 40 | 29 | 2 | 0 | 0 |
| 1091 | 31092 | 40 | 97 | 6 | 0 | 0 |
| 1092 | 31093 | 40 | 28 | 1 | 1 | 0 |
| 1093 | 31094 | 40 | 56 | 6 | 0 | 1 |
| 1094 | 31095 | 40 | 20 | 1 | 0 | 0 |
| 1095 | 31096 | 40 | 44 | 4 | 3 | 0 |
| 1096 | 31097 | 40 | 28 | 1 | 0 | 0 |
| 1097 | 31098 | 40 | 31 | 2 | 1 | 0 |
| 1098 | 31099 | 40 | 60 | 5 | 2 | 0 |
| 1099 | 31100 | 40 | 88 | 5 | 0 | 0 |
| 1100 | 31101 | 40 | 5 | 0 | 0 | 0 |
| 1101 | 31102 | 40 | 2 | 0 | 0 | 0 |
| 1102 | 31103 | 40 | 58 | 4 | 4 | 0 |
| 1103 | 31104 | 40 | 41 | 4 | 3 | 0 |
| 1104 | 31105 | 40 | 1 | 0 | 0 | 0 |
| 1105 | 31106 | 40 | 21 | 1 | 0 | 0 |
| 1106 | 31107 | 40 | 48 | 2 | 1 | 0 |
| 1107 | 31108 | 40 | 26 | 0 | 0 | 0 |
| 1108 | 31109 | 40 | 25 | 1 | 1 | 0 |
| 1109 | 31110 | 40 | 80 | 7 | 1 | 0 |
| 1110 | 31111 | 40 | 54 | 6 | 3 | 0 |
| 1111 | 31112 | 40 | 13 | 0 | 1 | 0 |
| 1112 | 31113 | 40 | 11 | 0 | 2 | 0 |
| 1113 | 31114 | 40 | 29 | 0 | 0 | 0 |
| 1114 | 31115 | 40 | 21 | 0 | 1 | 0 |
| 1115 | 31116 | 40 | 5 | 0 | 2 | 0 |
| 1116 | 31117 | 40 | 13 | 0 | 0 | 0 |
| 1117 | 31118 | 40 | 47 | 4 | 0 | 0 |
| 1118 | 31119 | 40 | 45 | 1 | 0 | 0 |
| 1119 | 31120 | 40 | 37 | 2 | 1 | 0 |
| 1120 | 31121 | 40 | 43 | 0 | 0 | 0 |
| 1121 | 31122 | 40 | 28 | 1 | 1 | 0 |
| 1122 | 31123 | 40 | 49 | 6 | 0 | 0 |
| 1123 | 31124 | 40 | 31 | 1 | 0 | 0 |
| 1124 | 31125 | 40 | 12 | 0 | 0 | 0 |
| 1125 | 31126 | 40 | 55 | 5 | 0 | 0 |
| 1126 | 31127 | 40 | 13 | 0 | 3 | 0 |
| 1127 | 31128 | 40 | 36 | 2 | 0 | 0 |
| 1128 | 31129 | 40 | 14 | 0 | 0 | 0 |
| 1129 | 31130 | 40 | 23 | 0 | 2 | 0 |
| 1130 | 31131 | 40 | 0 | 0 | 1 | 0 |
| 1131 | 31132 | 40 | 49 | 5 | 0 | 0 |
| 1132 | 31133 | 40 | 55 | 2 | 1 | 0 |
| 1133 | 31134 | 40 | 60 | 3 | 2 | 0 |
| 1134 | 31135 | 40 | 8 | 0 | 2 | 0 |
| 1135 | 31136 | 40 | 68 | 4 | 0 | 0 |
| 1136 | 31137 | 40 | 67 | 4 | 0 | 1 |
| 1137 | 31138 | 40 | 39 | 2 | 2 | 0 |
| 1138 | 31139 | 40 | 33 | 0 | 0 | 0 |
| 1139 | 31140 | 40 | 36 | 1 | 2 | 0 |
| 1140 | 31141 | 40 | 56 | 3 | 2 | 0 |
| 1141 | 31142 | 40 | 23 | 2 | 0 | 0 |
| 1142 | 31143 | 40 | 18 | 0 | 0 | 0 |
| 1143 | 31144 | 40 | 66 | 3 | 0 | 0 |
| 1144 | 31145 | 40 | 33 | 2 | 0 | 0 |
| 1145 | 31146 | 40 | 1 | 0 | 1 | 0 |
| 1146 | 31147 | 40 | 37 | 0 | 1 | 0 |
| 1147 | 31148 | 40 | 60 | 2 | 3 | 0 |
| 1148 | 31149 | 40 | 27 | 1 | 1 | 0 |
| 1149 | 31150 | 40 | 5 | 0 | 1 | 0 |
| 1150 | 31151 | 40 | 28 | 2 | 0 | 0 |
| 1151 | 31152 | 40 | 43 | 3 | 2 | 0 |
| 1152 | 31153 | 40 | 44 | 0 | 0 | 0 |
| 1153 | 31154 | 40 | 17 | 0 | 0 | 0 |
| 1154 | 31155 | 40 | 83 | 6 | 1 | 0 |
| 1155 | 31156 | 40 | 39 | 1 | 1 | 0 |
| 1156 | 31157 | 40 | 41 | 1 | 1 | 0 |
| 1157 | 31158 | 40 | 41 | 0 | 0 | 0 |
| 1158 | 31159 | 40 | 16 | 0 | 1 | 0 |
| 1159 | 31160 | 40 | 45 | 1 | 0 | 0 |
| 1160 | 31161 | 40 | 23 | 0 | 0 | 0 |
| 1161 | 31162 | 40 | 18 | 0 | 0 | 0 |
| 1162 | 31163 | 40 | 20 | 1 | 0 | 0 |
| 1163 | 31164 | 40 | 66 | 3 | 1 | 0 |
| 1164 | 31165 | 40 | 51 | 2 | 2 | 0 |
| 1165 | 31166 | 40 | 41 | 2 | 1 | 0 |
| 1166 | 31167 | 40 | 3 | 0 | 0 | 0 |
| 1167 | 31168 | 40 | 39 | 2 | 0 | 0 |
| 1168 | 31169 | 40 | 20 | 0 | 1 | 0 |
| 1169 | 31170 | 40 | 7 | 0 | 0 | 0 |
| 1170 | 31171 | 40 | 14 | 0 | 2 | 0 |
| 1171 | 31172 | 40 | 5 | 1 | 1 | 0 |
| 1172 | 31173 | 40 | 33 | 1 | 0 | 0 |
| 1173 | 31174 | 40 | 19 | 0 | 0 | 0 |
| 1174 | 31175 | 40 | 56 | 3 | 0 | 0 |
| 1175 | 31176 | 40 | 39 | 3 | 2 | 0 |
| 1176 | 31177 | 40 | 11 | 0 | 0 | 0 |
| 1177 | 31178 | 40 | 25 | 0 | 0 | 0 |
| 1178 | 31179 | 40 | 43 | 3 | 1 | 0 |
| 1179 | 31180 | 40 | 30 | 1 | 0 | 0 |
| 1180 | 31181 | 40 | 41 | 0 | 1 | 0 |
| 1181 | 31182 | 40 | 71 | 5 | 1 | 0 |
| 1182 | 31183 | 40 | 31 | 1 | 1 | 0 |
| 1183 | 31184 | 40 | 26 | 0 | 0 | 0 |
| 1184 | 31185 | 40 | 23 | 0 | 0 | 0 |
| 1185 | 31186 | 40 | 61 | 2 | 0 | 0 |
| 1186 | 31187 | 40 | 15 | 0 | 0 | 0 |
| 1187 | 31188 | 40 | 50 | 3 | 1 | 0 |
| 1188 | 31189 | 40 | 50 | 2 | 0 | 0 |
| 1189 | 31190 | 40 | 31 | 1 | 1 | 0 |
| 1190 | 31191 | 40 | 49 | 1 | 0 | 0 |
| 1191 | 31192 | 40 | 46 | 3 | 2 | 0 |
| 1192 | 31193 | 40 | 23 | 0 | 2 | 0 |
| 1193 | 31194 | 40 | 51 | 3 | 0 | 1 |
| 1194 | 31195 | 40 | 104 | 8 | 1 | 0 |
| 1195 | 31196 | 40 | 34 | 2 | 1 | 0 |
| 1196 | 31197 | 40 | 11 | 0 | 0 | 0 |
| 1197 | 31198 | 40 | 22 | 0 | 0 | 0 |
| 1198 | 31199 | 40 | 36 | 0 | 0 | 0 |
| 1199 | 31200 | 40 | 3 | 0 | 0 | 0 |
| 1200 | 31201 | 40 | 62 | 3 | 0 | 0 |
| 1201 | 31202 | 40 | 9 | 0 | 1 | 0 |
| 1202 | 31203 | 40 | 11 | 0 | 2 | 0 |
| 1203 | 31204 | 40 | 68 | 2 | 1 | 0 |
| 1204 | 31205 | 40 | 59 | 2 | 2 | 0 |
| 1205 | 31206 | 40 | 66 | 6 | 0 | 0 |
| 1206 | 31207 | 40 | 34 | 1 | 1 | 0 |
| 1207 | 31208 | 40 | 20 | 0 | 0 | 0 |
| 1208 | 31209 | 40 | 39 | 2 | 1 | 0 |
| 1209 | 31210 | 40 | 60 | 2 | 0 | 0 |
| 1210 | 31211 | 40 | 69 | 4 | 0 | 0 |
| 1211 | 31212 | 40 | 34 | 2 | 0 | 0 |
| 1212 | 31213 | 40 | 4 | 0 | 0 | 0 |
| 1213 | 31214 | 40 | 36 | 3 | 0 | 0 |
| 1214 | 31215 | 40 | 50 | 2 | 1 | 0 |
| 1215 | 31216 | 40 | 3 | 0 | 0 | 0 |
| 1216 | 31217 | 40 | 79 | 3 | 0 | 0 |
| 1217 | 31218 | 40 | 59 | 3 | 0 | 0 |
| 1218 | 31219 | 40 | 39 | 1 | 1 | 0 |
| 1219 | 31220 | 40 | 18 | 0 | 2 | 0 |
| 1220 | 31221 | 40 | 23 | 0 | 0 | 0 |
| 1221 | 31222 | 40 | 43 | 1 | 1 | 0 |
| 1222 | 31223 | 40 | 63 | 1 | 0 | 0 |
| 1223 | 31224 | 40 | 25 | 0 | 1 | 0 |
| 1224 | 31225 | 40 | 24 | 0 | 0 | 0 |
| 1225 | 31226 | 40 | 2 | 0 | 2 | 0 |
| 1226 | 31227 | 40 | 66 | 5 | 0 | 0 |
| 1227 | 31228 | 40 | 43 | 2 | 1 | 0 |
| 1228 | 31229 | 40 | 31 | 1 | 3 | 0 |
| 1229 | 31230 | 40 | 55 | 3 | 1 | 0 |
| 1230 | 31231 | 40 | 11 | 0 | 1 | 0 |
| 1231 | 31232 | 40 | 47 | 0 | 0 | 0 |
| 1232 | 31233 | 40 | 63 | 5 | 2 | 0 |
| 1233 | 31234 | 40 | 39 | 1 | 0 | 0 |
| 1234 | 31235 | 40 | 0 | 0 | 0 | 0 |
| 1235 | 31236 | 40 | 52 | 1 | 0 | 0 |
| 1236 | 31237 | 40 | 40 | 1 | 0 | 0 |
| 1237 | 31238 | 40 | 38 | 4 | 0 | 1 |
| 1238 | 31239 | 40 | 32 | 1 | 0 | 0 |
| 1239 | 31240 | 40 | 47 | 1 | 0 | 0 |
| 1240 | 31241 | 40 | 36 | 1 | 0 | 0 |
| 1241 | 31242 | 40 | 30 | 1 | 1 | 0 |
| 1242 | 31243 | 40 | 19 | 0 | 0 | 0 |
| 1243 | 31244 | 40 | 39 | 0 | 1 | 0 |
| 1244 | 31245 | 40 | 37 | 2 | 0 | 0 |
| 1245 | 31246 | 40 | 11 | 0 | 0 | 0 |
| 1246 | 31247 | 40 | 52 | 7 | 0 | 0 |
| 1247 | 31248 | 40 | 32 | 0 | 0 | 0 |
| 1248 | 31249 | 40 | 28 | 0 | 3 | 0 |
| 1249 | 31250 | 40 | 41 | 2 | 2 | 1 |
| 1250 | 31251 | 40 | 48 | 2 | 0 | 0 |
| 1251 | 31252 | 40 | 50 | 2 | 1 | 0 |
| 1252 | 31253 | 40 | 13 | 0 | 0 | 0 |
| 1253 | 31254 | 40 | 62 | 0 | 1 | 0 |
| 1254 | 31255 | 40 | 68 | 2 | 0 | 0 |
| 1255 | 31256 | 40 | 37 | 0 | 0 | 0 |
| 1256 | 31257 | 40 | 26 | 0 | 0 | 0 |
| 1257 | 31258 | 40 | 23 | 0 | 1 | 0 |
| 1258 | 31259 | 40 | 36 | 2 | 2 | 0 |
| 1259 | 31260 | 40 | 14 | 0 | 0 | 0 |
| 1260 | 31261 | 40 | 47 | 3 | 0 | 0 |
| 1261 | 31262 | 40 | 31 | 0 | 0 | 0 |
| 1262 | 31263 | 40 | 24 | 1 | 1 | 0 |
| 1263 | 31264 | 40 | 25 | 0 | 0 | 0 |
| 1264 | 31265 | 40 | 53 | 3 | 3 | 1 |
| 1265 | 31266 | 40 | 5 | 0 | 0 | 0 |
| 1266 | 31267 | 40 | 64 | 1 | 1 | 0 |
| 1267 | 31268 | 40 | 53 | 1 | 0 | 0 |
| 1268 | 31269 | 40 | 41 | 0 | 1 | 0 |
| 1269 | 31270 | 40 | 47 | 5 | 0 | 0 |
| 1270 | 31271 | 40 | 24 | 1 | 0 | 0 |
| 1271 | 31272 | 40 | 54 | 1 | 1 | 0 |
| 1272 | 31273 | 40 | 5 | 0 | 1 | 0 |
| 1273 | 31274 | 40 | 2 | 0 | 1 | 0 |
| 1274 | 31275 | 40 | 2 | 0 | 0 | 0 |
| 1275 | 31276 | 40 | 59 | 1 | 1 | 0 |
| 1276 | 31277 | 40 | 16 | 0 | 0 | 0 |
| 1277 | 31278 | 40 | 42 | 2 | 0 | 0 |
| 1278 | 31279 | 40 | 50 | 1 | 0 | 0 |
| 1279 | 31280 | 40 | 24 | 0 | 1 | 0 |
| 1280 | 31281 | 40 | 18 | 1 | 0 | 0 |
| 1281 | 31282 | 40 | 9 | 0 | 0 | 0 |
| 1282 | 31283 | 40 | 34 | 2 | 0 | 0 |
| 1283 | 31284 | 40 | 10 | 0 | 2 | 0 |
| 1284 | 31285 | 40 | 24 | 0 | 1 | 0 |
| 1285 | 31286 | 40 | 56 | 0 | 1 | 0 |
| 1286 | 31287 | 40 | 32 | 0 | 1 | 0 |
| 1287 | 31288 | 40 | 23 | 0 | 1 | 0 |
| 1288 | 31289 | 40 | 3 | 0 | 0 | 0 |
| 1289 | 31290 | 40 | 44 | 0 | 1 | 0 |
| 1290 | 31291 | 40 | 23 | 0 | 2 | 0 |
| 1291 | 31292 | 40 | 46 | 3 | 0 | 1 |
| 1292 | 31293 | 40 | 52 | 2 | 0 | 0 |
| 1293 | 31294 | 40 | 13 | 0 | 0 | 0 |
| 1294 | 31295 | 40 | 39 | 3 | 1 | 1 |
| 1295 | 31296 | 40 | 36 | 3 | 0 | 0 |
| 1296 | 31297 | 40 | 37 | 0 | 1 | 0 |
| 1297 | 31298 | 40 | 22 | 0 | 1 | 0 |
| 1298 | 31299 | 40 | 15 | 0 | 1 | 0 |
| 1299 | 31300 | 40 | 15 | 0 | 0 | 0 |

## Throughput

- Turns simulated: 52000 (first play of each game)
- Aggregate: 1901.6 turns/s over 27.3s wall
- Per game thread: 119.9 turns/s

## Determinism

Not checked (run with `--determinism`).

## Panics

None.
