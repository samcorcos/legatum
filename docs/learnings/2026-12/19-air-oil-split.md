## 2026-12-19: Making one guard aircraft in three a Bomber adds a Bomber and 7 strikes a game, wins nothing, and costs Rome (#2237)

**Nothing shipped: both genes, `air_guard_bomber_every` and `air_guard_oil_pct`, were measured and deleted; this file and its numbers are what remains (the code is in PR 2259's history, commit `a1d930b9d`).** Follow-up to `19-bomber-oil-diagnosis.md`, on `master` after `air_front_era` 2 and `air_guard_fighters` 5 (PR 2236). Hard plays as on `master`.

### How Hard splits its Oil now (one traced game a fixture, `HILL_OIL=1:control`)

- **Egypt, 6 Oil.** The guard ends with four Jet Fighters and ground units hold the other two. The one Bomber, bought the turn Air Power lands, is shot down within seven turns and never replaced: every Oil freed after that goes to the guard, which is still below 5.
- **Germany, 12 Oil.** Four ground units, four Jet Fighters; Bombers are built one at a time and lost one at a time.
- **Byzantium, 5 to 7 Oil.** No aircraft at all in this game. Ground units hold 8 Oil (five Trench Infantry, two Howitzers, an Early Tank) against a supply of 5 to 7, so spare Oil is negative from turn 143. The split there is ground against air, not guard against Bombers.

### Two behaviours, one gene each

Method as before: six `air-*-preflight` fixtures, `hill_suite --mode hard --seat-arm only`, to turn 350 (Germany 388), 32 paired salts a fixture, `sim-example.yml`. Arm names carry a tag and the fixture, so another session's runs cannot be mistaken for these.

| Gene | What it does |
|---|---|
| `air_guard_oil_pct` 50 | The guard counts at most half the Oil we are supplied (at least one Fighter). |
| `air_guard_bomber_every` N | At war with Air Power known, one aircraft in every N the guard starts is a Bomber, put into production in the guard's own pass and finished once started: one is owed while Bombers number fewer than Fighters / (N - 1). |

Pooled, 192 paired games a sample (commit `11ecd4460`; runs `50443188570` to `50443226503`, salts 1 to 32, and `50444884034` to `50444919772`, salts 33 to 64):

| Arm | Seat wins (1 to 32) | (33 to 64) | Captures | | Peak Bombers | | Strikes landed | |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| control | 68 | 69 | 6.92 | 6.98 | 2.28 | 2.29 | 31.5 | 30.6 |
| `air_guard_oil_pct` 50 | 72 | not run | 7.07 | | 2.34 | | 31.6 | |
| `air_guard_bomber_every` 3 | 68 | 67 | 7.27 | 6.99 | 3.33 | 3.33 | 39.1 | 39.9 |
| `air_guard_bomber_every` 2 | 76 | 59 | 7.06 | 6.43 | 4.64 | 4.51 | 42.7 | 41.8 |
| both (50 and 3) | 69 | not run | 7.38 | | 3.44 | | 39.1 | |

- **`air_guard_oil_pct`: deleted.** Nothing moved. Capping the guard leaves Oil spare, and nothing spends spare Oil on a Bomber: the Gold purchase needs a treasury the seat no longer has, and production does not pick one.
- **`air_guard_bomber_every` 2: not kept.** Twice the Bombers, but wins swing from +8 to -10 between samples and captures fall in the second (Germany 13.94 to 11.72).
- **`air_guard_bomber_every` 3: carried forward to the census, then deleted (below).** Peak Bombers and strikes landed rise on all six fixtures in both samples; pooled wins and captures are level.

### One in three, on against off, two more samples

Salts 65 to 96 at `d03126ba5` (runs `50446441307` to `50446481167`), and salts 1 to 32 again after merging `master` at `bc50e5c68` (runs `50449160176` to `50449203242`; `master` had gained `strategic_supply_priority`, PR 2256, and `oil_claim`, PR 2238, off):

| Sample | Wins: off | on | Captures: off | on | Peak Bombers: off | on | Strikes landed: off | on |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| salts 65 to 96 | 55 | 60 | 6.96 | 6.85 | 2.30 | 3.29 | 30.0 | 37.7 |
| after the merge, salts 1 to 32 | 72 | 64 (+22/-30, p = 0.33) | 6.99 | 7.01 | 2.29 | 3.33 | 31.2 | 36.9 |
| all four samples, 768 paired games | 264 | 259 | 6.97 | 7.03 | 2.29 | 3.32 | 30.9 | 38.5 |

By fixture after the merge (wins of 32; captures; peak Bombers; strikes landed), off then on: Byzantium 4; 2.34; 0.50; 5.3 then 5; 2.44; 1.06; 7.6. Egypt 8; 4.44; 0.53; 4.7 then 10; 4.75; 1.03; 6.5. Inca 6; 2.22; 0.47; 9.5 then 5; 2.88; 1.22; 10.2. Mongols 13; 7.69; 2.34; 21.0 then 8; 7.47; 3.84; 30.8. Athens 22; 12.94; 4.22; 93.2 then 19; 12.09; 4.47; 94.0. Germany 19; 12.31; 5.66; 53.7 then 17; 12.41; 8.38; 72.3. Egypt's wins fell in the first two samples (15 to 7 of 64) and not in the next two (10 to 11).

The gene does what it says, every time: one more Bomber at the peak and 6 to 9 more strikes landed a game. It does not turn them into cities or wins. Byzantium and Egypt reach 1.0 Bombers, not the human's 5 to 7.

### The defence does not weaken

Six `air-*-build` fixtures, `--mode hybrid --end 350` (Germany 388), salts 1 to 32, at `bc50e5c68` (runs `50449286122` to `50449323005`); here the five Hard rivals carry the gene and the seat replays the human's Bomber rush. `tools/sim/air_contest_report.py`:

| | Bomber-seat wins | Strikes landed | Intercepted | Seat Bombers shot down | Cities taken after Air Power | Defender Fighters (avg / peak) |
|---|---:|---:|---:|---:|---:|---:|
| off | 8/192 | 71.6 | 9.4 | 5.6 | 4.12 | 7.6 / 13.8 |
| one in three | 9/192 (+4/-3) | 64.5 | 7.8 | 4.9 | 3.82 | 6.5 / 11.6 |

The rivals hold one Fighter fewer and the human still lands fewer strikes and takes fewer cities, because their Bombers hit his army. The off arm here (8/192, 71.6) is weaker than the 5/192 and 60.6 in `19-air-goal-finding.md`. The end turns are not the cause: both runs end at turn 350 and Germany at 388, on salts 1 to 32. The run is deterministic for a commit, and the commit differs: that number is `master` at `0206ad19b`, this one `28ba3152b` plus this branch, which adds PR 2256 (`strategic_supply_priority` 1, Hard buys and mines strategic deposits). That PR is the likely cause; it was not isolated here. A first run of this table without `--end` stopped at the end of each recording, where no seat has won (0/192 in both arms, 33.6 to 32.8 strikes landed); it is not comparable with the bar.

### The census stopped the default

Six-player Hard, all factions at random, 1,024 paired games each (`ai-bench.yml`), one in three on against the commit it branched from:

| Run | Candidate | Baseline | Seeds | Best faction: base | cand | Worst: base | cand | Band: base | cand |
|---|---|---|---|---|---|---|---|---:|---:|
| `50446383859` | `d03126ba5` | `0291ac697` | 925001 to 926024 | Byzantium 22.0% | Byzantium 20.1% | Celts 11.8% | Mongols 11.8% | 1.86x | 1.70x |
| `50449156687` | `bc50e5c68` | `28ba3152b` | 927001 to 928024 | Switzerland 20.3% | Switzerland 21.2% | Mongols 12.7% | Celts 11.9% | 1.60x | 1.78x |

- **Rome falls in both:** 78 to 65 of 469 (+19/-32, p = 0.092) and 80 to 66 of 483 (+20/-34, p = 0.076); together 158 to 131 of 952, +39/-66. India falls in the second only (75 to 59 of 479, p = 0.026; 62 to 64 in the first). No faction rises significantly.
- The band narrows in the first census and widens in the second. The rule for a default is that it must not widen, and a faction falling in two independent censuses is the kind of change pillar 8 forbids.
- **Human gate** (`tools/sim/human_bench.py run`, gene 0 against 3): `Gate: PASS`.

So the gene is deleted: a behaviour that does not ship is not left behind a flag. Why Rome loses with it is not traced; the likely reading is that a seat which wins by its ground army (Rome's Legions) gives up a Fighter and 400 to 450 Production for a Bomber it then loses.

### What this says about the lead

Splitting the Oil differently between Fighters and Bombers is not what separates Hard from the human. The human's Bombers arrived four at once, bought with a treasury he had kept, onto rivals with no Fighters yet; Hard's arrive one at a time, 15 to 20 turns apart, into a guard, and die. More Oil for Bombers buys more of the same. Still open from `19-bomber-oil-diagnosis.md`: keeping the Gold from Combustion so the Bombers land together (measured together with an Oil source, since alone it did nothing), and in Byzantium the ground army holding more Oil than the seat is supplied.
