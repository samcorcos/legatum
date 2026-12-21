# The native map's fonts live in the checkout (2026-12-21)

PR 2321 failed only on CI: `overlays_match_the_web_map` passed locally but drifted by up to 44 of 255 in four chunks on
the `rust-test (platform)` job.

- **Cause: the Rust CI jobs do not run `npm ci`, so the `@fontsource` faces the renderer read from `app/node_modules`
  were missing.** The test had a looser bound for an unlettered map, which covered the faint names. But built wonders
  choose their spot against the city banners' sizes (`reference_banner_cover`), and a banner's size comes from its
  lettered name. Without the faces the banners measured differently and the wonders moved, which is far outside any
  bound. Reproduce locally by moving `app/node_modules/@fontsource` aside.
- **Fix: the four faces the native map uses (Cormorant 500 italic and 700, Libre Franklin 600 and 700, as `.woff`)
  and their OFL licences are checked in at `app/public/terrain/fonts`.** Every checkout, worktree and CI job now
  letters the map, the overlay and pieces goldens always hold the tight bounds, and `app-dist.sh` no longer copies
  fonts (Vite copies `public/`). `app/src/map/nativeFonts.test.ts` fails if a copy drifts from the `@fontsource`
  package the web loads.
- **Lesson:** when a renderer's layout depends on an optional asset, an "unchecked when missing" test is not enough;
  something else may depend on it. Make the asset always present instead.
