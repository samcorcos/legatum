# World Age holding targets: first calibration

The source is 128 eight-empire Hard games, seeds 9,280,001–9,280,128, on
`6c03347d9b6f` (rules 66). Each surviving empire was sampled when its Age
record opened and 25 resolved turns later. An empire eliminated or whose game
ended before that second sample is absent from the later column. The raw report
is retained outside the repository.
These are calibration data for this branch, not a balance verdict on the current
master. The cohort's median game length was 198 turns.

For population, territory, and Dominion, the target is the observed 70th
percentile at the later sample. The proportion meeting that target at Age reveal
was at most 29% for population and territory and at most 38% for Dominion.
The final age samples are smaller and should be remeasured after integration.

| Age | Later samples | Population target (entry / +25 met) | Territory target (entry / +25 met) | Dominion cities target (entry / +25 met) |
|---:|---:|---:|---:|---:|
| 2 | 938 | 10 (0% / 39%) | 28 (0% / 38%) | — |
| 3 | 924 | 23 (1% / 34%) | 57 (2% / 32%) | — |
| 4 | 921 | 33 (5% / 32%) | 72 (9% / 31%) | 6 (16% / 30%) |
| 5 | 902 | 43 (12% / 31%) | 86 (16% / 30%) | 6 (33% / 41%) |
| 6 | 777 | 54 (16% / 31%) | 103 (18% / 30%) | 7 (28% / 36%) |
| 7 | 452 | 59 (25% / 31%) | 109 (26% / 30%) | 7 (35% / 37%) |
| 8 | 148 | 64 (28% / 31%) | 114 (29% / 30%) | 7 (38% / 38%) |
| 9 | 60 | 71 (27% / 30%) | 126 (28% / 30%) | 8 (32% / 30%) |

Building holdings are sparse in this cohort: the 70th percentile after 25
turns is zero for Library in Age 2, University in Ages 4–5, Bank in Age 6,
and Research Lab in Ages 8–9. A zero target would score immediately. Each
first card therefore asks for one city, and the next Age using the same
building asks for two. The Age 9 Research Lab target is beyond the maximum
observed at +25 and is especially uncertain; zero of 60 later samples held
two labs. These building thresholds require a follow-up review of reachability
and AI pursuit before the branch is ready.

| Age | Building | Target | Entry met | +25 met |
|---:|---|---:|---:|---:|
| 2 | Library | 1 | 0% | 2% |
| 3 | Library | 2 | 1% | 42% |
| 4 | University | 1 | 0% | 2% |
| 5 | University | 2 | 0% | 2% |
| 6 | Bank | 1 | 10% | 24% |
| 7 | Bank | 2 | 9% | 18% |
| 8 | Research Lab | 1 | 0% | 3% |
| 9 | Research Lab | 2 | 1% | 0% |

The existing `scaled_for` lobby adjustment still multiplies these eight-empire
targets by 12% per missing empire. Fight cards retain their since-reveal
accounting and targets.

## Integrated branch check

A second run used 512 eight-empire Hard games, seeds 9,280,001–9,280,512,
on `5ac4534e6` (rules 68, including the current public master at the time).
All 512 games finished without a panic; the median game length was 199 turns.
Of empires with an Age 9 sample 25 turns after entry, none of 579 held a
Research Lab. Across the whole game, 4% of empires that drew the Age 9
Research Lab card eventually scored it; 14% scored the Age 8 one-Lab card.
The two-Lab target is therefore possible but rarely achieved and remains a
balance concern. The current run supports keeping the first target study as a
starting calibration, not treating it as a final balance result. Its full
report is retained outside the repository at
