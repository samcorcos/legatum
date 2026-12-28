# VP-hold containment and coalition alliances on and off: paired Hard games (#607)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

`docs/status/state-of-the-ai.md` lists `vp_hold_contain_coalition` (PR #611) as an opt-in gene
with "paired hill-suite/AI-gate validation pending before any default promotion". This is a
public paired run of it: 1,200 paired games, shipped Hard (`vp_hold_contain_coalition=0`, "off")
against the gene set to `1` ("on"), on 300 public seeds and 300 held-out seeds, once with every
seat playing the arm and once with one seat playing it. It is not the hill-suite or the
designer-seat gate, which need private positions.

Scope: every number here is for commit `8912418a25c7f296adcc0cce04cfad5c924c41ea`, rules version
84. That commit is master `658da45c5` plus the new `vp_hold_ladder` runner only; `crates/ai` and
`crates/core` are the same as in `658da45c5`. Nothing here changes a default, a pin or
`RULES_VERSION`, and nothing is claimed for later commits.

## What was run

```sh
vp_hold_ladder --arm off:vp_hold_contain_coalition=0 --arm on:vp_hold_contain_coalition=1 \
  --scope all --players 6 --games 300 --seed 7301 --turns 700    # every seat, public
vp_hold_ladder ... --scope all  --seed 9301                       # every seat, held-out
vp_hold_ladder ... --scope seat --seed 7301                       # one seat, public
vp_hold_ladder ... --scope seat --seed 9301                       # one seat, held-out
```

Six Hard empires per game, factions drawn per seed (the `rush_ladder` draw). Both arms of a seed
share the map and factions. With `--scope all` all six seats play the arm's genes: the gene asks
rivals to act together, so this is the setting where it can do the most. With `--scope seat` only
seat `seed % 6` plays them and five rivals play shipped Hard, the usual seat-only comparison. All
2,400 games finished before the 700-turn cap. The seed ranges were fixed before any game was
played, and no gene value or analysis choice was tuned on either range.

## What is counted

A victory hold starts with the engine's `VictoryHoldStarted` event and ends with
`VictoryHoldBroken` ("broken"), with the holder's `GameWon` ("won"), or is still running when the
game ends for another reason ("open"). The holder wins after `VP_HOLD_TURNS` (10) turns. For each
hold the runner records, from full game state after the game (never as a brain input):

- `new_enemies`: rival teams that declared war on the holder (`WarDeclared` with the rival among
  the declarers) or joined a war against it (`WarJoined`) after the hold started.
- `enemies_start`, `enemies_ever`: living rival teams at War with the holder when the hold
  started, and at any time while it ran.
- `rival_alliances_new`: Alliances between two living rival teams that existed at some turn of
  the hold and not when it started.
- `cities_lost`: `CityCaptured` events that took a city from the holder's team during the hold.

The gene reads only a rival's active hold, so the two arms of a seed must be the same game until
the first hold starts. The runner records the state hash at the end of that turn, and it is equal
in all 1,200 pairs. Tables below are about that first hold, which is therefore the same hold, by
the same holder, on the same turn, in both arms.

## Observed

Full tables: [results.md](results.md). Per-set numbers: [summary.json](summary.json).
Counts are sums over 300 games; differences are on minus off per game, with a 95% paired-seed
bootstrap interval.

Every seat plays the arm (`--scope all`):

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Games with a victory hold | 297 | 297 | | 300 | 300 | |
| Rivals that declared or joined war on the first holder | 182 | 328 | +0.487 (+0.403 to +0.570) | 161 | 304 | +0.477 (+0.397 to +0.563) |
| New alliances between rivals during the first hold | 67 | 172 | +0.350 (+0.280 to +0.427) | 67 | 153 | +0.287 (+0.227 to +0.350) |
| Holder cities captured during the first hold | 51 | 51 | +0.000 (-0.027 to +0.027) | 78 | 78 | +0.000 (-0.023 to +0.023) |
| First hold broken | 41 | 45 | +0.013 (+0.000 to +0.030) | 68 | 68 | +0.000 (-0.020 to +0.020) |
| First holder wins the game | 282 | 279 | -0.010 (-0.023 to +0.000) | 278 | 277 | -0.003 (-0.020 to +0.013) |
| Holds broken, all holds | 61 | 74 | +0.043 (+0.010 to +0.080) | 99 | 90 | -0.030 (-0.093 to +0.027) |
| Different winner than the off arm | | 3 | | | 8 | |

One seat plays the arm (`--scope seat`):

| Measure | Public off | Public on | Public difference | Held-out off | Held-out on | Held-out difference |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Rivals that declared or joined war on the first holder | 182 | 205 | +0.077 (+0.040 to +0.113) | 161 | 178 | +0.057 (+0.027 to +0.090) |
| New alliances between rivals during the first hold | 67 | 83 | +0.053 (+0.027 to +0.083) | 67 | 81 | +0.047 (+0.023 to +0.073) |
| First hold broken | 41 | 42 | +0.003 (+0.000 to +0.010) | 68 | 67 | -0.003 (-0.010 to +0.000) |
| Seat wins | 56 | 56 | +0.000 (+0.000 to +0.000) | 52 | 51 | -0.003 (-0.010 to +0.000) |
| Seat VP share (mean) | 0.180 | 0.179 | -0.001 (-0.002 to +0.000) | 0.177 | 0.177 | -0.000 (-0.002 to +0.002) |

- The gene does what PR #611 built it to do. With every seat playing it, rivals declare or join
  war on the first holder about 0.48 more times per game (182 to 328 and 161 to 304) and form
  about 0.3 more alliances among themselves (67 to 172 and 67 to 153). Both intervals exclude
  zero on both ranges, and with one seat playing it the same two measures move by about a sixth
  as much, also excluding zero.
- The holder does not lose more cities. Cities captured from the first holder during its hold are
  the same count in both arms on both ranges (51 and 51; 78 and 78).
- The first hold is not broken more often: 41 to 45 on public seeds (interval touches zero) and
  68 to 68 on held-out seeds. The first holder still wins 93% of games in both arms (282 and 279
  of 300; 278 and 277).
- Counting every hold of a game, broken holds rose on public seeds (61 to 74, interval excludes
  zero) and fell on held-out seeds (99 to 90). The ranges disagree in sign.
- The measured seat is not hurt in the seat-only runs: wins 56 and 56, 52 and 51.

## What this does and does not show

- On this evidence the gene should stay `0`: it is not harmful in these games, and it does not
  change who wins. It turns a hold into more wars and more alliances, and those do not turn into
  captured cities or broken holds within the 10 turns.
- It shows where the gap is not. Before the hold starts the first holder already has 1.9 of its
  3.7 living rivals at War with it; the gene raises the number ever at War during the hold from
  2.4 to 2.9. Getting rivals to declare is not what stops them breaking the hold.
- It does not show why the extra wars take no cities. Distance to the holder, army size at the
  declaration and how many turns of the hold are left are plausible causes; none is measured
  here, and these are hypotheses only.
- All-Hard games are not games against a human, and this is not the designer-seat gate. Whether
  the coalition matters when a human holds is not measured.
- 300 pairs resolve a difference in first holds broken of about 2 to 3 points per range. A
  smaller effect would not be seen.
- `cities_lost` counts captures only. A hold can also be broken by a rival's VP rising or the
  holder's falling without a capture; in the off arm 35 of 41 public and 48 of 68 held-out broken
  first holds lost no city.

## The runner

`crates/sim/examples/vp_hold_ladder.rs` is new and does not change `rush_ladder`. It plays the
same paired games (same seeded faction draw and brain seeds) and writes one JSON line per game and
arm with every hold of the game in order. `--scope seat` gives the usual one-seat comparison;
`--scope all` gives every seat the arm's genes. It takes any gene by name, so the same runner can
compare other hold-related genes.

## Reproduce

Fetch the measured commit from the pull request before running the replay. Commit
`8912418a25c7f296adcc0cce04cfad5c924c41ea` is an ancestor of the published `refs/pull/714/head`;
a squash merge does not bring it into the history of `master`, so a master-only clone lacks it.

```sh
git fetch --no-tags origin refs/pull/714/head
docs/sim-results/ai-quality/vp-hold-contain-coalition/replay.sh /tmp/vphold-replay
```

`origin` is `samcorcos/legatum`. `replay.sh` stops with this fetch command if the commit is not
in the local repository.

It checks the measured commit out into a fresh temporary worktree, confirms the tree is clean,
the rules version is 84 and the runner source has the measured SHA-256, builds the runner there,
plays all 2,400 games (about 50 minutes on 4 cores), compacts the rows with `compact.py`, runs
`sha256sum -c` against the committed [SHA256SUMS](SHA256SUMS) and then `analyze.py`. No script
rewrites the manifest.

To re-derive the tables from the committed rows only (`analyze.py` verifies the checksums first):

```sh
python3 docs/sim-results/ai-quality/vp-hold-contain-coalition/analyze.py
python3 docs/sim-results/ai-quality/vp-hold-contain-coalition/charts.py /tmp/vphold-charts
```

Inputs: four `games-<scope>-<range>.jsonl.gz` files, one row per game and arm, every field the
runner wrote. Analysis needs Python 3 with NumPy; charts need Matplotlib and Pillow.
