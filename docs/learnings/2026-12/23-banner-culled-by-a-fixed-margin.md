# A margin for dropping off-screen art must grow with the zoom (2026-12-23)

Both maps skipped a city once its centre was 120 px below the screen, but its banner stands above the city by an amount
that grows with the zoom and the town's size: about 130 to 140 px for a metropolis at the closest zoom, before the banner's own
height. So the banner of a big town just below the screen vanished while it should still have shown. Work the margin out
from the same offset that places the thing (`banner_off_screen` in `crates/render/src/pieces/layout.rs`,
`bannerOffScreen` in `app/src/map/render.ts`), and test it at the closest zoom.
