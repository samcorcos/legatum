# Porting the web map's static layers (roads, improvements, wonders, sites, names, ruins, camps) to Rust

Date: 2026-12-20 (`crates/render/src/terrain/overlay/`, tests in `crates/render/tests/overlays.rs`, web harness in
`tools/render-golden/overlays/` and `tools/render-golden/web-overlays.cjs`). Follows `20-native-sprite-layers.md`.

- **Chromium's `drawImage` shrinks from mip levels at the default `imageSmoothingQuality = 'low'` too**, not only at
  `'high'`. Plain bilinear sampling of the wonder and improvement art left noisy block diffs of 3 to 6; drawing every
  overlay through the mip-level `Sprite` path brought them under 2.
- **The web places improvements, landmark spots and names against town and banner covers.** Banners are not ported,
  so both sides of the golden test (the harness page and the native port) use town covers only. Once banners are
  ported, add their covers back in both places at once.
- **The visible towns beside an improvement are stamped again over the improvements even when no improvement disc
  is in the chunk**, because the web stamps by the improvement tiles in reach, not by what it drew. Gating the stamp on
  drawn discs left towns missing their restamp.
- **Roads, wonders and built wonders are drawn "behind towns"**: on a scratch canvas, with every stamped town cut out
  (`destination-out`), then laid over the map. Source-over is associative, so a layer can be checked on its own: draw it
  on a transparent canvas and compare it laid over flat grey.
- **The far-zoom seals need the SVG icon set** (`app/src/assets/icons/building-*.svg`). They are rendered with `resvg`
  (it shares tiny-skia with the painter) and tinted ink as the web tints them. Without them a far chunk was off by 14.
- **Fonts: the web loads `.woff2`, but `@fontsource` ships the same face as `.woff` too.** WOFF1 is zlib per table
  and takes about 40 lines to unpack into an sfnt (`miniz_oxide`), with no Brotli decoder needed. `ab_glyph` scales by
  ascent minus descent, not by the em, so a CSS `font-size` must be multiplied by that height over units per em.
  Letter-spacing is added after every glyph, so the width is the sum minus one track.
- **The harness must paint a padded canvas** (3x3 chunks, crop the middle one): the web culls by its own viewport, and
  a chunk-sized canvas dropped wonders and names whose centres lay just outside it.
- **`fieldsOnly` improvement art needs the terrain piece sprites loaded in the harness** (`terrainSpritesReady`)
  before the first paint. Otherwise the first paint silently skips them.
- **Labels cross chunk edges**: the kept-clear pass runs over every name in the same order in each chunk, so a name
  split across two chunks is placed the same way in both. Only names that touch the chunk are drawn.
- **The Rust CI jobs do not run `npm ci`**, so the `@fontsource` faces are missing there and the map is unlettered.
  The faint names alone stay inside the general golden bound, so `tests/overlays.rs` holds blocks to 2.5 only when the
  fonts are installed, and says so on stderr when they are not. Installed apps get the faces from `app-dist.sh`.
