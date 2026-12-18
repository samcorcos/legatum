# 2026-12-18 · Faction start-location biases for Rome and Mongols (#2212)

Generalize `assign_india_starts` into `assign_faction_starts` (`crates/core/src/mapgen.rs`, Rules 163). After `pick_starts` chooses valid start positions, swap already-picked starts in fixed priority order (deterministic seat tie-break) while keeping `START_MIN_QUALITY`, `START_MAX_QUALITY_SPREAD`, and `layout_ok` intact after every swap:

- **India** *(existing)*: most passable land within radius 8 (clustered city network).
- **Rome**: most passable land in the `6..=10` ring strictly closer to that start than any other (open barbarian frontier).
- **Mongols**: most `Grassland` / `Plains` flatland within radius 5 (cavalry maneuverability).

All other factions stay neutral. Picked starts are only swapped, never regenerated, so this pass cannot cause map generation to fail or relax start-quality fairness.

Why: An earlier broad terrain lean across all factions was measured and left out (`docs/sim-results/start-lean-2026-11-02.md`) because it did not lift weak factions and risked skewing yields. However, with Rome's Camp-to-City frontier design (#2203 / #2216), being sandwiched in the middle of the map by three capitals within 12 tiles prevents Rome's barbarian frontier from spawning at all (observed in a replayed Dec 17 8-player game). Likewise, Mongols' cavalry identity breaks when spawned in dense rough terrain. Limiting the swap strictly to Rome's frontier and Mongols' flatland (alongside India's existing land swap) preserves the 8 Food / 8 Production founding-ring equality and quality-band guarantees while protecting each faction's core opening decision.
