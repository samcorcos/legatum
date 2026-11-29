## 2026-11-29: Keep clustered terrain changes local

- `TerrainCache.staleNear` formerly marked every cached chunk stale when more than 400 tiles changed. A large cluster of fog changes therefore invalidated distant cached terrain. Enumerating intersecting chunk coordinates per cached scale preserves the same painting margin without that cliff. Exact upper edges remain exclusive; negative coordinates and the stand-in scale use the same calculation.
- `TerrainCache.update` also rebuilt both organic sprite plans after visibility, ownership, population or wall changes. Those plans depend on explored terrain, region structure and city presence, already represented by `landChanged`. Retain the plans when these inputs are unchanged. Region comparison itself remains unchanged.
- Removed unused min/max dirty bounds. Improvements, roads and pillage markers in 2D are drawn by the dynamic renderer, not this terrain-cache signature; they do not require repainting terrain chunks.

### Bounded measurement

Headless Chromium, device scale 1, organic sprites loaded. Both implementations used the same synthetic 60×40 view, with Forest every seventh tile and Grassland elsewhere, no cities or owners. Toggle visibility in the upper-left 21×21 tiles (441 changes), alternating original/changed views for 12 updates. Populate cache bookkeeping at level 4 (512 / 1.2 world-pixel chunks), covering the map's positive bounds: 54 entries. No chunk canvases are painted in this update-only measurement.

| Measurement | Before | After |
| --- | ---: | ---: |
| Stale entries after clustered update | 54 | 12 |
| Median cache update, milliseconds | 2.3 | 0.8 |

The stable finding is 42 unaffected entries retained; timing is a small local microbenchmark, not an end-to-end frame-rate or late-game speed claim. It does not measure repaint time, GPU cost, or a full UI turn.

### Warm-cache rendered equivalence

The initial 20×16 screenshot comparison drew only after updating visibility, so it checked cold final-image equivalence, not cached invalidation. A replacement browser check fully paints the original 60×40 synthetic terrain view (Forest, Hills, Plains and Grassland) at near/far positions and zooms 0.65 and 1.2 before updating visibility in the upper-left 21×21 tiles (441 changes). It asserts that all existing chunks are clean and that three scales are retained (stand-in level 9 and levels 3 and 4), then revisits all four positions in reverse order after the update and settles each draw.

| Viewport | Warm chunks | Baseline repaints | Candidate repaints | Unaffected chunks retained |
| --- | ---: | ---: | ---: | ---: |
| 1000×600 | 93 | 93 | 28 | 65 |
| 1440×900 | 104 | 104 | 28 | 76 |

All eight settled baseline/candidate canvas comparisons had zero differing RGBA channels. Draw statistics reported no missing or exposed chunks and no failures. The near/high-zoom 1000×600 and near/low-zoom 1440×900 screenshots were also inspected for terrain and fog-edge continuity. This measures actual cache repaint counts, not full-game frame time or GPU cost.

Private reproducibility artifacts: `/tmp/terrain511-warm.cjs`, `/tmp/terrain511-warm-results.json`, and `/tmp/terrain511-warm-{1000x600,1440x900}-{near-high,far-high,near-low,far-low}.png`. These synthetic terrain-render checks are not a whole-game UI tour; the temporary baseline module uses commit `a7eec1dc6006b0017c2a004be18a2f93b25804df`.

Validation: 43 focused tests passed across chunk cache, land-change classification, terrain sprite coverage and 3D rebuild maths. TypeScript and production build passed.

### 3D audit / remaining scope of #511

`scene.ts` already updates fog and small terrain deltas in place, handles owner-only changes through borders/cities, and uses a flora key to retain unchanged flora during static builds. A terrain-class change count above 16 still takes the full field path. `rebuildDelta.ts` currently groups road, improvement, pillage and city changes into `staticChanged`, which causes both roads and cities to rebuild, though flora may be retained. Splitting these flags or rebuilding individual city/improvement groups requires separate measured work, especially where terrain height or city clearings change. This patch changes no 3D behavior and does not claim to finish that part of #511.
