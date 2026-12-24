# Hard Mongols Turn 1–35 3-Horseman Opening (Unwalled Survival)

**Context:** Across 9,721 baseline 6-player Hard FFA games on `master`, Mongols (`11.11%`) was the sole win-rate outlier among the 13 factions (the other 12 sit between `14.79%` and `21.13%`). Diagnosing 445 baseline Mongols games revealed that **12.6%** of Mongols games ended in elimination by Turn 50 (vs `3.8%` for all other factions), with a median death turn of **Turn 32** — and **100% (55/55)** of those Turn 1–50 deaths came from early Sparta (`48`) and Rome (`7`) rushes into an unwalled 1–2 city Karakorum that had built zero early combat units before starting Granary/Settler.

**What worked:** Adding a proactive Turn 1–35 capital opening in `crates/ai/src/production.rs::choose_item_inner` (gated on `self.mongol_horde()`, so Easy/Normal and non-Mongols are bit-identical): while Karakorum is the sole city, `turn <= 35`, and `tally.army < 4`, prioritize `Horseman`. Building 3 cheap Horsemen (4 total combat units including the starting Horseman from rules 124) deters Turn 15–30 Sparta/Rome rushes before war is declared, escorts early Settlers, and feeds Keshig upgrades when `Horsemanship` finishes.

**Why 3 Horsemen is the sweet spot (same 1,024-game `12001001` screen):**
- Baseline (0 built): `111/1024 (10.84%)`, VP share `11.77%`, Turn 1–50 deaths `13.6%`, Turn-50 cities `2.95`
- 2 Horsemen (`tally.army < 3`): `130/1024 (12.70%, +1.86 pp)`, VP share `12.86%`, Turn 1–50 deaths `10.6%`, Turn-50 cities `3.16`
- **3 Horsemen (`tally.army < 4`):** **`135/1024 (13.18%, +2.34 pp)`**, VP share **`13.42% (+1.65 pp)`**, Turn 1–50 deaths **`4.0%`**, Turn-50 cities **`3.27`**
- 4 Horsemen (`tally.army < 5`): `103/1024 (10.06%, -0.78 pp)`, Turn 1–50 deaths `4.3%`, Turn-50 cities `3.05` (4th Horseman delays expansion)
- 2 Horsemen + 1 Archer: `107/1024 (10.45%, -0.39 pp)` (132-Production Archer slows opening and cannot upgrade to Keshigs)

**4,096-game untouched held-out verification (`--include-faction mongols`, `k=0,jt,vf,wp`, 0 panics):**
- Block 1 (`13001001..13003048`, 2,048g, run `51632794934`): Mongols `227 → 256 (+29, 11.08% → 12.50%, +1.42 pp)`, VP share `12.15% → 13.53% (+1.37 pp)`, Turn 1–50 deaths `10.7% → 1.9%`
- Block 2 (`14001001..14003048`, 2,048g, run `51635787436`): Mongols `233 → 290 (+57, 11.38% → 14.16%, +2.78 pp, p = 0.0057)`, VP share `12.55% → 14.30% (+1.76 pp)`, Turn 1–50 deaths `11.4% → 2.3%`
- **Combined untouched held-out (4,096g):** Mongols **`460/4,096 (11.23%) → 546/4,096 (13.33%)` (`+86` wins, `+2.10 pp`, `+430/-344`, exact two-sided McNemar `p = 0.0022`)**, VP share **`12.35% → 13.91% (+1.56 pp)`**, Turn 1–50 deaths **`11.1% → 2.1%` (-81.1%; vs Sparta `21.9% → 4.8%`; non-Sparta `3.7% → 0.2%`)**, end-of-game survival **`58.8% → 64.3% (+5.5 pp)`**, Turn-50 cities **`3.04 → 3.31`**, turn time unchanged (`avg 2.9 ms`).

**3-part `tools/sim/human_bench.py` (`--mode all`, 64 salts):**
- `proxy`: **Gate: PASS** (`16/16` stopped, 0 panics).
- `checkpoints` (14 scenarios): **Gate: PASS** (`+0.0 pp` across all 14).
- `replay` (256 paired runs): **`Gate: FAIL`** on `replay race cities: 5.2 -> 4.7 (-0.5 cities, interval -0.9 to -0.1)` (`rome-2` `5.7 -> 4.5`, `inca-1` `3.5 -> 2.5`; held-out `rome-3` `5.6 -> 5.8`), while `hybrid counter` improved `30.1% -> 41.4% (+11.3 pp)`, `storm conquest` improved `64.8% -> 57.8% (-7.0 pp)`, and `storm counter` improved `32.0% -> 37.5% (+5.5 pp)`. Because the diff is 100% bit-exact for Rome and Inca and changes only Hard Mongols (a rival in all four recorded games), the hypothesized cause of the `race cities` drop is the stronger Mongol neighbor crowding/contesting the unchanged Rome/Inca seat (untraced). Escalated to the maintainer for an explicit `Gate: FAIL` exception rather than weakening the Mongols opening.
