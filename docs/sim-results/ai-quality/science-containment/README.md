# Science containment on and off: paired Hard games (#599)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

`docs/status/state-of-the-ai.md` lists `science_containment` (PR #620) as an opt-in gene, default
`0`, "unmeasured in full games and pending paired Hard evaluation", and #599 leaves that paired acceptance open. This is a
first paired run: 600 paired games, shipped Hard (`science_containment=0`, "off") against the gene
set to `1` ("on"), on 300 public seeds and 300 held-out seeds, in lobbies that always have Athens
as a rival.

Scope: every number here is for commit `a05984842c9b6e9d3d4d99c327d8d0fb8e52caf9`, rules version
77. That commit is master `23a73f08` (the merge of #620) plus one new example,
`crates/sim/examples/science_containment.rs`, and its `Cargo.toml` entry; `crates/ai` and
`crates/core` are the same as in `23a73f08`. Nothing here changes a default, a pin or
`RULES_VERSION`, and nothing is claimed for later commits.

## What was run

```sh
science_containment --arm off:science_containment=0 --arm on:science_containment=1 \
  --players 6 --games 300 --seed 7701 --turns 700   # public, seeds 7701-8000
science_containment ... --seed 9701 ...              # held-out, seeds 9701-10000
```

- One measured seat per game (`seed % 6`, "the seat") plays the arm's genes; its five rivals play
  shipped Hard. Both arms of a seed share the map, seats and factions.
- One rival seat, a seeded draw, is Athens. The other five seats, the measured one included, are
  a seeded draw from the other factions, so the seat is never Athens and Sparta is a rival in
  some games (107 public, 122 held-out) and absent or the seat itself in the rest.
- All 1,200 games finished before the 700-turn cap. The longest ended on turn 501.
- Both seed ranges, the cases below and their thresholds were fixed before any game on these
  seeds was played. The "wide" threshold (5 cities) was picked from eight pilot games on seeds
  1-8, which are in neither range. No gene value or analysis choice was tuned on either range.

Why a new example and not `rush_ladder`: `rush_ladder` draws all six factions at random, so
Athens is a rival in only some games, and its rows carry no Science, no per-rival city counts and
no war events. The new runner writes only what this question needs (fields documented at the top
of the file) and leaves `rush_ladder` and its rows untouched.

## Cases

#599 asks for wide low-Science Athens, tall high-Science Athens, weak Athens and an immediate
Spartan threat to be told apart. A case is read from the **off-arm** game of a seed at the start
of turn 100, so both arms of a pair are always in the same case:

| Case | Definition (off-arm game) | Public pairs | Held-out pairs |
| --- | --- | ---: | ---: |
| Athens wide | Athens has at least 5 cities at turn 100 | 151 | 153 |
| Athens Science leader | Athens's Science per turn at turn 100 is the highest of the five rivals and above the seat's | 144 | 144 |
| Athens wide, not Science leader | first without the second | 36 | 30 |
| Athens Science leader, not wide | second without the first | 29 | 21 |
| Athens neither | neither (includes an eliminated Athens) | 120 | 126 |
| Sparta is a rival | Sparta is one of the five rivals | 107 | 122 |
| Sparta declared on the seat before turn 100 | a `WarDeclared` on the seat with Sparta as a declarer before turn 100 | 48 | 55 |

## Observed

Full tables, every case included: [results.md](results.md). Per-game numbers:
[summary.json](summary.json). Differences are on minus off per game, with a 95% paired-seed
bootstrap interval.

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Seat wins (of 300) | 37 | 38 | +0.33 points (-1.33 to +2.00) | 45 | 46 | +0.33 points (-0.67 to +1.33) |
| Seat's VP share (sum of 300) | 45.192 | 44.384 | -0.003 (-0.011 to +0.005) | 48.277 | 48.157 | -0.000 (-0.006 to +0.004) |
| Wars the seat declared | 480 | 469 | -0.037 (-0.097 to +0.020) | 542 | 529 | -0.043 (-0.080 to -0.010) |
| Wars the seat declared on Athens | 96 | 95 | -0.003 (-0.033 to +0.027) | 107 | 102 | -0.017 (-0.047 to +0.013) |
| Wars the seat declared while already at war | 119 | 120 | +0.003 (-0.037 to +0.043) | 129 | 131 | +0.007 (-0.027 to +0.040) |
| Turns started at war with a living Athens | 10046 | 10694 | +2.160 (+0.493 to +3.933) | 10232 | 11036 | +2.680 (+0.997 to +4.527) |
| Turns started at war with two or more rivals | 16033 | 16497 | +1.547 (-0.460 to +3.673) | 15631 | 16229 | +1.993 (+0.500 to +3.613) |
| Cities the seat founded | 1854 | 1832 | -0.073 (-0.173 to +0.020) | 1834 | 1817 | -0.057 (-0.127 to +0.010) |
| Captures of an Athens-owned city by the seat | 190 | 200 | +0.033 (-0.053 to +0.127) | 196 | 199 | +0.010 (-0.050 to +0.067) |
| Captures of a seat-owned city by a rival | 1107 | 1084 | -0.077 (-0.223 to +0.063) | 1090 | 1106 | +0.053 (-0.063 to +0.170) |
| Games where the seat was eliminated | 111 | 106 | -0.017 (-0.043 to +0.010) | 113 | 113 | +0.000 (-0.030 to +0.030) |
| Athens's Science per turn at turn 100 (sum of 300) | 10311 | 10306 | -0.017 (-0.260 to +0.257) | 10453 | 10457 | +0.013 (-0.120 to +0.150) |
| Athens's cities at end | 1634 | 1607 | -0.090 (-0.327 to +0.150) | 1666 | 1663 | -0.010 (-0.230 to +0.217) |
| Games Athens won | 67 | 62 | -0.017 (-0.043 to +0.007) | 69 | 68 | -0.003 (-0.023 to +0.017) |

- In most pairs the gene changed nothing the runner records: 212 of 300 public pairs and 228 of
  300 held-out pairs have identical rows in both arms. Before turn 100 it changed less: 269
  public and 279 held-out pairs have the same war events before turn 100 and the same Science
  and city counts for all six seats at turn 100.
- Seat wins did not move in either range (37 to 38; 45 to 46). Neither did the seat's VP share.
- The seat did not declare more wars with the gene on: fewer in both ranges (480 to 469; 542 to
  529), and the held-out interval excludes zero. Wars declared on Athens (96 to 95; 107 to 102)
  and wars declared while already at war (119 to 120; 129 to 131) are within their intervals of
  no change in both ranges.
- The seat spent more turns at war with Athens in both ranges (+2.2 and +2.7 turns per game; both
  intervals exclude zero), and more turns at war with two or more rivals (+1.5 and +2.0 per game;
  only the held-out interval excludes zero).
- The seat founded slightly fewer cities in both ranges (1854 to 1832; 1834 to 1817); neither
  interval excludes zero.
- Athens's Science and city count at turn 100 are the same in both arms to within one part in a
  thousand, and Athens's wins and cities at end are within their intervals of no change.
- By case, no seat-win difference is more than two games in any case of either range
  ([results.md](results.md), "Cases").

## What this does and does not show

- It does not meet a bar for promotion: with the gene on, the seat does not win more, does not
  secure more cities and does not slow Athens in either range. The gene should stay `0` on this
  evidence.
- It shows no harm either. Win and VP-share differences are centred on zero in both ranges, and
  the feared failure of #599 ("AI reflexively declaring on Athens") does not appear: declarations
  on Athens did not rise.
- The one difference that repeats in both ranges with intervals that exclude zero is longer time
  at war with Athens, without more declarations on it. That is an observed total. Whether it
  comes from the campaign repricing, from peace being refused or delayed, or from a few long
  games is not established here; these are hypotheses only.
- `results.md` and `summary.json` hold 83 intervals per range. Four public and eleven held-out
  intervals exclude zero; a few are expected by chance, and only the Athens war-turn difference
  excludes zero in both ranges for all games.
- It says nothing about how often the gene's thresholds were met. The runner does not read
  `science_pressure`; the share of identical pairs is the only evidence here on how often the
  gene acts, and a gene that rarely fires cannot be judged on win rate at this sample size.
- "Wide" and "Science leader" are read at turn 100 from the full game state, not from what the
  seat could see, and from the off arm only. The small cases (21 to 36 pairs for "wide, not
  leader" and "leader, not wide") cannot separate the two forecasts #620's review asks to
  compare; that needs a variant gene per forecast, which this run does not build.
- Every seat but one plays shipped Hard. This is not the all-seats designer-seat gate.
- "Captures" count `CityCaptured` events only. A city burned by a Celtic capture sack or an
  ordered Raze (`CityRazed`) is not a capture here, and a city that changes hands twice is two.

## Reproduce

```sh
docs/sim-results/ai-quality/science-containment/replay.sh /tmp/sc-replay
```

It checks the measured commit out into a fresh temporary worktree, confirms the tree is clean
and the rules version is 77, builds the runner there, plays all 1,200 games (about 40 minutes on
4 cores), compacts the rows with `compact.py`, runs `sha256sum -c` against the committed
[SHA256SUMS](SHA256SUMS) and then `analyze.py`. No script rewrites the manifest.

To re-derive the tables from the committed rows only (`analyze.py` verifies the checksums first):

```sh
python3 docs/sim-results/ai-quality/science-containment/analyze.py
python3 docs/sim-results/ai-quality/science-containment/charts.py /tmp/sc-charts
```

Inputs: `games-public.jsonl.gz` and `games-heldout.jsonl.gz`, one row per game and arm with every
field the runner writes. Analysis needs Python 3 with NumPy (2.2.6 used); charts need Matplotlib
and Pillow.
