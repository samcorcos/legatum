## 2026-11-30: Isolate 3D static layer rebuilds on single-tile turn deltas

- `rebuildDelta.ts` previously collapsed road, improvement, pillage, and city changes into a single `staticChanged` boolean, and `scene.ts::buildStatic` always rebuilt both hex grid and territory borders (`makeEdges`) plus both settlements and improvements (`buildCityKit`).
- Splitting `staticEdges.ts` into `makeGrid` / `makeBorders` / `makeEdges`, splitting `cityKit.ts` into `buildSettlementKit` / `buildImprovementKit` (with `buildCityKit` preserved as their wrapper), and introducing `staticRebuildPlan` in `rebuildDelta.ts` allows `MapScene.buildStatic` to retain every unaffected static layer (`grid`, `borders`, `flora`, `roads`, `cities`, `improvements`) in place.
- Structural equivalence is verified by unit tests in `app/src/map3d/rebuild.test.ts`: `makeGrid` + `makeBorders` match `makeEdges` vertex-for-vertex, and `buildSettlementKit` + `buildImprovementKit` match `buildCityKit` across instance matrices, colors, and `instanceMemory` attributes.

### Bounded measurement

Node.js v22, synthetic 60×40 mid-game `PlayerView` (12 cities of population 4–10 across 4 factions, ~400 owned tiles, 60+ road tiles, 80 improvements, ~85% explored land/ocean mix). Median of 25 runs after 5 warmup runs; measures CPU geometry-build cost of the affected static layers (flora excluded because flora was already retained via `floraKey` when city positions and explored/terrain classes were unchanged).

| Single-tile / turn delta scenario | Rebuilt layers (Before → After) | CPU build median ms (Before → After) |
| --- | ---: | ---: |
| Improvement pillaged/repaired or built >2 hexes from cities | 5 → 1 (`improvements`) | 97.60 → 0.13 |
| City grows / builds walls / changes worked tiles | 5 → 1 (`cities`) | 97.60 → 15.67 |
| Improvement built within 2 hexes of a city | 5 → 2 (`cities`, `improvements`) | 97.60 → 15.80 |
| Road built or removed | 5 → 1 (`roads`) | 97.60 → 17.16 |
| Unowned fog reveal (edges portion only) | 2 → 1 (`grid`) | 60.35 → 30.98 |

The hardware-independent finding is the reduction from 5 rebuilt static layers to 1–2 layers on common mid/late-game turn deltas; the millisecond timings are a local CPU geometry-build microbenchmark under shared-host load, not an end-to-end GPU frame-rate claim.
