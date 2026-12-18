## 2026-12-18: Hard guards its front with Fighters: recorded Bomber rushes land 59% fewer strikes and win 6/192 instead of 25/192; the last two wins are runaway games (#2205)

**Result against bar A (bomber seat wins at most 4/192, at most 60 strikes landed a game): strikes met, wins not.** With Hard defending from what it can see, the recorded human Bomber rushes go from 25/192 wins and 144.2 strikes landed a game to 6/192 (exact McNemar p = 0.0003, +4/-23) and 58.5. Three of the six wins are in `air-athens-build`, where air defence is not what loses the game (below). Follows `18-contested-air-test.md`, which showed a test harness with sight of the enemy's hangars could do it; this is the AI doing it from its own view.

- **What shipped (Hard only, all in `crates/ai/src/params.rs`, each off at 0).**
  - The air front (`air/front.rs`). A rival counts as basing aircraft when one was seen in a hangar, named in a battle report in the last 40 turns, or (`air_front_era` 1) its public era is Air Power's or later. It is a threat while at War with us or, with no such war, while one of its known cities is within its Bombers' reach of one of ours. The front's bases are our cities within a Fighter's guard radius of a city it can strike, nearest its cities first, leaving out a city with an enemy melee unit beside it.
  - `air_front_rebase` 1: Fighters (not Biplanes) stand in those bases, nearest first, 2 per hangar.
  - `air_front_hold` 2: while the threat exists a Fighter does not strike, except at enemy units within two tiles of one of our cities.
  - `air_guard_upgrade` 1: a Biplane becomes a Fighter as soon as the Gold is there, never a Bomber, and the Gold for it is held back from other spending.
  - `air_guard_fighters` 4: keep 4 guard aircraft. The missing ones are put into production (a Biplane before Air Power, to upgrade), first in a city whose build under way already holds Oil, then in the most productive cities, in at most a third of them, and no other pass may replace one under way unless an enemy army threatens that city.
