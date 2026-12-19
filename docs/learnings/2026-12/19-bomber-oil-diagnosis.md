## 2026-12-19: Why Hard in the recorded bomber seat has no Oil for Bombers: the human claimed free Oil, kept his Gold and kept Oil out of his army (#2237)

> **Status (2026-12-19, review of PR 2238):** the `oil_claim` gene and `air/oil.rs` were removed before merge; only this diagnosis and the `HILL_OIL` trace ship. The tables below measure the deleted gene.

**Diagnosis.** In the same seat, from the same position, the recorded human reached Air Power with 3 to 7 spare Oil and 2,100 to 3,800 Gold and bought his Bombers within a few turns. Hard reached it with no spare Oil and under 1,100 Gold. Three differences account for it, all visible in a turn-by-turn trace:

1. **Hard spends the treasury on Oil ground units as soon as Combustion is known.** Byzantium: 1,203 Gold on turn 135, 33 on turn 138 (Rifleman upgrades to Trench Infantry and an Early Tank). The human upgraded one unit and kept five Riflemen.
2. **The human claims the free Oil beside his borders; Hard mostly does not.** A deposit supplies 2 Oil as soon as the tile is owned; a well adds 1. Egypt: the human went from 2 deposits to 4 (4 Oil to 9) by turn 174. Hard stayed on 2 deposits all game, with a free Oil tile 3 tiles from one of its cities and 700 to 1,900 Gold in hand. Hard buys strategic tiles only as the Mongols, Byzantium and Rome, only tiles that touch its border, and only above the routine Gold reserve.
3. **The human holds his Gold through the Air Power research and buys Bombers the turn it lands.** Egypt: four Bombers bought on one turn (3,822 Gold to 581). Hard buys at most one Bomber a turn, and has neither the Oil nor the Gold.

Oil Wells are a minor part: Hard left owned deposits unimproved for 10 to 31 turns (one in Byzantium never got its well in 65 turns), because a city only chooses a well when it is idle. Each well is 1 Oil. The human did not hurry his wells either.

### Trace: Byzantium (`air-byz-preflight`, Combustion known from turn 135, Air Power on turn 154 in both)

Hard is salt 1 of `--mode hard`; the human is his recorded orders replayed against today's AI (`--mode tape`, salt 0), checked against the unit list in the recording (5 Riflemen, 1 Trench Infantry, 1 Howitzer from turn 145 to 185). Columns: Gold, Oil supplied, what holds Oil, spare Oil, owned Oil deposits without a well, military units.

| Turn | Hard: Gold | Oil | held by | spare | no well | army | Human: Gold | Oil | held by | spare | no well | army |
|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---:|---:|
| 135 | 1,203 | 7 | none | 7 | 2 | 5 | 1,203 | 7 | none | 7 | 2 | 5 |
| 138 | 33 | 7 | 1 Early Tank, 2 Trench Infantry; under way 2 Howitzer, 2 Trench Infantry | 0 | 3 | 8 | 1,167 | 7 | 1 Howitzer; under way 1 Trench Infantry | 5 | 2 | 7 |
| 141 | 38 | 9 | 1 Early Tank, 3 Trench Infantry; under way 2 Howitzer, 2 Trench Infantry | 1 | 3 | 8 | 1,274 | 7 | 1 Howitzer; under way 1 Trench Infantry | 5 | 2 | 6 |
| 144 | 91 | 7 | 1 Early Tank, 4 Trench Infantry; under way 2 Howitzer, 2 Trench Infantry | -2 | 2 | 8 | 1,426 | 7 | 1 Howitzer; under way 1 Trench Infantry | 5 | 2 | 6 |
| 147 | 159 | 5 | 1 Early Tank, 1 Howitzer, 5 Trench Infantry; under way 1 Howitzer, 1 Trench Infantry | -4 | 2 | 10 | 1,583 | 7 | 1 Howitzer, 1 Trench Infantry | 5 | 2 | 6 |
| 150 | 302 | 7 | 1 Early Tank, 2 Howitzer, 5 Trench Infantry; under way 1 Trench Infantry | -2 | 2 | 12 | 1,764 | 4 | 1 Trench Infantry | 3 | 2 | 5 |
| 153 | 444 | 7 | 1 Early Tank, 2 Howitzer, 5 Trench Infantry; under way 1 Trench Infantry | -2 | 2 | 14 | 1,974 | 4 | 1 Trench Infantry | 3 | 2 | 5 |
| 156 | 143 | 7 | 1 Early Tank, 1 Howitzer, 5 Trench Infantry; under way 1 Trench Infantry | -1 | 2 | 16 | 2,188 | 4 | 1 Trench Infantry | 3 | 2 | 5 |

