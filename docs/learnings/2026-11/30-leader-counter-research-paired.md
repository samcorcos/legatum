# 2026-11-30: The leader-counter-research gene shows no gain on public seeds

Refs #367. Written by Devin (Cognition; agent: devin).

`leader_counter_research=1` was played against the built-in genes on rules 71 (unmodified master
`732b49b0`): 300 primary and 300 held-out public seeds, six scripted Hard seats, once with one
measured seat running the gene and once with all six. Data, scripts and every table are in
`docs/sim-results/ai-quality/leader-counter-research/`.

- One seat running the gene: wins 49 to 54 of 300 (primary) and 45 to 50 (held-out); both
  intervals include 0. In 54 and 51 of the 300 pairs the two arms ended in the same state.
- All seats running it: no interval on trailing seats' Science per turn excludes 0, and five of
  the six differences at turns 150, 175 and the end are negative.
- All seats running it: trailing seats ended with fewer technologies in both blocks (-0.72,
  interval -1.40 to -0.02, and -0.76, -1.39 to -0.12). Games also ended earlier (-6.9 and -5.4
  turns), and at turn 175 the technology difference is inside its interval in both blocks, so
  this run does not separate the two.
- VP spread at the end moved -0.03 and -0.07 VP; both intervals include 0.

The lesson for later measurements: an `end` metric compares two games that can stop on different
turns. Read it next to the game-length difference and a fixed-turn checkpoint before calling it
an effect.

This is not the designer-seat gate and does not validate later rules versions. The gene stays 0.
