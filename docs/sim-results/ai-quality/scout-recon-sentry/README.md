# Scout recon before passive sentry on and off: paired Hard games (#524)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

`docs/status/state-of-the-ai.md` lists `scout_recon_before_passive_sentry` (PR #622) as an opt-in
gene that stays `0` "pending paired full-game / held-out sim acceptance". This is that run: 600
paired games, shipped Hard (gene `0`, "off") against the gene set to `1` ("on"), on 300 public
seeds and 300 held-out seeds.

Scope: every number here is for commit `c92c4d4c5003901e851351fba8104c764c0fc963`, rules version
85. That commit is master `041ab586a` plus one change to three sim runners (below); `crates/ai`
and `crates/core` are the same as in `041ab586a`. Nothing here changes a default, a pin or
`RULES_VERSION`, and nothing is claimed for later commits.

## What was run

```sh
scout_sentry --arm off --arm on:scout_recon_before_passive_sentry=1 \
  --players 6 --games 300 --seed 52401     # public, seeds 52401-52700
scout_sentry ... --seed 152401             # held-out, seeds 152401-152700
```

One measured seat per game (seat `seed % 6`) plays the arm's genes; its five rivals play shipped
Hard. Both arms of a seed share the map, seat and faction. All 1,200 games finished, none
panicked, and one was drawn (below). The held-out range was fixed before any game was played, and
no gene value or analysis choice was tuned on either range. Knowledge measures (map explored,
rival cities known) are read from the measured seat's own `PlayerView`.

## The runner bug this run found

The first attempt never ended. `scout_sentry` looped `while state.winner.is_none()`, but a drawn
game is finished with no winner, and `resolve_turn` returns a finished game unchanged, so the turn
counter never reached the cap. Public reproduction on master `041ab586a`:

```sh
scout_sentry --arm on:scout_recon_before_passive_sentry=1 --games 1 --seed 52532   # never returns
```

The measured commit stops the loop on `state.finished` (seed 52532 with the gene on now ends as a
draw on turn 209 in about five seconds), reports `finished` from `state.finished`, and adds a
`drawn` field. `trailing_science` and `byz_capital` had the same loop and take the same change.
The regression test is `a_drawn_game_stops_the_loop` in `scout_sentry.rs`. A drawn game counts as
not won here.

## Observed

Full tables: [results.md](results.md). Per-game numbers: [summary.json](summary.json).
Differences are on minus off per game, with a 95% paired-seed bootstrap interval (10,000
resamples).

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Scout-turns ending in a skip order (%) | 15.99 | 13.03 | -2.96 (-4.23 to -1.73) | 16.92 | 12.69 | -4.23 (-5.46 to -3.08) |
| Scout-turns in a skip streak of 10+ turns (%) | 7.97 | 5.41 | -2.56 (-3.82 to -1.36) | 8.10 | 5.10 | -3.00 (-4.20 to -1.84) |
| Map explored at turn 80 (%) | 20.99 | 21.86 | +0.88 (+0.48 to +1.29) | 20.77 | 21.83 | +1.07 (+0.72 to +1.42) |
| Rival cities known at turn 80 (%) | 33.01 | 35.30 | +2.30 (+1.10 to +3.54) | 34.09 | 37.23 | +3.14 (+1.95 to +4.38) |
| Rival cities known at turn 120 (%) | 38.57 | 40.44 | +1.87 (+0.37 to +3.42) | 39.51 | 44.01 | +4.49 (+2.77 to +6.30) |
| Rivals with a city ever seen (of 5) | 3.54 | 3.56 | +0.03 (-0.04 to +0.09) | 3.57 | 3.62 | +0.05 (-0.02 to +0.13) |
| Cities taken | 2.67 | 2.58 | -0.09 (-0.36 to +0.18) | 2.20 | 2.21 | +0.01 (-0.16 to +0.18) |
| Cities lost | 2.57 | 2.50 | -0.07 (-0.27 to +0.14) | 2.68 | 2.65 | -0.03 (-0.21 to +0.14) |
| Seat eliminated (of 300) | 81 | 83 | +0.67 points (-2.33 to +3.67) | 86 | 88 | +0.67 points (-3.00 to +4.33) |
| Seat wins (of 300) | 49 | 53 | +1.33 points (-2.33 to +5.00) | 45 | 34 | -3.67 points (-7.00 to -0.33) |
| Share of all VP at the end (%) | 16.74 | 17.21 | +0.47 (-0.50 to +1.48) | 15.54 | 14.98 | -0.57 (-1.37 to +0.23) |

- The gene left the game unchanged in about half the pairs: 138 of 300 public pairs and 141 of
  300 held-out pairs end in the same state hash in both arms.
- Scouts skipped less and sat in long skip streaks less with the gene on, in both ranges, with
  intervals that exclude zero.
- The seat knew more of the map and more rival cities at turns 40, 80 and 120 in both ranges. By
  turn 160 the public interval for rival cities known includes zero; the held-out one does not.
- The number of rivals with at least one city ever seen did not move in either range.
- Cities taken, cities lost and eliminations did not move in either range.
- Seat wins rose on the public range (49 to 53, interval includes zero) and fell on the held-out
  range (45 to 34, interval excludes zero; won only with the gene off in 18 pairs, only with it
  on in 7).

## What this does and does not show

- It shows the gene does what it was written to do: fewer parked Scouts and earlier knowledge of
  the map and of rival cities, repeated on seeds it was never looked at on.
- It does not show that the extra knowledge turns into captures or wins. Cities taken is flat in
  both ranges, and the count of rivals with any known city, the stall #524 is about, is flat too.
- It does not clear the gene for promotion. The held-out range shows fewer wins with an interval
  that excludes zero, and the public range does not confirm or contradict it. This run cannot say
  why: wins are one of a dozen whole-game measures compared here with no correction for multiple
  comparisons, and the measured seat wins about one game in six, so 300 pairs give few deciding
  games. The gene should stay `0` on this evidence.
- The fixed-turn rows use only pairs where the seat is alive in both games at that turn, so they
  describe survivors; the pair counts are in `results.md`.

## Reproduce

The measured commit `c92c4d4c5003901e851351fba8104c764c0fc963` is in the history of pull request
#760, not of `master`: a squash merge does not bring it in. Fetch the pull request's published
head from the main repository first, then replay:

```sh
git fetch --no-tags origin refs/pull/760/head
docs/sim-results/ai-quality/scout-recon-sentry/replay.sh   # optional argument: output directory
```

`origin` is `samcorcos/legatum`. `replay.sh` stops with this instruction if the commit is missing.

`replay.sh` checks out the measured commit in a clean worktree, checks the rules version, builds
the runner there, replays both ranges, verifies the rows against `SHA256SUMS`, and only then runs
`analyze.py` and compares its `summary.json` with the committed one. To re-run only the analysis
on the committed rows: `sha256sum -c SHA256SUMS && python3 analyze.py . /tmp/out`. `charts.py`
draws the charts from `summary.json`.

| File | What it is |
| --- | --- |
| `games-public.jsonl.gz`, `games-heldout.jsonl.gz` | Every row the runner wrote, one game per line, sorted by seed then arm (`compact.py`) |
| `SHA256SUMS` | Checksums of the two row files |
| `summary.json`, `results.md` | Output of `analyze.py` |
