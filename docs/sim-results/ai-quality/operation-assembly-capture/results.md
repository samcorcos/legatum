# Assembly capture: how often it is offered, and what the gene changed (rules 69)

> **Historical record (2026-12-25, #3160):** The one-off scripts referenced below were removed from the working tree and remain in Git history; the generated reports, tables, and assets stay.

Follow-up to #472. Measurement only: no default, rule or pin changes. The
`operation_assembly_capture` gene stays 0.

## What was measured

1,200 paired six-seat scripted Hard games on rules version 69, in two blocks of 600 seeds
run once each: discovery (990001 to 990600) and held-out (20261129 to 20261728). Each seed
was played twice with every seat on the same genes: once with `operation_assembly_capture=0`
(the shipped default) and once with `=1`. Nothing else differs inside a pair.

A diagnostic trace (`legatum_ai::assembly_trace`, off unless a runner enables it) counts,
for every seat-turn on which a running operation waits instead of attacking, the deepest
precondition of the capture that held. It counts the same way whatever the gene's value and
emits no orders; a unit test checks that orders are equal with it on and off.

"Offered" below means stage 7 in the gene-off game: every precondition held, so the gene
would have ordered the capture on that seat-turn.

## Summary

Observed, with the gene off:

- The capture was offered in 59 of 1,200 games (4.9%, 95% CI 3.8% to 6.3%): 19 of 600
  discovery games (3.2%, 2.0% to 4.9%) and 40 of 600 held-out games (6.7%, 4.9% to 9.0%).
  The held-out rate is about twice the discovery rate and the two intervals meet only at
  4.9%; this measurement does not explain the gap.
- It was offered on 128 of 35,322 waiting seat-turns (0.36%): 35 of 17,738 and 93 of 17,584.
- When an operation waited on a 0 HP target, the usual reason no capture was offered was a
  military unit on the city tile (1,173 seat-turns), then no free adjacent melee land unit
  next to an empty city (313 seat-turns).
- The reach and melee-risk checks never blocked an otherwise available capture: stage 6 is
  0 seat-turns in both blocks.

Gene on against gene off, same seeds:

- No pair differed in any way unless the capture was offered in its gene-off game (0 in both
  blocks).
- 50 of 1,200 pairs ended with a different final standing, winner or end turn (17 and 33).
  3 more (2 and 1) differed only in the operation trace, and 6 held-out pairs with an offered
  capture were identical in every recorded field.
- The first seat offered a capture ended with more cities in 18 pairs, fewer in 21 and the
  same in 20 (discovery 6, 8, 5; held-out 12, 13, 15).
- Its paired mean change in final cities, over all 600 pairs of a block, was +0.0000
  (95% bootstrap interval -0.0500 to +0.0583) in discovery and -0.0167 (-0.0617 to +0.0217)
  held out. Final VP: -0.0067 (-0.0317 to +0.0167) and +0.0117 (-0.0083 to +0.0333). Every
  interval includes 0.
- That seat's own result changed in one pair (held-out seed 20261646, a loss became a win).
  The winner of the game differed in 5 held-out pairs and in no discovery pair.

## What this does and does not show

- Within a pair the gene is the only difference, so a pair that differs was changed by the
  gene. What is caused is the divergence, not its direction: after the first different order
  the two games are different games, and the final numbers mix the capture with everything
  that followed. The per-pair tables below show swings in both directions (for example
  4 → 15 cities and 5 → 0 cities).
- No improvement or regression from the gene is shown. The intervals are consistent with a
  small effect of either sign.
- At the observed rate a 96-pair run offers the capture in about 5 pairs (96 × 59 / 1,200 =
  4.7). A gate of that size mostly measures games the gene cannot touch.
- All seats played the candidate (`--all 1`). This is not the designer-seat hill-climb gate
  (`tools/hill-climb/README.md`) and does not replace it.
- Rules version 69 and scripted Hard AI only. It does not validate any later rules version,
  human play or other player counts.
- The trace reads the planner's own view at the capture branch. It does not record why a
  garrison was present or why no melee unit was adjacent.

## Reproduce

Built from commit `d9fea785a389f271149e52bf2c7f9739561116c7` (master `7c1711d5` plus the
trace).

```sh
cargo build --release -p legatum-sim --example rush_ladder
for block in "discovery 990001" "heldout 20261129"; do
  set -- $block
  ./target/release/examples/rush_ladder \
    --arm baseline:operation_assembly_capture=0 \
    --arm candidate:operation_assembly_capture=1 \
    --mode duel --players 6 --games 600 --seed "$2" --turns 700 \
    --all 1 --assembly-trace 1 --out "$1.jsonl"
done
D=docs/sim-results/ai-quality/operation-assembly-capture
python3 $D/compact.py discovery=discovery.jsonl heldout=heldout.jsonl | gzip -n -9 > paired-games.jsonl.gz
python3 $D/analyze.py paired-games.jsonl.gz --json summary.json
```

| File | SHA-256 |
| --- | --- |
| `paired-games.jsonl.gz` (committed: 2,400 rows, the fields `analyze.py` reads) | `2a625ff5c3b965ff2e5846b3ac1121a2636bf99f2f347f10faa44d05365a8462` |
| `discovery.jsonl` (raw runner output, not committed) | `19ac09849d70f5f54a311718948c3aebe372bb1273fd44b0750016dc7aebb209` |
| `heldout.jsonl` (raw runner output, not committed) | `03306b1567af08a99a49de0500d54f5171531cf00be4799f0330d6e64953d494` |

Each compact row holds the block, seed, arm, the observed seat and its faction and result,
the winners and end turn, `stages` (waiting seat-turns by deepest stage), `attacking`
(seat-turns an operation attacked), `zero_hp` (`[turn, seat, target city, stage]` for every
wait on a 0 HP target) and `standings` (`[cities, VP, alive]` per seat at the end).
`summary.json` holds every count and interval below.

The tables below are the unedited output of `analyze.py`.

## discovery: seeds 990001 to 990600, 600 pairs

### Reach with the gene off

Operations waited on 17738 seat-turns and attacked on 25088.

| Stage | Deepest precondition met | Waiting seat-turns | Share of waiting | Games reaching this stage or later |
| ---: | --- | ---: | ---: | ---: |
| 0 | waiting, not assembling | 91 | 0.51% | 569 |
| 1 | assembling, not at war with the target's team | 74 | 0.42% | 569 |
| 2 | at war, target or its tile not visible or not the enemy's | 12970 | 73.12% | 569 |
| 3 | visible enemy target with HP left | 3822 | 21.55% | 484 |
| 4 | target at 0 HP, a military unit on its tile | 591 | 3.33% | 257 |
| 5 | empty 0 HP target, no free adjacent melee land unit | 155 | 0.87% | 83 |
| 6 | adjacent melee unit, none allowed to step in safely this turn | 0 | 0.00% | 19 |
| 7 | capture available | 35 | 0.20% | 19 |

Games with at least one available capture: 19/600 (3.2%, 95% CI 2.0% to 4.9%).

A seat waited on a 0 HP target in 403 seat-and-target episodes; the capture was available in 20 of them, for 35 seat-turns in total (per episode: median 1, max 5).

### Gene on against gene off, same seeds

- Pairs with any different final standing, winner or end turn: 17/600 (2.8%, 95% CI 1.8% to 4.5%).
- Pairs with the same final outcome but a different operation trace: 2.
- Pairs that differ in any way without an available capture in the gene-off game: 0.
- Pairs with an available capture in the gene-off game and no difference of any kind: 0.
- Pairs with a different winner: 0.

### The first seat offered a capture

Cities and VP are that seat's at the end of the game; gene off → gene on.

| Seed | Turn | Seat | Seat-turns offered (off) | Cities | VP | Alive | Won | Game end turn |
| ---: | ---: | ---: | ---: | --- | --- | --- | --- | --- |
| 990079 | 174 | 2 | 1 | 14 → 14 | 10 → 10 | yes → yes | yes → yes | 218 → 200 |
| 990095 | 249 | 4 | 1 | 5 → 1 | 4 → 4 | yes → yes | no → no | 313 → 315 |
| 990125 | 285 | 5 | 2 | 10 → 11 | 7 → 7 | yes → yes | no → no | 290 → 290 |
| 990140 | 308 | 3 | 1 | 3 → 3 | 1 → 1 | yes → yes | no → no | 345 → 334 |
| 990159 | 280 | 5 | 1 | 4 → 15 | 5 → 9 | yes → yes | no → no | 334 → 340 |
| 990168 | 231 | 3 | 1 | 3 → 2 | 2 → 2 | yes → yes | no → no | 315 → 305 |
| 990186 | 228 | 4 | 1 | 12 → 11 | 7 → 4 | yes → yes | yes → yes | 248 → 269 |
| 990249 | 279 | 3 | 3 | 16 → 17 | 9 → 10 | yes → yes | yes → yes | 362 → 313 |
| 990280 | 240 | 1 | 1 | 9 → 9 | 3 → 3 | yes → yes | no → no | 252 → 252 |
| 990330 | 211 | 4 | 2 | 8 → 11 | 8 → 9 | yes → yes | no → no | 265 → 303 |
| 990381 | 221 | 5 | 4 | 7 → 7 | 3 → 3 | yes → yes | no → no | 228 → 228 |
| 990387 | 239 | 1 | 1 | 7 → 8 | 3 → 3 | yes → yes | no → no | 242 → 242 |
| 990392 | 451 | 2 | 5 | 21 → 20 | 10 → 7 | yes → yes | yes → yes | 479 → 501 |
| 990474 | 74 | 2 | 1 | 5 → 0 | 5 → 2 | yes → no | no → no | 251 → 310 |
| 990476 | 314 | 2 | 1 | 8 → 14 | 6 → 8 | yes → yes | no → no | 383 → 342 |
| 990555 | 194 | 4 | 5 | 21 → 17 | 12 → 10 | yes → yes | yes → yes | 236 → 217 |
| 990557 | 156 | 4 | 1 | 6 → 1 | 4 → 3 | yes → yes | no → no | 189 → 189 |
| 990568 | 264 | 1 | 1 | 13 → 11 | 7 → 7 | yes → yes | no → no | 310 → 381 |
| 990592 | 237 | 1 | 1 | 0 → 0 | 5 → 5 | no → no | no → no | 340 → 377 |

Of those 19 seats, 6 ended with more cities with the gene on, 8 with fewer and 5 with the same.

Paired mean difference (gene on minus gene off) over all 600 pairs; pairs without an offered capture count as 0:

| Measure | Mean difference | 95% bootstrap interval |
| --- | ---: | --- |
| Final cities | +0.0000 | -0.0500 to +0.0583 |
| Final VP | -0.0067 | -0.0317 to +0.0167 |
| Won | +0.0000 | +0.0000 to +0.0000 |
| Game end turn | +0.1800 | -0.2283 to +0.6333 |

The same differences over only the 19 pairs with an offered capture:

| Measure | Mean difference | 95% bootstrap interval |
| --- | ---: | --- |
| Final cities | +0.000 | -1.579 to +1.789 |
| Final VP | -0.211 | -0.947 to +0.526 |
| Won | +0.000 | +0.000 to +0.000 |
| Game end turn | +5.684 | -7.316 to +19.368 |

## heldout: seeds 20261129 to 20261728, 600 pairs

### Reach with the gene off

Operations waited on 17584 seat-turns and attacked on 25272.

| Stage | Deepest precondition met | Waiting seat-turns | Share of waiting | Games reaching this stage or later |
| ---: | --- | ---: | ---: | ---: |
| 0 | waiting, not assembling | 60 | 0.34% | 570 |
| 1 | assembling, not at war with the target's team | 54 | 0.31% | 570 |
| 2 | at war, target or its tile not visible or not the enemy's | 13089 | 74.44% | 570 |
| 3 | visible enemy target with HP left | 3548 | 20.18% | 482 |
| 4 | target at 0 HP, a military unit on its tile | 582 | 3.31% | 235 |
| 5 | empty 0 HP target, no free adjacent melee land unit | 158 | 0.90% | 96 |
| 6 | adjacent melee unit, none allowed to step in safely this turn | 0 | 0.00% | 40 |
| 7 | capture available | 93 | 0.53% | 40 |

Games with at least one available capture: 40/600 (6.7%, 95% CI 4.9% to 9.0%).

A seat waited on a 0 HP target in 392 seat-and-target episodes; the capture was available in 45 of them, for 93 seat-turns in total (per episode: median 2, max 6).

### Gene on against gene off, same seeds

- Pairs with any different final standing, winner or end turn: 33/600 (5.5%, 95% CI 3.9% to 7.6%).
- Pairs with the same final outcome but a different operation trace: 1.
- Pairs that differ in any way without an available capture in the gene-off game: 0.
- Pairs with an available capture in the gene-off game and no difference of any kind: 6.
- Pairs with a different winner: 5.

### The first seat offered a capture

Cities and VP are that seat's at the end of the game; gene off → gene on.

| Seed | Turn | Seat | Seat-turns offered (off) | Cities | VP | Alive | Won | Game end turn |
| ---: | ---: | ---: | ---: | --- | --- | --- | --- | --- |
| 20261130 | 161 | 5 | 2 | 0 → 0 | 1 → 2 | no → no | no → no | 214 → 244 |
| 20261148 | 236 | 3 | 1 | 1 → 1 | 3 → 3 | yes → yes | no → no | 299 → 299 |
| 20261174 | 390 | 3 | 1 | 3 → 3 | 3 → 3 | yes → yes | no → no | 425 → 425 |
| 20261180 | 327 | 1 | 1 | 8 → 9 | 4 → 4 | yes → yes | no → no | 328 → 328 |
| 20261190 | 164 | 5 | 1 | 4 → 5 | 1 → 4 | yes → yes | no → no | 293 → 313 |
| 20261205 | 198 | 4 | 1 | 10 → 7 | 10 → 8 | yes → yes | yes → yes | 264 → 238 |
| 20261208 | 121 | 1 | 1 | 0 → 0 | 0 → 0 | no → no | no → no | 185 → 257 |
| 20261254 | 216 | 1 | 1 | 0 → 0 | 4 → 4 | no → no | no → no | 302 → 302 |
| 20261259 | 239 | 2 | 4 | 3 → 2 | 6 → 6 | yes → yes | no → no | 272 → 261 |
| 20261274 | 239 | 3 | 1 | 2 → 0 | 2 → 2 | yes → no | no → no | 274 → 272 |
| 20261286 | 222 | 2 | 8 | 2 → 2 | 1 → 2 | yes → yes | no → no | 288 → 281 |
| 20261307 | 187 | 4 | 1 | 5 → 8 | 7 → 8 | yes → yes | no → no | 439 → 270 |
| 20261361 | 230 | 5 | 6 | 14 → 13 | 13 → 12 | yes → yes | yes → yes | 243 → 241 |
| 20261403 | 266 | 5 | 3 | 17 → 15 | 10 → 11 | yes → yes | yes → yes | 334 → 305 |
| 20261404 | 295 | 2 | 2 | 8 → 8 | 5 → 5 | yes → yes | no → no | 302 → 302 |
| 20261413 | 233 | 1 | 3 | 6 → 7 | 5 → 5 | yes → yes | no → no | 274 → 282 |
| 20261419 | 63 | 4 | 1 | 15 → 15 | 11 → 11 | yes → yes | no → no | 235 → 235 |
| 20261444 | 191 | 0 | 1 | 6 → 5 | 2 → 2 | yes → yes | no → no | 241 → 252 |
| 20261475 | 245 | 2 | 6 | 11 → 11 | 11 → 11 | yes → yes | yes → yes | 270 → 259 |
| 20261478 | 234 | 0 | 2 | 15 → 12 | 8 → 6 | yes → yes | no → no | 279 → 289 |
| 20261483 | 291 | 2 | 1 | 14 → 15 | 12 → 12 | yes → yes | yes → yes | 299 → 296 |
| 20261518 | 217 | 5 | 1 | 7 → 7 | 2 → 2 | yes → yes | no → no | 221 → 221 |
| 20261548 | 240 | 5 | 1 | 17 → 16 | 10 → 11 | yes → yes | yes → yes | 324 → 318 |
| 20261565 | 203 | 1 | 3 | 10 → 11 | 9 → 9 | yes → yes | yes → yes | 265 → 240 |
| 20261571 | 205 | 2 | 2 | 3 → 5 | 4 → 4 | yes → yes | no → no | 324 → 266 |
| 20261580 | 233 | 0 | 2 | 1 → 0 | 1 → 1 | yes → no | no → no | 277 → 298 |
| 20261585 | 243 | 5 | 4 | 8 → 8 | 1 → 2 | yes → yes | no → no | 266 → 265 |
| 20261589 | 228 | 4 | 1 | 7 → 7 | 6 → 6 | yes → yes | no → no | 257 → 265 |
| 20261596 | 58 | 1 | 1 | 0 → 0 | 1 → 0 | no → no | no → no | 221 → 235 |
| 20261598 | 231 | 0 | 1 | 6 → 7 | 3 → 3 | yes → yes | no → no | 281 → 275 |
| 20261603 | 227 | 0 | 2 | 4 → 1 | 4 → 4 | yes → yes | no → no | 275 → 263 |
| 20261623 | 211 | 0 | 1 | 6 → 6 | 3 → 3 | yes → yes | no → no | 239 → 239 |
| 20261624 | 236 | 1 | 3 | 14 → 18 | 11 → 13 | yes → yes | yes → yes | 286 → 294 |
| 20261646 | 289 | 0 | 3 | 19 → 21 | 10 → 10 | yes → yes | no → yes | 292 → 294 |
| 20261659 | 210 | 1 | 6 | 35 → 26 | 11 → 10 | yes → yes | yes → yes | 429 → 316 |
| 20261667 | 214 | 3 | 1 | 3 → 1 | 4 → 4 | yes → yes | no → no | 244 → 307 |
| 20261680 | 196 | 0 | 1 | 2 → 2 | 2 → 2 | yes → yes | no → no | 200 → 200 |
| 20261681 | 226 | 4 | 2 | 13 → 12 | 6 → 6 | yes → yes | no → no | 280 → 289 |
| 20261690 | 282 | 0 | 1 | 8 → 10 | 8 → 8 | yes → yes | no → no | 328 → 327 |
| 20261700 | 242 | 2 | 2 | 20 → 21 | 10 → 13 | yes → yes | yes → yes | 313 → 293 |

Of those 40 seats, 12 ended with more cities with the gene on, 13 with fewer and 15 with the same.

Paired mean difference (gene on minus gene off) over all 600 pairs; pairs without an offered capture count as 0:

| Measure | Mean difference | 95% bootstrap interval |
| --- | ---: | --- |
| Final cities | -0.0167 | -0.0617 to +0.0217 |
| Final VP | +0.0117 | -0.0083 to +0.0333 |
| Won | +0.0017 | +0.0000 to +0.0050 |
| Game end turn | -0.3767 | -1.2400 to +0.3300 |

The same differences over only the 40 pairs with an offered capture:

| Measure | Mean difference | 95% bootstrap interval |
| --- | ---: | --- |
| Final cities | -0.250 | -0.925 to +0.350 |
| Final VP | +0.175 | -0.125 to +0.475 |
| Won | +0.025 | +0.000 to +0.075 |
| Game end turn | -5.650 | -18.325 to +5.125 |

