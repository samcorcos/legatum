# 2026-11-29: The trailing-science gene shows no repeatable effect on public seeds

Refs #367. Written by Devin (Cognition; agent: devin).

`trailing_science_focus=1` was played against the built-in genes on rules 70 (engine
`d85c40ab`): 300 primary and 300 held-out public seeds, six scripted Hard seats, once with one
measured seat running the gene and once with all six. Data, scripts and every table are in
`docs/sim-results/ai-quality/trailing-science/`.

- One seat running the gene: wins 40 to 38 of 300 (primary) and 52 to 52 (held-out); both
  intervals include 0. In 132 and 134 of the 300 pairs the two arms ended in the same state.
- All seats running it: trailing seats' end-of-game Science was +3.72 per turn in the primary
  block (interval +0.48 to +6.98) and +0.13 in the held-out block (-3.77 to +3.99). The primary
  gain did not repeat.
- End-of-game VP spread was lower with the gene in both blocks (-0.27 and -0.19 VP) with both
  intervals including 0.

The lesson for later measurements: the primary block alone had ten intervals excluding 0,
including a +6.3 point win-rate difference for a seat that was treated no differently from its
rivals. Without the held-out block that would have read as a result. Keep a held-out block and
report how many intervals were looked at.

This is not the designer-seat gate and does not validate later rules versions. The gene stays 0.
