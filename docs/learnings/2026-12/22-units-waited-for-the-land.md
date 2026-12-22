# Units on the native map waited behind the land they stand on

**Date:** 2026-12-22 (issue #2541)

- Land chunks and unit pieces were painted on the same rayon threads, first come first served, and a frame asks for the
  land first. When the camera reached unpainted ground, a dozen units waited for about a dozen megabyte-sized chunks,
  and the fight's arrows flew from bare tiles.
- Units and banners now have two threads of their own (`work::spawn_first`). As a 1170x2532 map at 3x opened on unpainted
  ground of the p892 save (4-core Linux, release build, 3 places, 3 runs each), all 14 or 15 pieces were in after 16 to
  35 ms, against 172 to 329 ms before; the land took no longer. Not measured on an iPhone.
- `Land::Ready` means the art has loaded, not that a unit is on screen. Ask `Pieces::arrived` for that.
