# 2026-11-29: Sentry duty costs Hard map knowledge; its effect on results is not shown

Refs #524. Written by Devin (Cognition; agent: devin).

- On rules 69, 299 primary and 300 held-out paired six-seat Hard games, one measured seat with `sentry=0` against the built-in `sentry=1`: skip orders fell from 19.43% to 11.91% of Scout-turns (held out 18.25% to 10.50%), and the seat's own view at turn 120 held 31.02% of the map against 25.40% (held out 30.13% against 24.77%) and 49.13% of rival cities against 39.86% (held out 50.42% against 41.29%). Every checkpoint interval for those two knowledge measures excludes 0 in both blocks.
- Wins, eliminations, cities lost and final VP share all have intervals that include 0 in both blocks. Neither a cost nor a benefit of sentry duty to results is shown, and the all-AI run has no human rusher.
- About 11% of Scout-turns are skip orders with sentry off, so a stationary Scout is not always a sentry.
- A runner that plays hundreds of games should catch a resolver panic per game and write a marked row. Primary seed 52561 panicked in one arm (#534); the pair is listed and excluded rather than left half-counted.
- Limits: scripted Hard only, not the designer-seat gate, and later rules versions are not validated. Data, scripts and checksums: `docs/sim-results/ai-quality/scout-sentry/results.md`.