- Hard's supply moves between 4 and 9 because rival units stand on its deposits (each blocks 2 or 3 Oil for the turn) and it loses a city on turn 144; its units are short of Oil from turn 143.
- After Air Power Hard's freed Oil goes to the Fighter guard (a Fighter on turn 168, four Jet Fighters under way from turn 178). It never bases a Bomber. On turn 196 a Levy holds its Oil and supply is 0 for the rest of the game.
- In the replay the human loses a city to today's AI on turn 149 (supply 7 to 4); in the recording he held 10 to 11 cities, founded one on the free Oil at (9,23) by turn 152, and bought Bombers on turns 155, 156 and 163.

### Trace: Egypt (`air-egypt-preflight`, Combustion known from turn 162; Air Power on turn 182 for Hard, 184 for the human)

| Turn | Hard: Gold | Oil | held by | spare | no well | army | Human: Gold | Oil | held by | spare | no well | army |
|---:|---:|---:|---|---:|---:|---:|---:|---:|---|---:|---:|---:|
| 162 | 2,272 | 4 | 1 Howitzer | 3 | 2 | 3 | 2,272 | 4 | 1 Howitzer | 3 | 2 | 3 |
| 165 | 1,720 | 4 | 1 Howitzer; under way 2 Early Tank | 1 | 2 | 4 | 2,409 | 4 | 1 Early Tank, 1 Howitzer | 2 | 2 | 4 |
| 168 | 1,927 | 4 | 1 Howitzer; under way 2 Early Tank, 1 Trench Infantry | 0 | 2 | 4 | 2,660 | 4 | 1 Early Tank, 1 Howitzer | 2 | 2 | 4 |
| 171 | 1,516 | 4 | 1 Early Tank, 1 Howitzer; under way 1 Early Tank, 1 Trench Infantry | 0 | 2 | 7 | 2,861 | 4 | 1 Early Tank, 1 Howitzer | 2 | 2 | 5 |
| 174 | 1,162 | 5 | 2 Early Tank, 1 Howitzer, 1 Trench Infantry; under way 1 Biplane | 0 | 1 | 9 | 3,054 | 9 | 1 Early Tank, 1 Howitzer | 7 | 3 | 5 |
| 177 | 744 | 5 | 2 Early Tank, 1 Trench Infantry; under way 1 Biplane, 1 Stock Exchange | 0 | 1 | 11 | 3,165 | 9 | 1 Howitzer, 1 Tank | 7 | 3 | 5 |
| 180 | 940 | 6 | 2 Early Tank, 1 Trench Infantry; under way 1 Biplane, 1 Stock Exchange | 1 | 0 | 11 | 3,347 | 9 | 1 Howitzer, 1 Tank | 7 | 3 | 5 |
| 183 | 851 | 6 | 2 Early Tank, 1 Stock Exchange, 1 Trench Infantry; under way 2 Biplane | 0 | 0 | 10 | 3,538 | 9 | 1 Howitzer, 1 Tank | 7 | 3 | 5 |
| 186 | 1,071 | 6 | 2 Early Tank, 1 Stock Exchange, 1 Trench Infantry; under way 2 Biplane | 0 | 0 | 9 | 3,751 | 9 | 1 Howitzer, 1 Tank | 7 | 3 | 5 |

- The human founds a seventh city on turn 173 that brings two Oil deposits (4 Oil to 9), and on turn 187 buys four Bombers at once; a fifth is built by turn 197.
- Hard holds 6 Oil all game: 2 Early Tanks, a Trench Infantry, a Stock Exchange and two guard aircraft. The free deposit at (16,28), 3 tiles from one of its cities, is never claimed.

