# Assembly capture: paired acceptance on rules 77 (#472)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

Paired on/off measurement of the default-off `operation_assembly_capture` gene (#518): an
assembling operation may send one adjacent melee unit into its own target when that target is a
visible, empty, 0 HP enemy city. #531 measured its reach on rules 69. This run asks the
acceptance question on rules 77: would turning it on for every Hard seat change games?

**Decision: the gene stays `0`.** It almost never fires on rules 77, and when it does it mostly
takes a city one turn earlier than the same seat took it anyway. No outcome measure moved.

## Setup

- Measured binary: master `9da88266` (`RULES_VERSION` 77) plus a runner-only change
  (`rush_ladder --assembly-trace 1` now also records each seat's faction, captures of every 0 HP
  target and the final owner of each target). `crates/ai` and `crates/core` are unchanged.
  Master has since moved to rules 79 (#604, #671); those rules are not measured here.
- Six-seat all-AI Hard games, factions drawn from all eleven, 700-turn cap. Every seat plays the
  arm's genes (`--all 1`), so "on" is what default-on Hard would be.
- 1,000 paired seeds: public 4720001 to 4720500 and held-out 14720001 to 14720500, none used
  by #531. All 2,000 games finished before the cap.
- **Two phases, to fit the run on a shared 4-core machine.** Seeds in batches 0 and 1 (the first
  100 of each block) were played in both arms. For the other 800 seeds the gene-off game was
  played first and the gene-on game only where the gene-off game offered the capture. The gene
  acts only on an offered capture (`operation.rs::execute_operation` checks the same conditions
  the trace counts), so for any other seed the gene-on game is the gene-off game. The check
  held: of 202 fully played pairs with no offer, 0 differed in outcome or trace. `compact.py`
  copies the gene-off row for unoffered phase-2 seeds and marks it `"copied": true`.
- Intervals: Wilson 95% for shares; percentile bootstrap over whole pairs for paired means.

## Results (both blocks; per-block tables in [results.md](results.md))

| Measure | Gene off | Gene on | On minus off (95% interval) |
| --- | ---: | ---: | --- |
| Games where the capture was available (off) or ordered (on) | 9/1,000 (0.9%, 0.5% to 1.7%) | 9/1,000 | |
| Waiting operation seat-turns with the capture available | 16 of 19,409 | | |
| Capture orders that took the city that turn | | 6 of 9 | |
| Pairs with any different standing, winner or end turn | | | 8/1,000 (0.8%) |
| Pairs with a different winner | | | 1/1,000 |
| Mean game end turn | 232.2 | 232.1 | -0.02 turns (-0.16 to +0.10) |
| First offered seat: final cities, all 1,000 pairs | | | +0.012 (-0.004 to +0.029) |
| First offered seat: final VP, all pairs | | | +0.002 (-0.007 to +0.014) |
| First offered seat: won, all pairs | | | +0.001 (0.000 to +0.003) |
| Same, the 9 offered pairs only: final cities / VP | | | +1.33 (-0.33 to +2.89) / +0.22 (-0.89 to +1.56) |
| Best / worst faction win share (pillar 8) | Celts 21.6% / Rome 8.3%, 2.60x | Celts 21.6% / Rome 8.3%, 2.60x | Germany -1 win, Switzerland +1, every other faction 0 |

Public and held-out blocks agree: reach 4/500 and 5/500; diverged pairs 3 and 5; the only
changed winner is held-out seed 14720247 (Switzerland instead of Germany).

What the nine orders did:

- 6 took the city that turn. In the paired gene-off game the same seat took the same city 1, 1, 1,
  1, 2 and 7 turns later: the gain is tempo of a turn or two, not a city the AI would otherwise
  miss.
- 3 did not take the city (the order was issued, no capture followed), and in those games nobody
  took that city with the gene off either.
- The ordering seat held the target at game end in 4 of 9 games in both arms.

## Against #531 (rules 69)

#531 found the capture available in 59 of 1,200 games (4.9%, 3.8% to 6.3%). On rules 77 it is
9 of 1,000 (0.9%, 0.5% to 1.7%); the intervals do not overlap. Operations also wait less: about
19 waiting seat-turns a game here against about 29 in #531. This run does not establish which
rules or AI change between 69 and 77 closed most of the gap; the trace only counts preconditions.

## What this does not show

- **Not the designer-seat gate.** The hill-climb suite (`tools/hill-climb/README.md`) needs the
  recorded tapes and cell lists kept outside Git; they were not available here, so it was not
  run and is not claimed. At 0.9% reach a 96-pair hybrid cell would offer the capture in about
  one pair, so the gate could not see this gene on an ordinary cell either.
- Scripted Hard in every seat, six players, rules 77 only; not rules 78 or 79, not human play.
- 9 offered pairs are too few to measure what one capture is worth. The offered-pair intervals
  above are wide and include zero for VP and cities.

## What would change the decision

- A designer tape (or a human game) where a Hard operation waits beside an empty 0 HP city of the
  designer's: a hybrid cell built on that position, 96 paired salts, showing the capture changes
  the designer-seat score.
- Reach rising again after a later change (for example one that makes operations wait beside
  defeated cities more often): rerun `run.sh` on that master; if reach returns to several percent
  of games, a larger paired run could measure the per-capture value.
- Otherwise the gene is close to inert and could be retired rather than promoted (pillar 1); that
  is a separate decision.

## Reproduce

```sh
cargo build --release -p legatum-sim --example rush_ladder   # at 9da88266 plus this branch's runner change
D=docs/sim-results/ai-quality/operation-assembly-capture/acceptance
$D/run.sh /tmp/aac 0 9                                       # 1,000 seeds; resumable
python3 $D/compact.py public=/tmp/aac/public.jsonl heldout=/tmp/aac/heldout.jsonl | gzip -n -9 > paired-games.jsonl.gz
python3 $D/analyze.py paired-games.jsonl.gz --json summary.json > results.md
```

`paired-games.jsonl.gz` (2,000 rows, sorted, every field the analysis reads) is committed;
`analyze.py` regenerates `results.md` and `summary.json` from it with the standard library only.
