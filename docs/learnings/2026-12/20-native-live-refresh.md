# Native map: live refresh without waiting, banners' covers, resource medallions

Date: 2026-12-20 (`crates/render/src/chunks.rs`, `crates/render/src/terrain/overlay/{mod,labels,resources}.rs`,
`crates/render/src/pieces/layout.rs`; tests in `crates/render/tests/{chunks,overlays}.rs`). Follows
`20-native-static-layers.md` and `20-native-units-banners.md`.

- **Swap an `Arc`, never lock the painter.** `Chunks::update` took the painter's write lock while a worker held its
  read lock through a first dense paint (seconds). Now each paint job holds the `Arc<TerrainPainter>` it started
  with, and a new view is taken into a clone on its own thread and swapped in when done; views arriving meanwhile
  coalesce to the newest. With every worker busy, `update` plus a frame returns in under 0.1 ms. Paints tagged with
  an older generation are shown only if nothing better is there and stay stale.
- **Taking a view in is mostly the copy.** On p893 a turn's `TerrainPainter::update` is 0.3 to 8 ms; cloning the
  painter (fields, softs, relief images, the forest) is 4 to 25 ms. Fine off the drawing thread; if it ever matters,
  put the big immutable parts behind `Arc`s so the clone is shallow.
- **Invalidate names by what each level keeps, not by "the names changed".** The overlay diff used to repaint the
  whole map whenever a name, a camp or a town's footprint changed, which early turns hit often (exploring moves a
  region's name). The lettering pass depends on the zoom alone, so `labels::kept` runs it per level for both views
  and the symmetric difference of the kept (name, box) pairs is exactly what must repaint, cascades included.
  A turn now stales 6 to 18 of 45 chunks at level 5 instead of all of them; `a_turn_repaints_every_chunk_it_changed`
  checks on real turns that every chunk left alone equals a fresh painter's.
- **`cityArtCovers` is empty zoomed out** (`isFar`): medallions there only avoid the seals. Using the towns' covers
  at far zoom pushed medallions to the side slot (block diff 12).
- **Banner covers for a chunk are pan-independent**: `cityBanners` with the camera at the world origin, every city
  placed (no culling), divided by the zoom gives world rects per level. The web culls cities 200 px off screen, so
  far names can differ at a screen's edge; inside it they agree. Built wonders use `referenceBannerCovers` (banner
  blocks at zoom 0.9 with the town's `townScale`, own cities with meters), not the towns alone.
- **The overlay harness needs `app/src/wasm-pkg`** (render.ts imports the engine), which a worktree lacks: copy the
  main checkout's (ignored by Git). `cityBanners` is now exported from `render.ts` for the harness.
- **A missing medallion is not invisible natively**: the web skips a medallion while its image loads, but a native
  bundle without `terrain/resources/` falls back to the far mark. The app-bundle test
  (`APP_TERRAIN=... cargo test --release --test overlays -- --ignored`) catches a missing folder (4181 bytes differ
  in the first chunk).