- **Method.** One default-off gene per behaviour, measured alone and then together as inline arms (`hill_suite --arms NAME=@gene:value+gene:value`), on the six `air-*-build` fixtures, 32 paired salts each, `--mode hybrid` (the human's recorded orders; Hard flies his aircraft), on `sim-example.yml`. In these runs the seat's aircraft fly by the old logic in every arm, as when the bar was set. Summaries: `tools/sim/air_contest_report.py`.

### Why shipped Hard did not defend (one traced game per fixture)

- Four of five defenders in `air-byz-build` never based an aircraft: spare Oil was 0 for the whole air age, and the one with Oil built Bombers.
- Where defenders did own Jet Fighters (`air-mongols-build`), they stood 13 to 23 tiles from the bomber seat. A Fighter guards 4.
- The AI's own evidence was never the problem: its view showed the seat's aircraft within a turn or two of the first strike.

### The harness's behaviours taken apart first (commit `946455c19`, runs `50296364697` to `50296483630`; `--air-guard NAME=2:LETTERS`)

| Overlay arm | Seat wins | Strikes landed |
|---|---:|---:|
| control | 25/192 | 144.2 |
| all behaviours | 1/192 | 50.1 |
| no research steering | 1/192 | 52.5 |
| no Gold buying | 1/192 | 51.5 |
| no Oil holding | 2/192 | 53.8 |
| upgrade, hold, rebase (no new aircraft) | 8/192 | 83.2 |
| make aircraft, no hold or rebase | 5/192 | 92.2 |
| hold and rebase only | 32/192 | 177.8 |

Holding Biplanes on guard without upgrading them is worse than doing nothing. Research steering, buying and Oil holding add little; upgrading, making and placing real Fighters carry it.

### Each gene alone, then together (192 paired runs per arm)

| Arm | Seat wins | Strikes landed | Intercepted | Bombers shot down | Seat's captures after Air Power | Defenders' Fighters (average, all together) |
|---|---:|---:|---:|---:|---:|---:|
| control | 25 | 144.2 | 6.9 | 3.8 | 4.68 | 1.6 |
| rebase alone | 17 | 115.2 | 6.4 | 4.3 | 4.06 | 1.4 |
| hold 1 alone | 23 | 144.1 | 7.3 | 4.2 | 4.74 | 1.7 |
| upgrade alone | 26 | 143.6 | 7.0 | 4.0 | 4.70 | 1.5 |
| fighters 2 alone | 10 | 94.2 | 8.4 | 5.2 | 3.94 | 3.4 |
| rebase, hold 1, upgrade | 14 | 110.8 | 7.6 | 4.8 | 4.34 | 1.7 |
| those and fighters 2 | 9 | 75.1 | 10.1 | 7.0 | 4.00 | 3.8 |
| and `air_front_era` | 7 | 64.2 | 12.6 | 8.5 | 3.95 | 5.0 |
| fighters 3, era, hold 1 | 8 | 62.7 | 11.8 | 8.0 | 4.18 | 5.6 |
| fighters 3, era, hold 2 | 10 | 62.6 | 10.3 | 6.9 | 3.67 | 4.9 |
| fighters 3, era, no hold | 13 | 78.6 | 9.2 | 7.0 | 4.00 | 4.4 |
| **fighters 4, era, hold 2 (shipped)** | **6** | **58.5** | 9.9 | 7.2 | 3.71 | 5.7 |
| fighters 5, era, hold 2 | 5 | 57.7 | 10.8 | 7.4 | 3.71 | 6.1 |
| fighters 6, era, hold 2 | 5 | 63.4 | 12.2 | 8.4 | 3.79 | 6.6 |
| shipped, without the era gene | 6 | 70.1 | 9.3 | 6.2 | 3.56 | 4.5 |
| shipped, Biplanes not built before Air Power | 13 | 67.9 | 11.0 | 7.5 | 4.00 | 5.4 |

Commits and runs: singles and first combinations `96483d686` (`50302056348` to `50302180656`) and `3d8270595` (`50307731996` to `50307850771`); era `eefb61f56` (`50312385104` to `50312517349`); hold 2 `f6959a719` (`50316290104` to `50316421880`); counts `5e656bc55` (`50323232475` to `50323369586`) and `81b425ea1` (`50329470205` to `50329607491`).

- Hold and upgrade do nothing alone (an empire with no real Fighter has nothing to hold, and no Biplane to upgrade) and pay once Fighters exist: with fighters 3, taking hold away costs 16 strikes landed a game.
- Hold 2 against hold 1 lands the same strikes; its mechanism is the seat's captures, which fall on four fixtures (Germany 9.34 to 6.94, Byzantium 1.22 to 0.75, Egypt 1.47 to 1.16, Mongols 1.66 to 1.25).
- The first production gene scored a Fighter in the normal production scorer and barely built any: that loop only looks again at idle cities and combat builds. The second version set production directly and still built none, because another pass set Trench Infantry back over the Fighter every turn (one defender flipped between the two for 20 turns). It needs both the direct order and the rule that a guard build is finished once started.

### Per fixture, shipped arm against control (wins; strikes landed)

| Fixture | control | shipped |
|---|---|---|
| `air-athens-build` | 4/32; 211.4 | 3/32; 193.5 |
| `air-byz-build` | 8/32; 154.6 | 1/32; 40.7 |
| `air-egypt-build` | 2/32; 56.8 | 0/32; 19.4 |
| `air-germany-build` | 4/32; 258.0 | 0/32; 62.8 |
| `air-inca-build` | 0/32; 90.0 | 0/32; 26.3 |
| `air-mongols-build` | 7/32; 94.4 | 2/32; 8.6 |

### What blocks the last two wins

- **`air-athens-build` is not an air game.** In the traced game the seat learns Air Power at turn 153 and its rivals 28 to 74 turns later; the four it is fighting are down to 1 to 5 cities by turn 216. Without that fixture the shipped arm is 3/160 and 31.6 strikes landed. The harness with sight of the hangars got 0/32 there but still let 155.6 strikes land; no arm of ours moved its wins outside noise (1 to 7 of 32).
- **Win counts this small are noisy.** Any change to the defenders flips a few replays both ways (the shipped arm gains 4 seat wins and removes 23). Arms that differ by one Fighter moved between 5 and 13 wins.
- Raising `air_tech` to 400 for every faction, to reach Air Power sooner, made it worse: 11/192 and 63.1 strikes landed against 6/192 and 58.5 (Athens 3/32 either way).

### Tried and deleted (do not retry blind)

- `air_guard_buy` (buy one missing Fighter a turn in a front base): 10/192 and 95.8 strikes landed against 10/192 and 94.2 without it. The defenders have the Gold but no spare Oil, so the purchase is refused.
- `air_guard_oil` (hold spare Oil for the missing Fighters): 10/192 and 75.3 with it, 10/192 and 75.5 without. Spare Oil is already 0; the Fighter gets its Oil by replacing a ground build that holds it.
- Not building Biplanes before Air Power: 13/192 and 67.9 against 6/192 and 58.5. The early Biplane is what becomes a Fighter the turn Air Power lands.

### On the final commit (`f4d44108b`, runs `50336667074` to `50336816106`)

Here Hard also flies the seat's aircraft with the new strike rule (`18-bomber-cover-memory.md`), in both arms, so the seat is a harder opponent than the one the bar was set against: against the old defence it lands 163.3 strikes a game (144.2 before) and wins 25/192; against the shipped defence 75.4 and 8/192 (p = 0.0023, +6/-23). Germany 293.3 to 132.1, Byzantium 193.5 to 59.5, Mongols 14/32 to 4/32.

After merging master (`91582fb3f`, runs `50340920127` to `50341055983`; master had changed Hard's Gold and Bomber buying in #2208): old defence 27/192 and 133.5 strikes landed, shipped defence 9/192 (p = 0.0009, +5/-23) and 67.7. Interceptions 3.7 to 9.0, Bombers shot down 1.6 to 5.2, defenders' Fighters 1.9 to 6.5. Germany 5/32 to 0/32 (295.1 to 148.4), Mongols 12/32 to 6/32 (106.6 to 29.2), Egypt 7/32 to 3/32 (124.0 to 27.4).

### No harm (bar C)

**The pillar 8 band (best faction at most 1.5x the worst) is not met, before or after: 1.95x on the baseline, 1.75x with the change.** The change narrows it and takes most from the three factions at the top.

- Six-player Hard census, 3,200 paired games, random lobbies from all 13 factions, seeds 912001 to 913600 and 914001 to 915600, baseline `54f51081a`, candidates `87e21b628` and `f4d44108b` (same behaviour; `ai-bench.yml` runs `50330644493` and `50337018552`). No panics.

| Faction | Seats | Baseline | Candidate | Flips (exact McNemar p) |
|---|---:|---:|---:|---|
| Athens | 1,447 | 22.3% | 19.4% | +104/-145 (0.011) |
| Aztecs | 1,470 | 13.1% | 16.3% | +120/-73 (0.001) |
| Byzantium | 1,503 | 16.3% | 18.4% | +141/-109 (0.050) |
| Celts | 1,485 | 14.1% | 13.3% | +99/-111 (0.45) |
| Egypt | 1,478 | 23.0% | 20.8% | +112/-145 (0.046) |
| Germany | 1,456 | 16.7% | 17.4% | +122/-112 (0.56) |
| Inca | 1,489 | 22.8% | 18.9% | +88/-147 (< 0.001) |
| India | 1,532 | 13.4% | 14.0% | +82/-73 (0.52) |
| Mongols | 1,461 | 15.4% | 15.1% | +73/-78 (0.75) |
| Rome | 1,491 | 11.8% | 11.9% | +77/-76 (1.0) |
| Russia | 1,505 | 18.1% | 19.0% | +131/-117 (0.41) |
| Sparta | 1,461 | 15.9% | 18.8% | +141/-99 (0.008) |
| Switzerland | 1,422 | 13.5% | 13.4% | +88/-89 (1.0) |

- Best and worst: baseline Egypt 23.0% and Rome 11.8% (1.95x); candidate Egypt 20.8% and Rome 11.9% (1.75x). The first 1,600 games alone read 1.84x to 1.53x and the second 2.26x to 2.03x, so one census of 1,600 does not fix the ratio to better than about 0.25.
- Third census, on the merged head `91582fb3f` against master `b9c6f2037` (1,600 paired games, seeds 916001 to 917600, run `50341244534`, no panics): best and worst go from Egypt 24.3% and Rome 10.0% (2.43x) to Byzantium 20.2% and Rome 10.9% (1.85x). The one move that clears p = 0.05 is Egypt, 24.3% to 18.0% (+43/-89, p < 0.001). Master's Inca had already fallen to 15.4% from other work.
- Athens, Egypt and Inca, the three factions above 22%, each lose 2 to 4 points; they were the ones winning with Bombers nobody met. Aztecs and Sparta gain 3. Rome, the worst, does not move: closing the band from the bottom is not an air question.
- Human gate (`tools/sim/human_bench.py`, every game and checkpoint): `Gate: PASS` on `f4d44108b` against `54f51081a` and again on the merged head `91582fb3f` against master `b9c6f2037`. Every recorded-game and checkpoint number is unchanged; the gate's games end before aircraft exist.
