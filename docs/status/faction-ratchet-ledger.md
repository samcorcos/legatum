# Faction AI Ratchet Census Ledger

## Census format

New censuses use six-player Normal FFA with seeded random lineups over all civilizations (`players=6`, `random_all_factions=true`). Run `tools/sim/ratchet_census.py dispatch` and use disjoint seed ranges when pooling results. Check each run’s refs, settings (`players=6`, `--random-all-factions`), and seed coverage and verify the observed seat floor before using pooled results for slot selection. Single-faction screens and held-out checks use the same six-player `--random-all-factions` format without pinning a faction; evaluate the target faction from its observed appearances and uncertainty within the random sample (`ratchet_census.py summarize` and `--target-faction` apply to plain full-lobby runs counting all six seats; rotated-search runs report searched-seat counts from `tools/sim/summarize_matrix.py` — see `.claude/skills/legatum-ai-bench/SKILL.md`, #3919).

## Historical eight-player census

- **Run ID:** `48243985341` · **Commit:** `72025c45` (vs `e8341f6f`) · **Seeds:** `1810001..1811056 (1056 games)` · **Scored:** `1056/1056` (`panics: 0`)
- **Sample status:** descriptive only (1056 < 2112 games; 768 < 1536 seats/faction)
- **Best / Worst WR ratio:** `17.71% / 5.73% = 3.09x` (baseline `18.75% / 5.60% = 3.35x`; Pillar 8 target `<= 1.50x`)
- **Active slots:** `Switzerland, Rome` · **Cooldown:** `none`

| Rank | Faction | Seats | WR% (95% Wilson) | Alive% | WR\|Alv | VP | C50 | C100 | EndC | AlvEndC | Tech | Bld | <T60% | T60-159% | >=T160% | ElimT |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | India | 768 | 17.71% [15.2, 20.6] | 60.5% | 29.2% | 4.15 | 2.80 | 4.21 | 5.40 | 8.92 | 37.6 | 55.1 | 8.2% | 2.3% | 28.9% | 174.2 |
| 2 | Germany | 768 | 16.02% [13.6, 18.8] | 74.2% | 21.6% | 4.32 | 2.79 | 3.99 | 6.31 | 8.50 | 39.4 | 52.2 | 6.4% | 2.3% | 17.1% | 167.0 |
| 3 | Egypt | 768 | 15.89% [13.5, 18.6] | 78.4% | 20.3% | 4.80 | 3.21 | 4.85 | 6.63 | 8.46 | 41.5 | 64.5 | 1.0% | 3.8% | 16.8% | 203.6 |
| 4 | Celts | 768 | 14.97% [12.6, 17.7] | 72.4% | 20.7% | 4.91 | 2.79 | 4.22 | 4.49 | 6.20 | 39.4 | 56.8 | 6.9% | 1.6% | 19.1% | 173.7 |
| 5 | Athens | 768 | 14.32% [12.0, 17.0] | 74.6% | 19.2% | 4.95 | 2.73 | 3.90 | 4.68 | 6.28 | 40.0 | 48.4 | 4.4% | 2.0% | 19.0% | 185.2 |
| 6 | Sparta | 768 | 12.89% [10.7, 15.4] | 68.6% | 18.8% | 3.89 | 2.69 | 4.07 | 5.10 | 7.44 | 39.0 | 40.5 | 0.5% | 6.8% | 24.1% | 193.9 |
| 7 | Aztecs | 768 | 11.07% [9.0, 13.5] | 66.3% | 16.7% | 4.28 | 2.52 | 3.73 | 3.79 | 5.72 | 38.4 | 46.1 | 7.3% | 2.1% | 24.3% | 183.0 |
| 8 | Mongols | 768 | 10.03% [8.1, 12.4] | 43.0% | 23.3% | 2.73 | 2.57 | 3.10 | 3.48 | 8.10 | 29.5 | 30.7 | 19.7% | 14.8% | 22.5% | 130.4 |
| 9 | Switzerland | 768 | 9.77% [7.9, 12.1] | 75.9% | 12.9% | 3.98 | 2.55 | 3.73 | 5.22 | 6.88 | 39.3 | 56.8 | 6.8% | 1.4% | 15.9% | 162.9 |
| 10 | Byzantium | 768 | 8.85% [7.0, 11.1] | 58.3% | 15.2% | 4.34 | 2.84 | 4.17 | 3.53 | 6.05 | 38.5 | 43.7 | 4.4% | 3.4% | 33.9% | 196.6 |
| 11 | Rome | 768 | 5.73% [4.3, 7.6] | 55.1% | 10.4% | 2.54 | 2.64 | 2.98 | 2.80 | 5.08 | 34.9 | 37.4 | 8.2% | 5.1% | 31.6% | 178.2 |

## Manual Triage Note

_Descriptive ranking for manual triage only (`#1160`): target selection requires two independent censuses plus pre-stint goal-reach, human-history, and kit-use triage._
