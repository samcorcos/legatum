# Old S2 terrain sprites deleted: the organic switch was gated on them

Date: 2026-12-20 (`app/src/map/terrainVariant.ts`, `terrain.ts`).

- The old one-sprite-per-hex art in `app/public/terrain/{forests,hills,mountains,far}` (about 2.3 MB, 83 files), its
  cutting script `tools/art/terrain_variety_assets.py`, the `?organic=0` switch, `drawFeatureArt`, `drawOrganicSprite`
  and the forest coverage test that measured those sprites were deleted (user: an outdated version of the gameplay art).
- Non-obvious: `isOrganic()` was `wantsOrganic() && sprites.size > 0`, so the whole default look (organic regions, the
  tree library forests, the painted improvement pieces) was switched on by the *old* sprites having loaded. It is now
  gated on the tree library (`treesReady()` from `forest.ts`, checked once after `terrainSpritesReady()` loads). If the
  trees fail to load, the map falls back to the drawn glyphs; before, it fell back to the old forest sprites.
- The organic plan (`planOrganic`) stayed for its `covered` mask, which decided which hexes skip the drawn glyphs. That
  mask is just "the tile is in a region", so the plan was deleted on 2026-12-23 and the map asks the region instead.
- An old `?organic=0` link is ignored and shows the default look.
