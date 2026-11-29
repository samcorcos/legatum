# Egypt's Nile Food at 200%, 175% and 150%: paired census with held-out seeds

2026-11-28. Measurement only: no rule, AI, default or pin change, and no rules bump. Historical rules 67 evidence from scripted Hard AI in every seat: it is not a validation of rules 68 or 69, and it does not select a shipping value. For issue #439 (Nile Food from 200% to 150%), which asks for a paired 150% against 200% comparison. Reports, all on master `0d54a50e` (rules 67): `docs/sim-results/2026-11-28-census-nile200-main.md`, `-nile175-main.md`, `-nile150-main.md`, `-nile200-heldout.md`, `-nile175-heldout.md`, `-nile150-heldout.md`.

- **Why:** the rules 67 census (`28-census-eleven-factions-rules67.md`) read 11.1 best/worst with Egypt at 35.5%, on one seed range, with held-out seeds not run. Issue #439 proposes 150% and cannot land until #426 merges, but the lever it changes already exists as a rules experiment (`--rules-experiment egypt-nile-food=N`, `crates/core/src/experiments.rs`), so the effect can be measured now without touching the default.
- **Design:** the census design unchanged (`--all-factions`, 8 Hard seats, 2,112 games, 1,536 seats per faction), three arms (200%, the default, with no flag; 175%; 150%) on two seed ranges: the census seeds 9311003 to 9313114 and held-out seeds 9411003 to 9413114, never run before. Within a range every arm plays the same seeds and rosters, so each change is paired per game. 12,672 games, 0 panics, 0 stalls, about 31 minutes an arm on 8 cores.
- **Run:** `cargo run --release -p legatum-sim -- --players 8 --difficulty hard --all-factions --games 2112 --seed 9311003 --label census-nile200-main`; add `--rules-experiment egypt-nile-food=175` or `=150` for the other arms; `--seed 9411003` for the held-out range.
- **Paired change:** per faction, the mean over the 1,536 games that seat it of (won in the arm) minus (won at 200%) on the same seed, with a 95% percentile bootstrap interval over games (4,000 resamples). Win rate intervals are 95% Wilson.
- **Inputs and scripts:** the six compact per-game files the analysis reads (seed, roster, winners, and each seat's city, population and capture fields; about 300 KB each, gzip), `extract.py` (runner JSON to compact file), `analyze.py` (rates, intervals, paired changes, Egyptian seat means), `charts.py`, `summary.json` and `SHA256SUMS` are pinned at [`12127e0`](https://github.com/chase-cog-ai/legatum/tree/12127e06c9c0d8649c95f222211e7bdbacc8112b). `sha256sum -c SHA256SUMS && gunzip -k *.gz && python3 analyze.py` rewrites `summary.json` byte for byte (standard library only, fixed bootstrap seed).
- **Master moved during the run** (`0d54a50e` to `6c5e57d3`); the only change under `crates/` in between is the `rush_ladder` example (#446), which these runs do not use. Master has since moved to rules 68 (#426, pillaging); none of these games were played on it.

## Census seeds (9311003 to 9313114)

Win rate per seat (wins); even is 12.5%.

| Faction | 200% (default) | 95% interval | 175% | Paired change | 150% | Paired change |
| --- | --- | --- | --- | --- | --- | --- |
| Egypt | 37.7% (579) | 35.3 to 40.1 | 15.8% (243) | −21.9 pp [−24.5, −19.1] | 6.1% (94) | −31.6 pp [−34.2, −29.0] |
| Celts | 16.6% (255) | 14.8 to 18.5 | 18.9% (291) | +2.3 pp [+0.7, +4.2] | 21.4% (328) | +4.8 pp [+2.9, +6.6] |
| Athens | 12.3% (189) | 10.8 to 14.0 | 15.5% (238) | +3.2 pp [+1.4, +5.0] | 17.6% (270) | +5.3 pp [+3.5, +7.2] |
| Germany | 13.0% (200) | 11.4 to 14.8 | 15.7% (241) | +2.7 pp [+1.0, +4.4] | 15.8% (242) | +2.7 pp [+1.1, +4.4] |
| Sparta | 10.7% (165) | 9.3 to 12.4 | 13.7% (210) | +2.9 pp [+1.2, +4.6] | 14.0% (215) | +3.3 pp [+1.6, +4.9] |
| Switzerland | 8.2% (126) | 6.9 to 9.7 | 12.6% (193) | +4.4 pp [+2.7, +6.1] | 12.4% (191) | +4.2 pp [+2.6, +5.9] |
| Byzantium | 11.3% (173) | 9.8 to 12.9 | 13.3% (204) | +2.0 pp [+0.5, +3.5] | 13.0% (200) | +1.8 pp [+0.1, +3.5] |
| Aztecs | 8.5% (130) | 7.2 to 10.0 | 11.1% (171) | +2.7 pp [+0.8, +4.6] | 12.6% (194) | +4.2 pp [+2.3, +5.9] |
| India | 9.2% (142) | 7.9 to 10.8 | 10.9% (167) | +1.6 pp [+0.1, +3.1] | 12.2% (188) | +3.0 pp [+1.4, +4.6] |
| Mongols | 5.8% (89) | 4.7 to 7.1 | 5.5% (85) | −0.3 pp [−1.5, +0.9] | 6.6% (101) | +0.8 pp [−0.4, +2.0] |
| Rome | 4.0% (62) | 3.2 to 5.1 | 4.4% (67) | +0.3 pp [−0.8, +1.4] | 5.7% (88) | +1.7 pp [+0.4, +3.0] |
| **Best/worst** | **9.3** (Egypt over Rome) | | **4.3** (Celts over Rome) | | **3.7** (Celts over Rome) | |
| Best/worst without Egypt | 4.1 | | 4.3 | | 3.7 | |
| Median end turn | 245 | | 249 | | 249 | |
| City captures per game | 25.7 | | 26.3 | | 25.4 | |

## Held-out seeds (9411003 to 9413114)

| Faction | 200% (default) | 95% interval | 175% | Paired change | 150% | Paired change |
| --- | --- | --- | --- | --- | --- | --- |
| Egypt | 37.2% (571) | 34.8 to 39.6 | 18.9% (290) | −18.3 pp [−21.2, −15.6] | 5.9% (90) | −31.3 pp [−33.9, −28.8] |
| Celts | 14.1% (217) | 12.5 to 16.0 | 16.7% (257) | +2.6 pp [+0.9, +4.3] | 17.4% (267) | +3.3 pp [+1.6, +5.1] |
| Athens | 12.7% (195) | 11.1 to 14.5 | 14.6% (225) | +2.0 pp [+0.2, +3.8] | 18.0% (277) | +5.3 pp [+3.5, +7.2] |
| Germany | 14.8% (228) | 13.2 to 16.7 | 15.6% (240) | +0.8 pp [−0.9, +2.5] | 17.5% (269) | +2.7 pp [+0.8, +4.5] |
| Sparta | 11.0% (169) | 9.5 to 12.7 | 13.6% (209) | +2.6 pp [+1.0, +4.2] | 15.2% (233) | +4.2 pp [+2.5, +5.9] |
| Switzerland | 10.2% (156) | 8.7 to 11.8 | 11.7% (180) | +1.6 pp [−0.1, +3.3] | 12.6% (194) | +2.5 pp [+0.8, +4.2] |
| Byzantium | 10.7% (164) | 9.2 to 12.3 | 11.8% (182) | +1.2 pp [−0.5, +2.7] | 13.7% (211) | +3.1 pp [+1.4, +4.8] |
| Aztecs | 9.4% (144) | 8.0 to 10.9 | 12.0% (185) | +2.7 pp [+0.9, +4.5] | 13.3% (204) | +3.9 pp [+2.0, +5.7] |
| India | 7.9% (122) | 6.7 to 9.4 | 10.4% (160) | +2.5 pp [+1.2, +3.8] | 11.0% (169) | +3.1 pp [+1.6, +4.6] |
| Mongols | 5.9% (91) | 4.9 to 7.2 | 7.0% (107) | +1.0 pp [−0.1, +2.2] | 6.9% (106) | +1.0 pp [−0.2, +2.2] |
| Rome | 3.4% (52) | 2.6 to 4.4 | 5.0% (77) | +1.6 pp [+0.4, +2.9] | 5.9% (91) | +2.5 pp [+1.2, +3.8] |
| **Best/worst** | **11.0** (Egypt over Rome) | | **3.8** (Egypt over Rome) | | **3.1** (Athens over Egypt) | |
| Best/worst without Egypt | 4.4 | | 3.3 | | 3.0 | |
| Median end turn | 244 | | 248 | | 247 | |
| City captures per game | 25.7 | | 25.9 | | 25.2 | |

## What was observed

Every line below is an outcome of this configuration: rules 67, the scripted Hard AI as it stood at `0d54a50e` in all eight seats, these two seed ranges.

- **The rules 67 census holds on held-out seeds.** At the default Egypt wins 37.7% and 37.2%, Rome 4.0% and 3.4%, best/worst 9.3 and 11.0. (The census itself read 35.5% and 3.2% on `7c9bb07b`; master has changed since.) At the default Rome and the Mongols are the bottom two in both ranges.
- **At 150% Egypt is at the bottom.** Egypt falls to 6.1% and 5.9% (paired −31.6 pp and −31.3 pp), level with Rome and the Mongols: second from last on the census seeds (Rome 88 wins, Egypt 94, Mongols 101) and last on the held-out seeds (Egypt 90, Rome 91, Mongols 106). Best/worst is 3.7 and 3.1, now Celts or Athens over Rome or Egypt.
- **At 175% Egypt is among the leaders.** 15.8% and 18.9% (paired −21.9 pp and −18.3 pp): second on the census seeds (Celts 18.9%, then Germany 15.7% and Athens 15.5%) and first on the held-out seeds (Celts 16.7%). Best/worst is 4.3 and 3.8. The two ranges disagree on Egypt by 3.1 points here (intervals 14.1 to 17.7 and 17.0 to 20.9), more than at 200% or 150%.
- **The lever is steep:** 0.7 to 0.9 points of Egypt win rate per point of Food from 200% to 175%, 0.4 to 0.5 from 175% to 150%. A 25-point step moves Egypt by more than the whole spread among the other ten factions.
- **What changes for Egyptian seats (census seeds, census seeds, 200% / 175% / 150%):** cities at turn 50 3.95 / 3.49 / 2.99, at turn 100 5.83 / 5.10 / 4.27; cities captured per seat 7.8 / 5.4 / 3.1; final population 70.6 / 39.6 / 20.3; eliminated 15.5% / 24.8% / 34.6%. Held-out seeds read the same (eliminated 16.8% / 25.5% / 36.9%).
- **Egypt's lost wins go mostly to the middle.** At 150% nine factions gain 1.7 to 5.3 points on the census seeds; the Mongols' change is inside noise in both ranges (+0.8 and +1.0 pp, intervals include 0) and Rome gains 1.7 and 2.5. Across all six arms Rome wins 3.4% to 5.9% and the Mongols 5.5% to 7.0%; they are the bottom two in the four 200% and 175% arms; in both 150% arms the bottom three are Egypt, Rome and the Mongols (order above). Without Egypt the spread is 3.0 to 4.4.
- **Pillar 8's 1.5x is not met in any arm.** At 175% and 150% Egypt is no longer the top outlier and the remaining spread is between the leaders and Rome and the Mongols. This run does not identify the cause of that spread.
- **Game shape barely moves:** median end turn 245 / 249 / 249 and 244 / 248 / 247; city captures per game 25.7 / 26.3 / 25.4 and 25.7 / 25.9 / 25.2.

## Hypotheses, not findings

- **AI adaptation.** The Hard Egyptian AI was tuned at 200% (`egypt_peace_army`, #322 took Egypt from 14.6% to 37.0% on rules 64). Part of Egypt's fall at 175% and 150% may be that AI playing a 200% plan with less Food, not the rule itself. A fixed-policy comparison cannot separate the two; re-tuning the Egyptian AI at the candidate value and re-measuring would.
- **Mechanism.** Food is also Egypt's Production (surplus Food builds everything), which would explain cities, captures and population falling together. Not isolated here.
- **Rome and the Mongols.** Whether their low win rates are AI play, faction rules or both is not tested by this run.

## Limits

- Scripted Hard in every seat; no human-seat or designer-seat measurement.
- Rules 67 only. Rules 68 (#426) and later change outcomes, so these numbers are not a validation of the +50% value on rules 68 or 69, and are not a replacement for the paired sim #439 asks for at the version it ships on.
- Only three points on the lever; nothing between 150% and 175% or 175% and 200% was run.
- No recommendation is made here on which value #439 should ship, and nothing here argues against the maintainer's chosen +50%; that is the designer's call.
