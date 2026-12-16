# 2026-12-16 · The Return queue sweeps the map (#2033)

Return and the turn's Next button walk through units and aircraft as one group, in map order: after an order, the
nearest unit still waiting comes next (same tile or city first); stepping past units without orders visits each once,
starting from the west. Urgent items (offers, a city under attack, broken orders) still come first.

Why: the maintainer found the queue jumping across the map and back (it went by creation order, and put every plane
after every land unit). Giving orders in a coherent sweep keeps the map in view. An aircraft's order now moves the
selection on like a land unit's, because a Bomber that had struck still had to be skipped by hand.
