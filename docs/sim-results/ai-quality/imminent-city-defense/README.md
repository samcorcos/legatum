# Imminent city defense on and off: paired Hard games (#366)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

`docs/status/state-of-the-ai.md` lists `imminent_city_defense` (PR #617) as an opt-in gene whose
"paired full-game and short-warning-cohort validation ... has not been run yet". This is that run:
600 paired games, shipped Hard (`imminent_city_defense=0`, "off") against the gene set to `1`
("on"), on 300 public seeds and 300 held-out seeds.

Scope: every number here is for commit `fbc333b1f5dc5af297597ad6507b9a044babdfdc`, rules version
72. That commit is master `32399e640` plus two changes to the `rush_ladder` runner only (below);
`crates/ai` and `crates/core` are the same as in `32399e640`. Nothing here changes a default, a
pin or `RULES_VERSION`, and nothing is claimed for later commits.

## What was run

```sh
rush_ladder --arm off:imminent_city_defense=0 --arm on:imminent_city_defense=1 \
  --mode duel --players 6 --games 300 --seed 7101 --turns 700 --report-from 1   # public
rush_ladder ... --seed 9101 ...                                                  # held-out
```

One measured seat per game plays the arm's genes; its five rivals play shipped Hard. Both arms of
a seed share the map, seat and faction. All 1,200 games finished before the 700-turn cap and `mismatches` is 0
in every row. The held-out range 9101-9400 was fixed before any game was played, and no gene
value or analysis choice was tuned on either range.

The metric is the one defined in [visible-assaults](../visible-assaults/README.md) (version 1),
with its window opened to turn 1 by the new `--report-from 1`, because the playtest evidence on
#366 (2026-11-30) is about rushes before turn 40 and the default window starts at turn 120.

## Observed

Full tables: [results.md](results.md). Per-game numbers: [summary.json](summary.json).
Differences are on minus off per game, with a 95% paired-seed bootstrap interval.

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Seat wins (of 300) | 50 | 38 | -4.00 points (-7.67 to -0.33) | 47 | 48 | +0.33 points (-3.00 to +3.67) |
| Cities lost | 1121 | 1189 | +0.227 (-0.073 to +0.530) | 1159 | 1180 | +0.070 (-0.220 to +0.363) |
| Cities lost to an enemy before turn 120 | 292 | 273 | -0.063 (-0.137 to +0.010) | 276 | 277 | +0.003 (-0.070 to +0.077) |
| Short-warning assaults (`visible_within_two`) | 347 | 380 | | 350 | 355 | |
| Short-warning assaults that took the city | 177 | 204 | +0.090 (-0.013 to +0.193) | 185 | 184 | -0.003 (-0.110 to +0.103) |
| ... of those, before turn 120 | 66 | 66 | +0.000 (-0.040 to +0.040) | 62 | 62 | +0.000 (-0.037 to +0.040) |
| Games with the capital lost | 177 | 182 | +0.017 (-0.037 to +0.070) | 186 | 185 | -0.003 (-0.057 to +0.047) |
| Games eliminated | 112 | 107 | -0.017 (-0.073 to +0.037) | 120 | 122 | +0.007 (-0.040 to +0.053) |
| Cities at end | 1568 | 1395 | -0.577 (-1.037 to -0.117) | 1426 | 1469 | +0.143 (-0.363 to +0.657) |
| VP share (sum of 300) | 48.357 | 44.355 | -0.013 (-0.029 to +0.002) | 44.767 | 49.311 | +0.015 (+0.001 to +0.029) |

- The gene changed the game in most pairs: 54 of 300 public pairs and 58 of 300 held-out pairs
  have identical rows in both arms.
- Short-warning losses did not fall in either range. Before turn 120 the count is the same in
  both arms of both ranges (66 and 66; 62 and 62).
- Seat wins fell on the public range (50 to 38, interval excludes zero) and did not move on the
  held-out range (47 to 48). The two ranges also disagree in sign on cities at end and VP share.
- No interval for cities lost, capital losses or eliminations excludes zero in either range.

## What this does and does not show

- It does not meet the bar the status file sets for promotion ("no Hard win-share regression and
  fewer short-warning city losses"): neither range shows fewer short-warning losses, and the
  public range shows fewer wins. The gene should stay `0` on this evidence.
- It does not show the gene is harmful: the held-out range does not repeat the public win
  difference, and with 36 intervals per range in `results.md` and `summary.json`, one or two
  excluding zero is expected by chance.
- It says nothing about why. Whether the emergency purchases fire, arrive in time, or cost the
  seat elsewhere is a question for decision traces, not for these totals. These are hypotheses
  only.
- A short-warning "assault" is counted from the first `Battle` on a city tile. A gene that deters
  an attack before any battle would show as fewer assaults, not fewer losses; assaults did not
  fall either (347 to 380; 350 to 355).
- 174 off and 143 on public assaults (145 and 160 held-out) were still open when the game ended
  and are right-censored, not counted as held.

## Runner changes in this measurement

1. `--report-from N` (default 120, so existing commands are unchanged) sets the first turn whose
   assaults `late_city_assaults` reports. The same four seeds run with and without
   `--report-from 1` give identical rows once the earlier turns are filtered out.
2. `lost` counted a city twice when the seat lost it to a capture and the captor later ordered it
   razed: an ordered `CityRazed` names the razer's last victim as `from`. On these 1,200 games the
   old count was 6,445 and the corrected count is 4,649; every other field of every row is
   unchanged apart from `first_lost` in two games. `analyze.py` now asserts that each game's
   `lost` equals its assaults that took the city plus its enemy captures or razes with no assault
   record. Earlier published `rush_ladder` totals of `lost` used the old count; they are not
   re-derived here.

## Reproduce

```sh
docs/sim-results/ai-quality/imminent-city-defense/replay.sh /tmp/icd-replay
```

It checks the measured commit out into a fresh temporary worktree, confirms the tree is clean
and the rules version is 72, builds the runner there, plays all 1,200 games (about 45 minutes on
4 cores), compacts the rows with `compact.py`, runs `sha256sum -c` against the committed
[SHA256SUMS](SHA256SUMS) and then `analyze.py`. No script rewrites the manifest.

To re-derive the tables from the committed rows only (`analyze.py` verifies the checksums first):

```sh
python3 docs/sim-results/ai-quality/imminent-city-defense/analyze.py
python3 docs/sim-results/ai-quality/imminent-city-defense/charts.py /tmp/icd-charts
```

Inputs: `games-public.jsonl.gz` and `games-heldout.jsonl.gz`, one row per game and arm with the
fields the analysis reads. Analysis needs Python 3 with NumPy (2.2.6 used); charts need
Matplotlib and Pillow.
