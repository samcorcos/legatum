# Principles of the Map

**Date:** 2026-12-29

**Decision:** Adopt the five plain-English principles, the Map Test, and the three collision rules in [`docs/design/principles-of-the-map.md`](../../principles-of-the-map.md) as Legatum's enduring philosophy for map generation, starting placement, and fog of war.

- **Pure map rules, separate from visual presentation:** Map readability, visible growth/war damage, and ambient animations move to the companion visual/UI charter (`Principles of Design`), while 2D/3D view parity stays a dated platform decision rather than a timeless map principle.
- **Future map types stay open:** Deliberately excludes "everyone starts on one continent" and fixed land-per-empire density as timeless principles so players can choose smaller/crowded maps or future map types such as archipelago or ocean-heavy maps.
- **Historical start terrain (Principle 3):** Sets the enduring goal that starting neighbourhoods reflect each people's historical terrain while keeping opening yields fair (today only India, Rome, and the Mongols have start terrain preferences in the generator; extending this to other peoples is future map-generation work and reopens the earlier 2026-11-02 start-lean experiment recorded in `docs/sim-results/start-lean-2026-11-02.md` with new testing).
- **Fair rival-human spacing (Principle 4):** Rival humans are placed as far apart as fair starting sites allow (with permanent teammates kept together), using the same pool of valid starts so humans get neither an artificial advantage nor an unfair penalty compared to AI starts.

**Why:** Keeps map-generation philosophy plain, focused, and open to future map types without duplicating visual presentation or economy rules.

**Issue/PR:** `#4094`
