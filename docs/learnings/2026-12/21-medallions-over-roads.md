# Medallions over roads: what the overlay goldens did and did not see

Date: 2026-12-21 (`app/src/map/render.ts`, `crates/render/src/terrain/overlay/mod.rs`, issue 2322).

- **The layer order lives in three places**: the web's `render.ts` `draw`, the native `paint` in
  `terrain/overlay/mod.rs`, and the golden harness `tools/render-golden/overlays/main.ts`, which copies the web's order
  by hand. Change all three together: with the harness left behind, the golden test would hold native to the old order.
- **The overlay fixture had no chunk below level 2**, so the far-zoom resource marks (`far_mark`) were checked by
  nothing. Chunks `0 0 0` and `1 1 0` now cover them: with `far_mark` drawing nothing, both fail (max 2.60 and 3.33
  against a bound of 2.5), and no other chunk does.
- **Regenerating the whole fixture is a cheap check of the harness**: with the order changed, 16 of the 18 old chunks
  came back within 1 of 255. Only 4:4:2 (by 9) and 5:6:2 (by 3) moved.
- **On the web the move also put every tile overlay over the roads** (unpainted wonders' seals, natural wonders' bonus
  badges, reach wash, territory, placement and range marks), not only the medallions. A second move the same day put
  the roads right after the improvements, so yield icons, built wonders, their sites and their far-zoom badges are
  over them too (issue 2322). The Settle tint had to move too, to just before the
  roads: drawn over the roads it washes them out
  until they look broken (check with `roadsFixture` and the Settle lens on; late saves have no tinted tiles). Only the
  land, natural wonders, improvements and that tint are still under a road.
