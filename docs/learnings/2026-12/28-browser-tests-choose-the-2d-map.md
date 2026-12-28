# Browser tests choose the 2D map themselves (2026-12-28)

- A site built with `LEGATUM_WEB_MAP=1` opens in 3D since `docs/design/decisions/2026-12/28-3d-is-the-default-map.md`. CI's smoke
  tests and the test that gates a deploy run on such a site, on Linux runners without a graphics card.
- So the shared fixtures, `hosted.spec.ts`, `rustmap.spec.ts` and `mapSurface.spec.ts` run `flatMap` (`app/e2e/fixtures.ts`), which
  saves the choice of 2D when there is none. A new spec that opens its own browser context adds it too.
- One test in `mapSurface.spec.ts` leaves the choice empty and checks that the game opens in 3D.
