## 2026-12-18: With two to four Fighters on guard per rival, the recorded Bomber rushes stop winning; the gap is the AI, not the Bomber (#2195)

**Verdict: with Fighters on guard the Bomber push stops deciding games, so the gap is the AI (feed #2056).** On the six recorded human Bomber rushes, a guard of two Fighters per rival took the bomber seat from 22 wins in 192 replays to 1 (exact McNemar p < 0.0001), and cut the strikes that land by two thirds. Two things the test does not clear are listed under "What this does not show".

- **Question.** A playtester reports one late plan for every faction: save Gold, reach Air Power, buy Bombers, take the world. Every recorded human Bomber win was uncontested (0 AI Fighters), so whether Bombers are too strong in the rules had never been measured with the counter in play. This is a measurement: no rule and no AI default changed.
- **The arm.** `hill_suite --air-guard NAME[=CAP]` (`crates/sim/src/air_guard.rs`, off unless named) rewrites the orders of every seat but the bomber seat. Once the bomber seat bases an aircraft and is at War with the defender or has a city within strike range of one of its cities, the defender: researches the shortest way to Air Power; upgrades every Biplane to a Fighter (and Fighters to Jet Fighters later); buys one Fighter a turn when it has the Gold and builds the rest in its most productive third of cities; keeps Oil back for the Fighters it still lacks; holds every Fighter on guard (no strikes); and rebases them to its cities within 4 tiles of a city the bomber seat can reach, nearest first, 2 per hangar. It pays the game's real prices and every order passes `validate_orders`. CAP is the most guard aircraft per defender: 2, 4, or no limit.
- **How it differs from the four ablations of 2026-12-15** (`15-ai-air-defense-post-1715.md`). Those raised the value Hard gives to Fighter production and guard duty and left the rest to the AI: Air Power still came late, Biplanes stayed Biplanes (a Biplane guards 2 tiles and loses the duel to a Bomber, 28 damage dealt for 32 taken), and nothing moved Fighters to the front. They were judged on win rate alone. This arm forces the whole chain and counts interceptions. It also reproduces their warning, with a size: the unlimited arm is worse for the defenders than the small one (below).
- **Runs.** Commit `85ee9c85a`, `sim-example.yml` runs `50229332104` to `50229465567` (18 runs), 32 paired salts (1 to 32) per fixture, four arms in each run, `--seat-arm off`. "Build" fixtures start when the human has Air Power or is about to and replay his recorded orders (`--mode hybrid`, Hard flies his aircraft). "Preflight" fixtures start earlier and were run both ways: recorded orders, and Hard playing the bomber seat (`--mode hard`). Report: `python3 tools/sim/air_contest_report.py --dir DIR`.

### Recorded human Bomber rush (`air-*-build`, hybrid): pooled, 192 paired runs per arm

| Arm (Fighters per rival) | Bomber seat wins | McNemar p (flips) | Strikes ordered | Strikes landed | Intercepted | Bombers shot down (peak held) | Cities taken after Air Power | Rivals' Fighters, all together (average / peak) | Oil per rival (supplied / spare) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| control (shipped Hard) | 22/192 (11.5%) | | 152.0 | 144.8 | 7.2 (4.7%) | 3.8 (5.9) | 4.63 | 1.5 / 3.8 | 5.3 / 0.0 |
| guard, at most 2 | 1/192 (0.5%) | < 0.0001 (+1/-22) | 60.8 | 49.6 | 11.2 (18.3%) | 6.8 (4.5) | 3.01 | 4.9 / 10.0 | 5.5 / -0.2 |
| guard, at most 4 | 0/192 (0.0%) | < 0.0001 (+0/-22) | 63.9 | 50.0 | 13.9 (21.7%) | 9.0 (4.7) | 3.48 | 6.2 / 12.6 | 5.3 / -0.3 |
| guard, no limit | 7/192 (3.6%) | 0.0041 (+5/-20) | 70.3 | 51.2 | 19.0 (27.0%) | 13.4 (4.7) | 4.33 | 10.0 / 21.6 | 5.3 / -0.3 |

The seat loses more Bombers than it ever holds at once, so few strikes are ordered at all: the interception rate understates the effect. An intercepted strike cost the seat's aircraft 106 to 131 health on average and the interceptor 10 to 14.

### Per fixture (bomber seat wins; strikes landed; cities taken after Air Power)

| Fixture | control | at most 2 | at most 4 | no limit | Rivals learn Air Power after the seat (median turns; guard arms) |
|---|---|---|---|---|---:|
| `air-athens-build` | 3/32; 209.8; 9.38 | 0/32; 155.9; 6.25 | 0/32; 155.4; 6.06 | 0/32; 150.7; 6.69 | +46 (control +60) |
| `air-byz-build` | 8/32; 154.6; 2.88 | 0/32 (p = 0.008); 29.2; 1.00 | 0/32 (p = 0.008); 18.0; 0.72 | 4/32; 25.7; 1.72 | +23 |
| `air-egypt-build` | 2/32; 56.8; 2.06 | 0/32; 10.8; 1.25 | 0/32; 11.4; 1.31 | 2/32; 11.4; 2.03 | +11 |
| `air-germany-build` | 4/32; 258.0; 9.16 | 1/32; 70.2; 6.66 | 0/32; 84.7; 10.09 | 0/32; 90.7; 12.53 | -2 |
| `air-inca-build` | 0/32; 101.9; 2.44 | 0/32; 26.7; 2.28 | 0/32; 26.7; 2.16 | 0/32; 24.6; 2.25 | +12 |
| `air-mongols-build` | 5/32; 87.3; 1.88 | 0/32; 5.2; 0.62 | 0/32; 3.8; 0.56 | 1/32; 4.2; 0.75 | +5 |

The direction holds in every game where the control wins at all (5 of 5; guard-at-most-2 flips per game: Athens -3, Byzantium -8, Egypt -2, Germany +1/-4, Mongols -5).

### Hard playing the bomber seat (`air-*-preflight`, `--mode hard`): pooled, 192 paired runs per arm

| Arm | Bomber seat wins | McNemar p (flips) | Strikes landed | Intercepted | Bombers shot down (peak held) | Cities taken after Air Power |
|---|---:|---:|---:|---:|---:|---:|
| control | 55/192 (28.6%) | | 62.9 | 4.9 (7.2%) | 2.7 (3.3) | 5.55 |
| guard, at most 2 | 48/192 (25.0%) | 0.40 (+22/-29) | 25.4 | 9.4 (27.1%) | 5.3 (2.6) | 4.62 |
| guard, at most 4 | 45/192 (23.4%) | 0.20 (+20/-30) | 23.6 | 10.8 (31.4%) | 6.4 (2.6) | 5.14 |
| guard, no limit | 71/192 (37.0%) | 0.048 (+37/-21) | 21.5 | 12.2 (36.3%) | 7.8 (2.6) | 5.89 |

Hard in the bomber seat holds about 3 Bombers and wins on the ground, so losing two thirds of its strikes barely moves its wins, except where it does lean on Bombers: `air-germany-preflight` (7 Bombers at peak) falls from 14/32 to 4/32 with a guard of 2 (p = 0.006). The same preflight fixtures on recorded orders are at the floor (control 2/192) and show only the strike numbers: landed 45.2 to 12.8, intercepted 9.1% to 25.5%.

- **More Fighters is worse than a few.** With no limit the rivals together hold 10 Fighters on average (22 at peak) and the bomber seat does better than against 2 each: 7 wins against 1 on the recorded rushes, more cities taken in `air-germany-build` (12.53 against 9.16 in the control), and with Hard in the seat it wins more than the control (37.0% against 28.6%, p = 0.048). The Fighters cost Production and the Oil the defenders' tanks and guns needed (spare Oil was already about 0 of 5.3 supplied), and the ground army loses the cities. This is the effect the 2026-12-15 ablations hit on `air-byz-build`, which here falls from 8/32 to 0/32 with a guard of 2 and only to 4/32 with no limit.

### The rules, without changing them (`data.rs`, `rules/air.rs`, `combat.rs`)

| | Fighter | Bomber |
|---|---|---|
| Production | 400 | 460 |
| Bought with Gold (200%; 180% with Banking) | 800 (720) | 920 (828) |
| From a Biplane (340 Production) with Military Engineering | +60 Gold | +120 Gold |
| Oil, Gold upkeep | 1, none | 1, none |
| Strength on the era curve | 70 (duel and strike) | 43 in a duel, 77 striking |
| Reach | guards 4 tiles, strikes 5 | strikes 8 |

- **One interception nearly kills a Bomber.** In the duel a Fighter deals 88 and takes 10 (`combat::base_damage`, 27 points apart). The Bomber lands nothing and is left at 12 health. Hard rests an aircraft below 50, so it flies again after 2 turns in the hangar and dies on its second interception; it needs 4 resting turns to survive one. A Jet Fighter deals 155, a kill at once. So one Fighter (400 Production) can destroy about four Bombers (1,840) before it must rest, if they keep striking inside its 4 tiles.
- **Fighters needed to blunt N Bombers.** Each Fighter stops one strike a turn within 4 tiles of its base (lowest aircraft id first). To stop all N strikes on one city on the first turn the defender needs N Fighters within 4 tiles of it, and a hangar holds 2, so a stack of 5 or 6 Bombers always lands something on turn one. It does not need that many to break the push: F Fighters take F Bombers out of the air each turn for at least 2 turns, so N Bombers that keep coming are spent in about N / F turns. In the test 1 to 2 Fighters per rival against about 5 Bombers cut landed strikes by 66%.
- **What it costs each side.** Attacker, 6 Bombers: 2,760 Production (or 4,968 to 5,520 Gold) and 6 Oil, usable on any front, because rebasing is unlimited and a Bomber reaches 8 tiles. Defender, the guard of 2 that was enough here: 800 Production and 2 Oil, 38% of an average rival's Oil. Defender, 2 in every one of four threatened cities: 3,200 Production and 8 Oil, more Oil than a rival had. The attacker picks the target and the defender answers a turn later by rebasing, which is why a small guard that moves beats a large one that sits.
- **What still favours the attacker.** Reach 8 against guard 4 (one turn of free strikes somewhere before a rebase can answer); a Fighter that strikes does not guard; Fighters die with their city when a ground army takes it (the defenders together lost 3 to 7 Fighters a run in the guard arms); and an escort Fighter with a lower aircraft id than its Bombers draws the interception at even odds (30 for 30). None of this was exploited in the test.

### What this does not show

- **A runaway is not stopped by Fighters.** In `air-athens-build` the rivals learn Air Power a median 46 turns after the human even with research forced (60 without) and have 3 Oil each; he still takes 6 cities after Air Power (9.4 in the control) and only 5 to 7% of his strikes are met. In `air-germany-build` he ends with 14 to 25 cities in a four-player game and buys back Bombers as fast as they fall (17 a run shot down against a guard of 2, 51 with no limit). Those games are decided by the lead in technology and cities before the first Bomber, which is a pacing question (pillar 11), not a Fighter-against-Bomber one.
- **The attacker does not adapt.** Recorded orders cannot react to Fighters, and Hard keeps flying Bombers into them. A human would escort, strike what is not covered, or take the Fighter bases by land. The test shows the counter works against the push as it has been played, not against the best reply to it.
- **Hybrid replays misfire** (#2056): recorded ground orders stop fitting once positions drift, so the control seat wins 11.5% of replays of games the human won. The strike, interception and loss counts do not depend on that; the win rates are low-powered at the top and the per-fixture p values are small samples (32 salts on one map each).
- **The overlay sees the bomber seat's hangars** (true state, not sightings) and acts for every rival at once. A real defender learns of aircraft a little later.

### For the AI work (#2056)

1. Keep about 2 real Fighters per empire, on guard, rebased each turn to the city nearest the rival that bases aircraft. Do not scale Fighter count with the threat: past 4 per empire the defence gets worse.
2. Upgrade Biplanes the turn Air Power lands (60 Gold each) and let that upgrade go ahead of other Gold spending that turn. In the first pass of this test the engine refused the upgrades whenever the AI's own purchases took the Gold first.
3. Hold 2 Oil for them: spare Oil is about 0, so the Fighters must displace a ground build.
4. Air Power timing is fine in four of six games (rivals 5 to 23 turns behind the human); forcing research gained 14 turns in the worst one and nothing elsewhere.

Not covered, noticed in passing: the air reference (`.claude/skills/legatum-rules/references/air.md`) quotes strike strengths 114 (Bomber) and 103 (Fighter); `data::unit_stats` gives 77 and 70 today. And a Biplane cannot be upgraded at all once its owner knows Stealth Technology and has no spare Silicon, because the engine takes it to the newest form.
