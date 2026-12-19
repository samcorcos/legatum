## 2026-12-19: Why Hard in the recorded bomber seat has no Oil for Bombers: the human claimed free Oil, kept his Gold and kept Oil out of his army (#2237)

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
