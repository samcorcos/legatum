# River-aware starting-site placement comparison
<!-- 2026-12-07 | Design and map generation | Refs #1013 -->

This draft tracks an isolated comparison of the shipped generator and a single deterministic pass over an already legal starting layout. It is an experiment branch and should not be merged as a gameplay change.

The comparison uses two fresh cohorts of eight-player Standard maps, seeds 73001–73088 and 74001–74088. For each layout, use the river-mask counterfactual from the [Rules 116 baseline audit](07-river-start-fairness.md). Evaluate the design thresholds in #1013 before deciding whether the placement change earns a separate implementation.
