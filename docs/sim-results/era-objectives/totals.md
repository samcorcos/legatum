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

## Integrated branch check and the last two Patrons cards

A second Codex run (512 games on rules 68) found the Age 9 two-Lab card scored by
4% of empires that drew it. The branch was then moved onto rules 79 and measured
again in the cloud: 512 eight-empire Hard games, seeds 9,280,001–9,280,512, median
game length 191 turns. "Met" counts every Age entrant whose holdings ever reached
the card, drawn or not; "scored" counts entrants that scored the card when it was
the drawn one (so the AI was pursuing it).

| Age | Card | Met (all entrants) | Scored when drawn |
|---:|---|---:|---:|
| 8 | Research Lab in 1 city | 1.6% | 5.1% (156 draws) |
| 9 | Research Lab in 2 cities | 1.1% | 4.3% (23 draws) |

The Lab cards were dead options. A Research Lab needs Electronics, a city of
size 8 and Oil or Coal supply (an idle Lab does not count), and only 0.5% of
empires held one when Age 8 opened. The other cards of those Ages were met by
12–41% (Age 8) and 4–33% (Age 9) of entrants.

Both cards now ask for Universities, which a Research Lab also satisfies. At
Age 8 entry, 10.8% of empires already held a University in 3 cities and 16.6%
did 25 turns later; at Age 9 entry, 9.0% held one in 4 cities. Re-run on the
same seeds:

| Age | Card | Met (all entrants) | Scored when drawn |
|---:|---|---:|---:|
| 8 | University in 3 cities | 17.1% | 19.9% (156 draws) |
| 9 | University in 4 cities | 13.2% | 13.0% (23 draws) |

Both now sit inside the range of their Age's other cards. The pair keeps the
rule that the later Age asks for more of the same building, and asks for more
than the Age 5 card (University in 2 cities). Age 9 draws are few, so its rate
is a rough figure. Ages 2–7 are unchanged by this retune.