The trace is `HILL_OIL=<salt>:<arm>` on `hill_suite` (stderr, one JSON line a turn: Gold, Oil supplied and spare, what holds it, deposits without a well, free Oil within 3 tiles, this turn's orders that take Oil).

### Four behaviours, one gene each, measured alone (#2237)

Method: the six `air-*-preflight` fixtures, `hill_suite --mode hard --seat-arm only` (only the bomber seat gets the gene; the five rivals are shipped Hard), to turn 350 (Germany 388), 32 paired salts a fixture, twice (salts 1 to 32 and 33 to 64), on `sim-example.yml`. Keep rule: peak Bombers and strikes landed rise on at least two fixtures and the seat's wins and captures do not fall.

| Gene | What it does |
|---|---|
| `oil_claim` | From Combustion, buy the explored free Oil tiles inside a city's work radius; when the deposit does not touch the border, buy the free tile between first. Above the ordinary Gold reserve. |
| `oil_wells` | An owned Oil deposit gets its well at once: bought with spare Gold, or built next by its city. |
| `bomber_fund` 3 | While Air Power is being researched or known, hold the Gold for up to 3 Bombers there is spare Oil for, and buy that many in one turn. |
| `bomber_retire` 3 | At war with Air Power, under 3 Bombers and no spare Oil: disband one ground unit a turn that uses Oil and stands clear of the enemy, keeping two. |

Pooled, 192 paired games a sample (commit `21d46e87e`; runs `50426077692` to `50426280091` and `50427542264` to `50427727589`):

| Arm | Seat wins (1 to 32) | (33 to 64) | Captures | | Peak Bombers | | Strikes landed | |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| control | 63 | 64 | 6.92 | 6.71 | 2.40 | 2.68 | 33.5 | 36.7 |
| `oil_claim` | 65 | 75 | 7.74 | 7.61 | 2.79 | 2.98 | 40.9 | 39.6 |
| `oil_wells` | 62 | 71 | 7.75 | 7.45 | 2.91 | 2.95 | 42.0 | 43.1 |
| `bomber_retire` | 70 | 62 | 7.18 | 6.90 | 2.72 | 2.85 | 36.4 | 38.3 |
| `bomber_fund` | 68 | not run | 6.83 | | 2.43 | | 33.7 | |
| claim and wells | 59 (with fund) | 66 | 7.00 | 7.09 | 3.02 | 3.06 | 39.4 | 41.3 |
| claim and retire | not run | 65 | | 7.31 | | 3.01 | | 39.7 |

By fixture, both samples together (wins of 64; captures; peak Bombers and strikes landed as first sample / second sample):

| Fixture | control | `oil_claim` | `oil_wells` | `bomber_retire` |
|---|---|---|---|---|
| Byzantium | 7; 1.86; 0.69 / 0.53; 6.0 / 5.7 | 10; 2.34; 0.50 / 0.66; 7.3 / 6.1 | 9; 2.49; 1.06 / 1.06; 10.3 / 11.7 | 6; 1.79; 0.94 / 1.12; 8.8 / 12.9 |
| Egypt | 9; 4.31; 0.75 / 0.66; 6.8 / 6.0 | 17; 5.28; 1.06 / 1.22; 9.3 / 11.8 | 11; 3.96; 0.66 / 0.78; 4.6 / 5.8 | 9; 4.56; 0.94 / 0.75; 7.1 / 6.7 |
| Inca | 9; 3.62; 1.34 / 1.56; 21.7 / 22.2 | same games (the Inca have no Gold) | 5; 3.39; 1.22 / 1.34; 16.1 / 19.8 | same games |
| Mongols | 21; 6.62; 1.97 / 2.28; 22.4 / 23.1 | 15; 6.42; 2.00 / 2.09; 22.2 / 20.9 | 17; 6.61; 1.66 / 2.38; 19.3 / 26.8 | 16; 6.11; 2.09 / 2.19; 24.4 / 21.8 |
| Athens | 48; 12.38; 3.72 / 4.09; 91.2 / 101.9 | 49; 13.25; 3.91 / 4.06; 103.4 / 96.9 | 44; 12.85; 4.66 / 4.97; 105.1 / 119.0 | 43; 11.67; 3.81 / 4.72; 94.4 / 101.1 |
| Germany | 33; 12.08; 5.94 / 6.97; 52.8 / 61.5 | 40; 15.14; 7.91 / 8.28; 81.4 / 79.7 | 47; 16.32; 8.22 / 7.16; 96.6 / 75.7 | 49; 14.47; 7.19 / 6.78; 62.2 / 65.2 |

- **`oil_claim`: deleted after review** (it failed its census gate twice and bought no significant wins, so no off-by-default gene ships; the code is in this PR's history, commit `b44622c9`, and the `HILL_OIL` trace stays in `hill_suite`). Peak Bombers and strikes landed rise in both samples in Egypt and Germany; pooled wins 127 to 140 of 384 (+54/-41), captures 6.82 to 7.68. The Mongols' six wins fewer did not repeat on the later commits (below).
- **`oil_wells`: deleted.** It raises Bombers in Byzantium, Athens and Germany, but the seat's wins and captures fall in the Inca seat (9 to 5 wins, strikes 22 to 18) and captures and strikes fall in Egypt in both samples; with `oil_claim` it adds 0.1 Bombers and the pair wins 125 of 384 against 140 for `oil_claim` alone. Its build path is also unreliable: other passes replaced the well under way (Byzantium, turns 140 to 145).
- **`bomber_retire`: deleted.** Bombers and strikes rise in both samples only in Byzantium; captures fall in Byzantium, Athens and the Mongols; pooled wins 70 then 62. In a traced Byzantium game it disbanded six units and based no Bomber: the Fighter guard took the freed Oil.
- **`bomber_fund`: deleted.** Nothing moved (peak Bombers 2.40 to 2.43). The fund only holds Gold for Oil that is spare, and in the seats that lack Bombers no Oil is spare.

### With the gene on by default (`e8326efad`; the seat is shipped Hard, the other arm sets `oil_claim` 0; salts 1 to 64; runs `50429960027` to `50430085305`, which interleave with another session's)

The first version read the city's list of buyable tiles, which only a full view carries: `hill_suite` plans from full views, the game and `legatum-sim` from decision views, where the list is empty and the gene would have done nothing. The shipped version works from the city's territory and `tile_base_price`, as the Mongol tile purchase does, and is what this table measures.

| Fixture | n | Wins: off | on | Captures: off | on | Peak Bombers: off | on | Strikes landed: off | on |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Byzantium | 64 | 8 | 7 | 1.52 | 1.94 | 0.36 | 0.53 | 2.3 | 5.5 |
| Egypt | 64 | 8 | 7 | 4.31 | 5.20 | 0.67 | 1.08 | 6.6 | 11.2 |
| Inca | 64 | 8 | 8 | 2.45 | 2.45 | 0.75 | 0.75 | 13.3 | 13.3 |
| Mongols | 64 | 19 | 18 | 6.31 | 6.55 | 2.16 | 2.14 | 24.0 | 23.5 |
| Athens | 64 | 47 | 44 | 12.12 | 13.17 | 4.16 | 4.09 | 90.2 | 91.5 |
| Germany | 64 | 33 | 41 | 12.19 | 15.55 | 6.08 | 8.08 | 57.4 | 82.6 |
| pooled | 384 | 123 | 125 | 6.49 | 7.48 | 2.36 | 2.78 | 32.3 | 37.9 |

The seat takes one more city a game and flies 0.4 more Bombers; it does not win more often (the pooled +13 wins of the first two samples were noise).

- **Human gate** (`tools/sim/human_bench.py run`, one build, `oil_claim` 0 against 1): `Gate: PASS`. Recorded games unchanged (they end by turn 100, before Combustion), Proxy 16/16 stopped in both arms, checkpoints equal but `aztecs-hold-chalco-texcoco` 12/16 to 16/16.

### After merging `master` (`a6c6e75c7`, which adds `air_front_era` 2 from PR 2236; same arms, salts 1 to 64; runs `50432850083` to `50432916668`)

| Fixture | n | Wins: off | on | Captures: off | on | Peak Bombers: off | on | Strikes landed: off | on |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Byzantium | 64 | 12 | 12 | 2.03 | 2.72 | 0.53 | 0.83 | 5.3 | 6.9 |
| Egypt | 64 | 5 | 9 | 3.98 | 4.48 | 0.59 | 0.91 | 5.3 | 8.1 |
| Inca | 64 | 13 | 13 | 2.64 | 2.64 | 0.50 | 0.50 | 9.3 | 9.3 |
| Mongols | 64 | 32 | 32 | 7.19 | 7.05 | 2.20 | 2.34 | 19.5 | 21.3 |
| Athens | 64 | 41 | 43 | 11.91 | 13.00 | 3.62 | 4.05 | 82.8 | 89.8 |
| Germany | 64 | 38 | 35 | 14.05 | 14.25 | 6.19 | 7.64 | 48.0 | 62.7 |
| pooled | 384 | 141 | 144 (+51/-48, p = 0.84) | 6.97 | 7.36 | 2.27 | 2.71 | 28.4 | 33.0 |

Peak Bombers and strikes landed rise on five of six fixtures; wins are level.

### The census stopped the default

Two six-player Hard censuses, 1,024 paired games each, all factions at random (`ai-bench.yml`), `oil_claim` on against `master`:

| Run | Candidate | Baseline | Seeds | Best faction: base | cand | Worst: base | cand | Band: base | cand |
|---|---|---|---|---|---|---|---|---:|---:|
| `50430096017` | `e8326efad` | `0206ad19b` | 921001 to 922024 | Sparta 21.1% | Russia 23.0% | India 12.4% | India 11.9% | 1.70x | 1.93x |
| `50432847254` | `a6c6e75c7` | `907a2e54b` | 923001 to 924024 | Sparta 20.0% | Sparta 21.6% | Mongols 12.1% | Mongols 11.3% | 1.65x | 1.91x |

No faction moved significantly in either (smallest p: Russia +4.2 points, +54/-35, p = 0.056, in the first; it was 88 to 88 in the second), and the faction on top differs between the two, so this reads as noise: with both censuses pooled the band is 1.65x (Sparta 20.5%, Mongols 12.4%) against 1.67x (Russia 21.1%, Mongols 12.6%). But the rule for a default is that the band must not widen, it widened in both, and the gene buys no wins on the fixtures. `oil_claim` ships at 0; Hard plays exactly as on `master` (the pinned tape is unchanged). Turning it on needs a behaviour that wins games with the Oil, or a census large enough to bound the band.

### The goal is not met: what is left

Hard in the Byzantium and Egypt seats still peaks at 0.5 and 1.1 Bombers where the human flew 5 to 7. Even with `oil_claim` on, Hard in the Byzantium and Egypt seats peaks at 0.8 and 0.9 Bombers. With `oil_claim` and wells Hard reaches the human's 9 Oil in Egypt by turn 164, and still bases one Bomber: four guard Biplanes and three ground units take the Oil before Air Power is being researched, which is when the 3-Oil Bomber reserve of `air_offense` starts. What the trace says is still open:

- **The Gold goes at Combustion.** Hard spends the treasury on Rifleman upgrades and an Early Tank within three turns. The human's Bombers were bought, not built. A Gold fund only helps once there is Oil to spend it on, so it has to be measured together with an Oil change, not alone.
- **Four guard Fighters and three Bombers compete for 6 to 9 Oil.** The guard takes its Oil first (Biplanes from Flight), and it is what keeps the seat alive (`18-bomber-cover-memory.md`). A seat with 6 Oil cannot do both; nothing tried here chooses between them.
- **Free Oil no border reaches needs a Settler.** In Byzantium the deposit at (9,23) is 3 tiles from a city and cannot be bought; the human founded a city on it. Not tried: valuing a city site by the Oil it would claim once Combustion is known.
- Not tried either: weighting rival cities that hold Oil as targets (`supply_value.rs` already counts the rival aircraft a captured Oil city grounds).
