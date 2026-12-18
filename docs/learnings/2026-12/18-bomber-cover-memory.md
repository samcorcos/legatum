## 2026-12-18: Hard's Bombers stop flying into Fighters they have already met: half the losses per strike, more strikes landed; escorts, longer rests and a larger force did nothing (#2205)

**Result against bar B (against a guard of two Fighters per rival, the bomber seat wins at least as often as against today's defence and loses fewer Bombers per strike landed): met on the final commit, 67/192 against 63/192, and 0.066 Bombers lost per strike landed against 0.173.** Most of the win gain comes from the seat's own new Fighter guard (`18-air-guard-front.md`), not from its Bombers; the strike rule alone gives 49/192.

- **What shipped.** `bomber_avoid_cover` 12 (Hard only). An air strike takes no return fire, so a strike that comes back damaged, or does not come back, met a Fighter on guard. The brain keeps its own strike orders for one turn (`air::AirMemory`), reads the interception from its aircraft's health, and for 12 turns no aircraft of ours strikes within a Fighter's guard radius (4) of that target. Rebasing for strike value leaves those targets out too. It uses nothing the player cannot see: the battle report names the interceptor's owner and kind, not its base, so the rule works from the target.
- **Why.** One traced `air-germany-preflight` game against the guard: Hard sent all five Jet Bombers at full health at turn 211, lost four by turn 214 (a Jet Fighter kills a Bomber in one interception), rebuilt, and did it again: 12 lost for 20 strikes landed.
- **Method.** The six `air-*-preflight` fixtures, `--mode hard` (Hard plays the bomber seat from before Air Power), 32 paired salts each, `--seat-arm only` (only the seat gets the arm; the rivals are shipped Hard with the test guard `--air-guard NAME=2` on top).

### Arms (192 paired runs each; commits `93ac04717`, `300d24ad1` and `5e656bc55`; runs `50308793060` to `50308917886`, `50317979069` to `50318106955` and `50323396470` to `50323540476`)

| Seat arm, against the guard of 2 | Seat wins | Strikes landed | Intercepted | Bombers shot down | Lost per strike landed | Peak Bombers |
|---|---:|---:|---:|---:|---:|---:|
| old Hard against today's defence (no guard) | 63 | 71.4 | 5.0 | 2.9 | 0.040 | 3.3 |
| old Hard | 43 | 31.7 | 9.6 | 5.5 | 0.173 | 2.6 |
| **avoid 12 (shipped)** | **49** | **40.8** | 6.8 | 3.6 | 0.089 | 3.1 |
| avoid 25 | 48 | 39.7 | 5.9 | 3.1 | 0.078 | 3.2 |
| rest until 90 health | 40 | 31.1 | 9.5 | 5.4 | 0.174 | 2.7 |
| avoid 12 and rest | 54 | 40.7 | 6.9 | 3.6 | 0.089 | 3.2 |
| avoid, rest, escort | 53 | 40.7 | 7.6 | 3.6 | 0.088 | 3.1 |
| avoid 12, force 6 | 54 | 43.1 | 7.2 | 4.0 | 0.092 | 3.5 |
| avoid 12, force 5 | 44 | 39.7 | 7.2 | 4.0 | 0.100 | 3.4 |

Avoid shows in the counts on five fixtures: Germany 51.1 to 76.2 strikes landed and 13.6 to 10.2 Bombers shot down (wins 4 to 9 of 32), Athens 94.6 to 104.0 and 8.3 to 2.8, Mongols 16.9 to 26.5 and 4.6 to 3.3, Inca 15.2 to 22.3, Egypt 6.9 to 9.0.

### Tried and deleted (do not retry blind)

- **Escort** (`bomber_escort`: our Fighters strike into known cover first, since the rules meet strikes lowest aircraft id first and a Fighter trades evenly with a Fighter; a Bomber follows once as many go ahead of it as Fighters were met there in one turn). Interceptions rose 6.9 to 7.6, strikes landed and Bombers lost did not move, wins 53 against 54. Hard in the bomber seat rarely owns Fighters with lower ids than its Bombers in strike range (a Fighter strikes 5 tiles, a Bomber 8).
- **Rest longer** (`bomber_rest_full`: after an interception a damaged aircraft rests until 90 health instead of 50). Alone: 40 wins, same losses. A Jet Fighter kills at any health, and avoiding the cover removes the second interception anyway.
- **Larger force** (`bomber_force`: keep Oil for 6 Bombers instead of 3 and buy up to 6 instead of 4). Peak Bombers 3.1 to 3.5; strikes landed rose only in Germany (76.2 to 89.9); wins 54 with 6, 44 with 5, 50 with 6 and avoid 20. Without a guard, 64/192 against 63/192. In three fixtures (Byzantium, Egypt, Inca) Hard in the seat has no spare Oil from turn 150 on (-4 to 0) and builds at most one Bomber whatever it reserves; the human in the same seats flew 5. A first version that kept the Oil from Flight on idled it for the 20 to 40 turns before Air Power and cost captures (Mongols 6.09 to 4.44).
- **A longer memory** (25 turns) is the same as 12.

### On the final commit (`f4d44108b`, runs `50336842945` to `50336989115`; the seat is shipped Hard with every new default)

| Rivals | Seat wins | Strikes landed | Bombers shot down | Lost per strike landed |
|---|---:|---:|---:|---:|
| old defence | 82/192 | 78.5 | 1.1 | 0.014 |
| old defence and the test guard of 2 | 67/192 (p = 0.067, +22/-37) | 39.6 | 2.6 | 0.066 |
| shipped defence | 62/192 (p = 0.019, +23/-43) | 40.0 | 3.3 | 0.083 |

After merging master (`91582fb3f`, runs `50341082722` to `50341217600`): old defence 84/192 (70.2 strikes landed, 0.017 lost per strike), old defence and the guard of 2 70/192 (p = 0.070, +19/-33; 38.1; 0.075), shipped defence 63/192 (p = 0.014, +23/-44; 33.5; 0.116).

- The seat wins 82 against the old defence where old Hard won 63: its own Fighter guard keeps the other five empires' Bombers off it. So the new seat beats the bar's number against the guard (67 against 63, or the 55 measured on 2026-12-18) while Fighters still cost it 15 wins (p = 0.067).
- Germany is where Bombers decide: 25/32 against the old defence, 16/32 against the guard, 15/32 against the shipped defence.

### What is left for the attacker

- Strikes landed against a guard are still half of the uncontested number (39.6 against 78.5). The cities the army is attacking are the ones under cover.
- Not tried: sending the ground army at the Fighters' bases first (aircraft are lost with their city; the base is one of the owner's cities within 4 tiles of the interception), and decoys (a Biplane with a low id draws the interception for 340 Production).
- Hard out of Oil in the bomber seat is an economy problem, not an air one: by Air Power its Oil is already in Trench Infantry and buildings.
