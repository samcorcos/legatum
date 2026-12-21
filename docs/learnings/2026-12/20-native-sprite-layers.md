# Porting the web map's sprite layers (glyphs, woods, rivers, pieces, towns) to the Rust land painter

Date: 2026-12-20 (`crates/render/src/terrain/{sprite,features,rivers,towns}.rs`, tests in
`crates/render/tests/terrain.rs`). Follows `20-native-land-painter.md`.

- **In the default look most of `drawGlyphs` and `drawOrganic` is dead code.** `plans.near.covered` holds every
  explored forest, hill and mountain, so `drawFeatureArt` (the old `terrain/forests`, `hills`, `mountains`, `far`
  folders) and `drawOrganicSprite` are never reached. What is drawn: a lone tree or dune accent on about 1 open
  tile in 10 (`ground/plains/256/tree-no-patch.png`, `ground/desert/256/desert-1.png`, alpha 0.72), tundra snow
  ellipses, and `drawForest` (the tree library plus Lumber Mill sawmills and log stacks). There are no text glyphs.
- **Chromium's `drawImage` at `imageSmoothingQuality = 'high'` shrinks from the nearest mip level** (floor of the
  level of detail, 2x2 box mips) sampled bilinearly, not a trilinear blend. A canvas probe of one sprite at many
  sizes put the trilinear guess four times further from Chrome. Enlarging is probably bicubic in Chromium; the port
  is bilinear there, which shows only as slightly softer town art at the closest zoom.
- **`riverArt.ts` `hash2` multiplies in doubles before `| 0`**, so the second product is past 2^53 and has lost its
  low bits. A Rust port with wrapping i32 multiplies gives different meanders; multiply in f64 and then apply
  ToInt32.
- **The town art is not under `app/public/terrain`.** `cityArt.ts` imports `app/src/assets/cities/**` and the wall
  footings `app/src/assets/construction/*-walls-stage1*.png` (keyed `-walls-footings`), and the per-sprite scales
  come from `app/src/map/cityScale.json`. Vite hashes these into `dist/assets/`, so an installed app that wants
  towns must ship them as `terrain/cities` and `terrain/construction` (`CityArt::locate` looks there after the
  checkout path).
- **The golden saves had no rivers and almost no towns**, so the fixture gained a composite view: the p892 view
  with its tiles, cities and eras replaced from `tests/fixtures/terrain-rivers-towns.txt` (a seed-7 AI game at
  turn 220, every era, varied wall levels). The headless-Chromium harness feeds the same JSON to the web's
  `TerrainCache.update` and then stubs `update`, so the live game cannot overwrite it. Keep the view's factions:
  the web colours borders by the game's seats, not by the view's factions, so overriding them gives a false
  border mismatch.
- **Lumber Mill pieces shift away from a neighbouring city's banner** by neighbour index 1 (SE) and 2 (SW), not 4
  and 5.
- **Pre-existing, not from the sprites:** explored ocean in the base painter is about 1.2/255 brighter than on the
  web. It shows only where a chunk is mostly explored sea (the composite's overview levels 0 and 9 and chunk
  3:2:1 sit just over the 1/255 block mean, with every sprite layer off on both sides too), so those chunks are
  left out of the fixture. Truncating intermediate values to 8 bits narrowed it, which points at Skia's per-step
  8-bit stores; not yet fixed.
- **Speed:** drawing sprites through per-pixel closures cost about 24 ms a chunk; precomputing each sprite's
  texel axes once per draw brought towns to about 2.4 ms. Running every sprite pass in parallel 32-row bands
  (each pass clips to its band) brought the whole new set of layers to about 3-10 ms a chunk over the base painter.
- **The GPU mesh no longer draws woods or rivers when the land is painted**, so the tree atlas (`src/art.rs`
  `ArtSet`) and the shader's sprite path are gone; the mesh keeps only the city markers and units.
