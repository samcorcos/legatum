# Porting the web map's units and city banners to the native renderer

Date: 2026-12-20 (`crates/render/src/pieces/`, test `crates/render/tests/pieces.rs`, web harness
`tools/render-golden/web-map.cjs`). Follows `20-native-static-layers.md`.

- **Blend in gamma space, as the browser does.** A browser canvas composites sRGB-encoded values directly. With an
  sRGB render target the GPU blends in linear light, so every translucent edge (halos, shadows, antialiased text,
  the banners' plates over the land) came out brighter than the web's. The renderer now uses plain `Rgba8Unorm`
  textures and a non-sRGB target (`Bgra8Unorm` on iPhone), and the shader passes colours through unconverted.
  That replaced the shader's sRGB-to-linear step from `20-rust-map-renderer-wgpu.md`.
- **One painted piece per unit or banner, not a sprite atlas of parts.** The web caches whole token and banner
  canvases keyed by everything they show, so each native piece is painted once on the CPU (tiny-skia, at the device
  pixel ratio, with the web's own drawing order and blend modes) and drawn as one textured quad. Layout runs every
  frame in CSS px and is cheap. A piece at a new size paints on rayon, and the same piece at its last size stands in,
  scaled, until it is back.
- **The web rounds the banner plate's corner, not the anchor** (`bannerRect`: `round(x - ax)`). Rounding the anchor
  first put plates whose half-width ends in .5 one pixel to the right (Sakai). Pick the whole-pixel anchor that
  lands the plate where `round(x - ax)` does.
- **Banner text needs the 700 weights** (`cormorant-latin-700-normal.woff`, `libre-franklin-latin-700-normal.woff`),
  which the static layers did not ship. `smallCaps` measures one glyph at a time, so summing advances matches the
  browser without kerning. Glyphs are filled as outlines (ab_glyph to tiny-skia paths), so halos stroke properly.
- **The web map's whole canvas is a good golden reference for pieces.** `window.legatumMap.camera` is the live camera
  object: assign `x`, `y` and `zoom`, call `redraw()`, wait, and assign again (the game pans on load), then read the
  biggest canvas. Its pixels line up with the native frame at the same tile and zoom to the pixel. The land under the
  pieces differs slightly, so the test compares 8x8 block means of crops around banners and units: banners come out
  at a mean of 1.4 to 2.8 of 255; units at about 5, because the web draws figures at fractional positions and
  resamples the 256 px paintings differently.
- **Leave out what the native map does not draw yet**: crops must avoid resource medallions, the selected unit's hex
  and range, the selected city's panel bar and the strength cue.
- **A git worktree has no `app/node_modules`**, so the faces are missing and banners render blank. Symlink the main
  checkout's (`ln -s <checkout>/app/node_modules app/node_modules`) and never commit it: the `node_modules/` ignore
  rule matches directories, not a symlink. The Rust CI jobs have no fonts either: the test then checks only the
  units, more loosely.
- **The installed apps need the art under its own names** (`tools/release/app-dist.sh`): `terrain/units/*-256.png`
  and `*-roundel.svg`, every `icons/*.svg`, `heraldry/glyph-*.svg` (also looked up as `faction-*`) and the two 700
  faces. In a checkout, `PieceArt::locate` reads `app/src/assets` directly.
- **The web fades a banner with a unit behind it to 42% only with a mouse** (`bannerUnitOverlapAlpha`); on a touch
  screen it stays whole unless that unit is selected. The headless reference uses a mouse, so Biel shows faded there
  and whole natively; the native map follows the touch rule until it has selection.
