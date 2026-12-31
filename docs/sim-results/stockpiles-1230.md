# Stockpiles against per-turn supply (2026-12-30, #4200)

Six random empires, Hard, all 13 peoples. **Best to worst win rate is 3.5x with stockpiles, against 5.4x on master as it was before #4187. The 1.5x bar is not met.** #4187 alone has since brought master to 2.3x, and stockpiles have not been measured with it, so this is not an improvement on today's master. The human gate fails.

- Run: https://github.com/samcorcos/legatum/actions/runs/52721904304 (2,000 paired games, seeds 4400001 to 4402000, not used before, no panics)
- Baseline `46d54ad25b` (master with Provinces), candidate `efb5dfde0f` (stockpiles)
- Both sides were measured before the mission trees that need a fight (#4187, rules 205). Stockpiles and those trees have not been measured together. On its own, #4187 took the best people's win rate over the worst's from 5.2 to 2.3 (`docs/status/ai-landings/2026-12/30-missions-need-a-fight.md`).

## Win rates

| People | Seats | Master | Stockpiles | Change | Seats won only with stockpiles / only on master |
|---|---:|---:|---:|---:|---|
| Athens | 955 | 178/955 (18.6%) | 135/955 (14.1%) | -4.5 pp | +81/-124 (p=0.003) |
| Aztecs | 888 | 48/888 (5.4%) | 94/888 (10.6%) | +5.2 pp | +75/-29 (p=0.000) |
| Byzantium | 932 | 125/932 (13.4%) | 130/932 (13.9%) | +0.5 pp | +92/-87 (p=0.765) |
| Celts | 916 | 145/916 (15.8%) | 132/916 (14.4%) | -1.4 pp | +91/-104 (p=0.390) |
| Egypt | 925 | 242/925 (26.2%) | 247/925 (26.7%) | +0.5 pp | +112/-107 (p=0.787) |
| Germany | 931 | 236/931 (25.3%) | 183/931 (19.7%) | -5.7 pp | +87/-140 (p=0.001) |
| Inca | 903 | 157/903 (17.4%) | 150/903 (16.6%) | -0.8 pp | +76/-83 (p=0.634) |
| India | 913 | 57/913 (6.2%) | 112/913 (12.3%) | +6.0 pp | +92/-37 (p=0.000) |
| Mongols | 914 | 133/914 (14.6%) | 167/914 (18.3%) | +3.7 pp | +100/-66 (p=0.010) |
| Rome | 901 | 149/901 (16.5%) | 148/901 (16.4%) | -0.1 pp | +92/-93 (p=1.000) |
| Russia | 945 | 197/945 (20.8%) | 217/945 (23.0%) | +2.1 pp | +118/-98 (p=0.196) |
| Sparta | 930 | 56/930 (6.0%) | 70/930 (7.5%) | +1.5 pp | +51/-37 (p=0.165) |
| Switzerland | 947 | 277/947 (29.3%) | 215/947 (22.7%) | -6.5 pp | +88/-150 (p=0.000) |

- Best and worst: Switzerland 29.3% and the Aztecs 5.4% on master; Egypt 26.7% and Sparta 7.5% with stockpiles.
- Germany fell from 25.3% to 19.7% and the Inca went from 17.4% to 16.6% (within noise).
- Each people has 888 to 955 seats, fewer than the 1,536 we ask for to settle one people's rate.
- The median game is 266 turns in both. The slowest tenth went from 308 turns to 316.
- **More games end by conquest:** 95 of 2,000 games were won by taking capitals and 2 by elimination, against 1 and 0 on master. The cause was not studied.

## Stock held: median, and what the top tenth holds

| Turn | Iron | Coal | Niter | Oil | Steel | Munitions | Machines | Silicon | Microchips |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 50 | 8 (60) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 0 (0) | 0 (0) |
| 100 | 94 (269) | 0 (403) | 0 (129) | 0 (0) | 0 (25) | 0 (0) | 0 (0) | 0 (0) | 0 (0) |
| 150 | 155 (481) | 30 (1105) | 10 (732) | 0 (149) | 25 (93) | 0 (22) | 0 (13) | 0 (0) | 0 (0) |
| 200 | 234 (807) | 87 (1915) | 30 (1468) | 10 (593) | 81 (272) | 0 (62) | 0 (65) | 0 (140) | 0 (0) |
| 250 | 379 (1294) | 206 (2719) | 84 (2278) | 10 (1079) | 167 (509) | 0 (154) | 8 (133) | 18 (861) | 0 (30) |
| 300 | 572 (1742) | 315 (3599) | 283 (3028) | 25 (1575) | 240 (726) | 22 (306) | 15 (186) | 130 (1649) | 0 (86) |

## Uses of 10 so far, mean per empire

| Turn | Iron | Coal | Niter | Oil | Steel | Munitions | Machines | Silicon | Microchips |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 50 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 | 0.0 |
| 100 | 0.8 | 0.0 | 0.0 | 0.0 | 0.8 | 0.0 | 0.0 | 0.0 | 0.0 |
| 150 | 2.7 | 0.0 | 0.1 | 0.0 | 5.8 | 0.9 | 0.1 | 0.0 | 0.0 |
| 200 | 4.2 | 0.0 | 0.4 | 0.0 | 11.2 | 3.3 | 3.3 | 0.0 | 0.0 |
| 250 | 5.2 | 0.0 | 1.1 | 0.0 | 14.1 | 7.7 | 9.7 | 0.0 | 1.0 |
| 300 | 6.1 | 0.0 | 2.0 | 0.0 | 16.4 | 13.3 | 19.9 | 0.0 | 4.8 |

Only builds, purchases, upgrades and Siege count here. What works turn into goods each turn is left out, so Coal, Oil and Silicon show almost no uses.

## Shortages: cities that can't start something for want of a material

Mean cities per empire, and the share of empires with at least one such city.

| Turn | Iron | Coal | Niter | Oil | Steel | Munitions | Machines | Silicon | Microchips |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 50 | 0.27 (21%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 100 | 0.33 (16%) | 1.81 (45%) | 2.11 (53%) | 0.00 (0%) | 3.46 (77%) | 3.64 (67%) | 0.00 (0%) | 0.00 (0%) | 0.00 (0%) |
| 150 | 0.19 (8%) | 2.23 (45%) | 2.42 (49%) | 0.00 (0%) | 1.56 (36%) | 5.11 (90%) | 0.79 (42%) | 0.00 (0%) | 0.00 (0%) |
| 200 | 0.07 (3%) | 2.12 (36%) | 2.13 (38%) | 1.08 (18%) | 0.37 (12%) | 5.20 (82%) | 2.37 (59%) | 1.36 (23%) | 2.69 (31%) |
| 250 | 0.03 (2%) | 1.73 (27%) | 0.85 (16%) | 0.61 (15%) | 0.18 (6%) | 4.30 (67%) | 2.79 (55%) | 2.16 (40%) | 5.89 (79%) |
| 300 | 0.02 (1%) | 1.19 (18%) | 0.34 (6%) | 0.06 (3%) | 0.11 (3%) | 3.05 (48%) | 2.61 (53%) | 1.76 (32%) | 5.43 (79%) |

Materials are short and plentiful at the same time. At turn 200 the median empire holds 234 Iron and no Munitions, and 82% have a city that lacks Munitions for something.

## Deals

| Turn | Empires alive | Material deals per empire | Empires with one |
|---|---:|---:|---:|
| 50 | 11525 | 0.00 | 0% |
| 100 | 11456 | 0.02 | 2% |
| 150 | 11328 | 0.26 | 15% |
| 200 | 10969 | 1.33 | 40% |
| 250 | 7268 | 2.83 | 58% |
| 300 | 1907 | 4.57 | 72% |

Can the AI's prices be farmed? Two tests in `deals.rs` cover it. `no_purchase_and_sale_with_one_ai_gives_free_gold`: buying from an AI and selling back to it always loses Gold, however it is split. `an_ai_stops_paying_a_reseller_once_its_uses_are_covered`: an AI pays a reseller only for materials it still has a use for, then nothing, this turn or later. A player can still profit once by carrying goods from an AI with plenty to one in need.

## Saving up for a mass upgrade

| Win rate | Master | Stockpiles |
|---|---:|---:|
| Expanders (45% of empires) | 27.6% | 27.7% |
| Rushers (39%) | 7.5% | 7.3% |
| Economic (9%) | 11.2% | 13.6% |

These are the simulator's own labels (`crates/sim/src/diversity.rs::classify`). Expanders and rushers did not move. Economic empires went from 11.2% to 13.6%.

Win rate by cities at turn 150 and the most units ever upgraded in one turn by then:

| Cities | 0 or 1 | 2 | 3 or 4 | 5 or more |
|---|---:|---:|---:|---:|
| 1 to 4 | 1.5% of 2,218 | 3.0% of 701 | 3.3% of 212 | 3.3% of 30 |
| 5 to 7 | 12.4% of 2,294 | 19.0% of 1,755 | 23.4% of 1,029 | 23.1% of 173 |
| 8 to 11 | 29.6% of 1,044 | 35.4% of 977 | 41.0% of 676 | 43.4% of 152 |

City count matters more than the size of the biggest upgrade. **This does not test the plan itself:** no AI saves up on purpose to upgrade its whole army at once, so how strong that is for a person is unknown. It needs playtests, or an AI that does it.

## Human gate

**`Gate: FAIL`** (`tools/sim/human_bench.py`, all three parts, all splits, `46d54ad25b` against `eb2c792cb8`).

This does not hold the merge. The gate limits changes to Hard's defaults, not deliberate rules changes ([README](human-bench/README.md)), and stockpiles are a rules change the maintainer asked for.

| Part | Master | Stockpiles |
|---|---:|---:|
| Checkpoints held or won | 118 of 224 | 96 of 224 (10 gained, 32 lost, p = 0.001) |
| - defense | 86 of 96 | 96 of 96 |
| - stop the leader | 32 of 64 | 0 of 64 |
| - timing push | 0 of 64 | 0 of 64 |
| Proxy stopped by Hard | 16 of 16 | 16 of 16 |
| Recorded games | | no metric outside its margin |

- All 32 lost runs come from two positions, each 16 of 16 before and 0 of 16 now: `war-sparta-next-door-t101` (train) and `war-swiss-tepid-t220` (held out, so not traced). The 10 gained are all `aztecs-hold-chalco-texcoco`.
- The two builds do not start 11 of the 14 positions from the same state: a position saved before stockpiles opens with ten turns of deposit income in stock. `human_bench.py report` refuses to pair states that differ, so the candidate's state hash was relabelled in a copy of its results. No result was changed.
- In the Sparta position the Mongols offer Sparta Peace on turn 107 on master, and Sparta then takes a city from Athens. With stockpiles the offer does not come and Sparta stays in the Mongol war. With every empire's opening stock emptied, or only Sparta's and the Mongols', Sparta wins again; emptying only one empire's leaves it lost.
- **Why the offer is missing: an earlier order differs and the war goes another way. It is not a fault in how the AI reads stock.** Traced on `dbd04b4bda`, opening stock as saved against emptied:
  - Turn 101, the first difference: with the saved stock the Mongols put Siege on three units (`UpgradeSiege` for units 32, 77 and 53) with their 30 Iron. Without it those units march. Sparta also starts a Crossbowman instead of an Archer.
  - Turns 101 to 103: every term of the Mongols' Peace score towards Sparta is the same in both games, so Siege is not counted as strength. The first score to differ is army advantage on turn 104, 15 against 16. Through turn 107 both games refuse Peace for the same reason: the Mongols' plan is to contain Sparta.
  - Units that rested to take Siege end up in other places. From turn 105 two units stay by the Mongol city 25 in the saved game and leave it in the emptied one. On turn 108 enemies near that city press with 31 against a defense of 11 in the emptied game, so the Mongols count as endangered, plan for Peace and offer it. In the saved game the defense is 67 against 61, so they fight on.
  - Emptying only the Mongols' stock brings the offer back on turn 108, but Sparta, with its own stock, then declares war on Byzantium instead of Athens.

### With Limited wars as the standard rules (2026-12-30, #4166)

The same three parts, for stockpiles on top of Limited wars. Baseline: `c66010c3c0` (#4169) merged with master `203e26beb3`, a local merge that was not pushed. Candidate: `df7230e31f`. Both include #4336, so only stockpiles differ.

| Part | Limited wars | Limited wars and stockpiles | Gate |
|---|---:|---:|---|
| Recorded games, hybrid counter | 18.0% | 19.1% | PASS (all recorded games) |
| Recorded games, storm counter | 27.7% | 27.7% | |
| Proxy stopped by Hard | 16 of 16 | 16 of 16 | PASS |
| Checkpoints held or won | 127 of 224 | 110 of 224 (1 gained, 18 lost) | no verdict; a FAIL by the tool's rule |
| - defense | 96 of 96 | 96 of 96 | |
| - stop the leader | 31 of 64 | 14 of 64 | |
| - timing push | 0 of 64 | 0 of 64 | |

- The tool gave no verdict on the checkpoints because the two builds load different starting states, as above. The raw results were paired ignoring only the state hash.
- 16 of the 18 lost runs are `war-swiss-tepid-t220`, 16 of 16 before and 0 of 16 now. It is held out, so it was not traced and the cause is unknown. The other two are `war-sparta-next-door-t101`, which also gained one: 15 of 16 before, 14 of 16 now.

## Stock held and uses, by people (means)

Turn 100:

| Empire | Iron held/uses | Coal held/uses | Niter held/uses | Oil held/uses | Steel held/uses | Munitions held/uses | Machines held/uses | Silicon held/uses | Microchips held/uses | material deals |
|---|---|---|---|---|---|---|---|---|---|---|
| Athens | 134/0.7 | 136/0.0 | 40/0.0 | 0/0.0 | 6/0.6 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.02 |
| Aztecs | 108/0.8 | 128/0.0 | 29/0.0 | 0/0.0 | 10/0.8 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.04 |
| Byzantium | 127/0.7 | 143/0.0 | 35/0.0 | 0/0.0 | 8/0.4 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.04 |
| Celts | 125/0.6 | 133/0.0 | 32/0.0 | 0/0.0 | 7/0.4 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.03 |
| Egypt | 81/0.9 | 104/0.0 | 46/0.0 | 0/0.0 | 10/0.7 | 2/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.02 |
| Germany | 229/0.5 | 268/0.0 | 57/0.0 | 0/0.0 | 14/2.3 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.02 |
| Inca | 117/0.7 | 132/0.0 | 28/0.0 | 0/0.0 | 4/0.8 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.04 |
| India | 116/0.9 | 105/0.0 | 47/0.0 | 0/0.0 | 12/1.0 | 1/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.02 |
| Mongols | 110/1.2 | 98/0.0 | 40/0.0 | 0/0.0 | 11/1.3 | 1/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.01 |
| Rome | 77/0.7 | 85/0.0 | 32/0.0 | 0/0.0 | 4/0.7 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.01 |
| Russia | 138/1.1 | 147/0.0 | 36/0.0 | 0/0.0 | 9/1.2 | 1/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.03 |
| Sparta | 76/0.2 | 100/0.0 | 9/0.0 | 0/0.0 | 2/0.1 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.00 |
| Switzerland | 107/0.8 | 114/0.0 | 27/0.0 | 0/0.0 | 9/0.5 | 0/0.0 | 0/0.0 | 0/0.0 | 0/0.0 | 0.02 |

Turn 150:

| Empire | Iron held/uses | Coal held/uses | Niter held/uses | Oil held/uses | Steel held/uses | Munitions held/uses | Machines held/uses | Silicon held/uses | Microchips held/uses | material deals |
|---|---|---|---|---|---|---|---|---|---|---|
| Athens | 225/2.8 | 376/0.0 | 215/0.0 | 42/0.0 | 40/4.8 | 6/0.7 | 4/0.1 | 0/0.0 | 0/0.0 | 0.29 |
| Aztecs | 195/2.7 | 370/0.0 | 184/0.1 | 41/0.0 | 50/4.5 | 6/1.0 | 5/0.1 | 0/0.0 | 0/0.0 | 0.30 |
| Byzantium | 223/3.0 | 417/0.0 | 242/0.0 | 52/0.0 | 49/4.7 | 8/0.8 | 5/0.1 | 0/0.0 | 0/0.0 | 0.31 |
| Celts | 216/2.7 | 394/0.0 | 207/0.0 | 39/0.0 | 40/4.7 | 7/0.9 | 4/0.1 | 0/0.0 | 0/0.0 | 0.32 |
| Egypt | 128/3.1 | 282/0.0 | 290/0.5 | 49/0.0 | 36/6.7 | 14/1.9 | 4/0.2 | 0/0.0 | 0/0.0 | 0.23 |
| Germany | 462/2.6 | 793/0.0 | 393/0.1 | 79/0.0 | 53/8.9 | 8/0.9 | 4/0.1 | 0/0.0 | 0/0.0 | 0.25 |
| Inca | 195/2.6 | 375/0.0 | 197/0.1 | 37/0.0 | 33/5.5 | 5/1.2 | 3/0.1 | 0/0.0 | 0/0.0 | 0.31 |
| India | 189/2.7 | 306/0.0 | 261/0.0 | 41/0.0 | 37/6.5 | 11/1.2 | 4/0.2 | 0/0.0 | 0/0.0 | 0.29 |
| Mongols | 185/2.6 | 283/0.0 | 247/0.0 | 34/0.0 | 30/8.6 | 8/0.8 | 2/0.1 | 0/0.0 | 0/0.0 | 0.22 |
| Rome | 152/2.5 | 244/0.0 | 193/0.1 | 33/0.0 | 29/5.3 | 5/0.6 | 3/0.1 | 0/0.0 | 0/0.0 | 0.16 |
| Russia | 219/3.1 | 406/0.0 | 221/0.1 | 48/0.0 | 37/8.6 | 7/1.2 | 3/0.1 | 0/0.0 | 0/0.0 | 0.28 |
| Sparta | 162/1.5 | 336/0.0 | 137/0.0 | 14/0.0 | 20/1.9 | 2/0.1 | 0/0.0 | 0/0.0 | 0/0.0 | 0.11 |
| Switzerland | 186/2.7 | 337/0.0 | 182/0.0 | 39/0.0 | 39/5.3 | 5/0.5 | 3/0.1 | 0/0.0 | 0/0.0 | 0.32 |

Turn 200:

| Empire | Iron held/uses | Coal held/uses | Niter held/uses | Oil held/uses | Steel held/uses | Munitions held/uses | Machines held/uses | Silicon held/uses | Microchips held/uses | material deals |
|---|---|---|---|---|---|---|---|---|---|---|
| Athens | 363/4.2 | 655/0.0 | 425/0.4 | 163/0.0 | 121/9.9 | 17/3.0 | 23/3.1 | 60/0.0 | 1/0.0 | 1.44 |
| Aztecs | 322/4.2 | 648/0.0 | 371/0.5 | 169/0.0 | 141/7.5 | 18/3.6 | 32/3.0 | 36/0.0 | 1/0.0 | 1.84 |
| Byzantium | 362/4.6 | 748/0.0 | 501/0.1 | 215/0.0 | 141/9.3 | 22/3.3 | 33/4.1 | 45/0.0 | 1/0.0 | 1.48 |
| Celts | 343/4.2 | 692/0.0 | 413/0.2 | 172/0.0 | 114/9.9 | 18/3.3 | 25/3.4 | 37/0.0 | 0/0.0 | 1.59 |
| Egypt | 178/4.5 | 475/0.0 | 586/1.4 | 230/0.0 | 107/12.6 | 34/4.9 | 18/4.0 | 42/0.0 | 1/0.1 | 1.08 |
| Germany | 826/4.7 | 1413/0.0 | 820/0.5 | 381/0.0 | 179/14.3 | 20/3.1 | 24/3.9 | 70/0.0 | 1/0.0 | 1.33 |
| Inca | 306/4.3 | 662/0.0 | 405/0.5 | 170/0.0 | 115/10.2 | 21/3.9 | 18/2.9 | 30/0.0 | 1/0.0 | 0.75 |
| India | 292/3.9 | 535/0.0 | 529/0.3 | 166/0.0 | 101/11.2 | 27/5.0 | 18/3.9 | 31/0.0 | 1/0.1 | 1.31 |
| Mongols | 312/3.6 | 491/0.0 | 502/0.2 | 175/0.0 | 65/16.8 | 21/2.6 | 11/2.7 | 19/0.0 | 0/0.0 | 1.23 |
| Rome | 292/4.2 | 450/0.0 | 408/0.4 | 151/0.0 | 106/11.3 | 16/2.2 | 18/2.9 | 37/0.0 | 1/0.0 | 1.27 |
| Russia | 343/4.6 | 700/0.0 | 441/0.7 | 208/0.0 | 113/16.1 | 16/4.6 | 17/4.3 | 45/0.0 | 0/0.0 | 1.21 |
| Sparta | 238/3.1 | 611/0.0 | 313/0.0 | 113/0.0 | 76/6.7 | 7/1.0 | 9/1.0 | 7/0.0 | 0/0.0 | 1.05 |
| Switzerland | 289/4.5 | 594/0.0 | 376/0.3 | 172/0.0 | 108/11.2 | 14/2.6 | 19/3.2 | 35/0.0 | 0/0.0 | 1.64 |
