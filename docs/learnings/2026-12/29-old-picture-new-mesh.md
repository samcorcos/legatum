# A browser can pair a reworked 3D model with its old texture for up to four hours (2026-12-29)

The 3D map's packs sat at fixed addresses (`map-gpu/board/<pack>/<file>`). The live site makes a browser recheck the manifest and
meshes every time (`max-age=0`), but serves the packs' `paint.webp` with `max-age=14400`. So for up to four hours after a rework, a
browser can put the old picture with the new mesh. If its size changed, the renderer refuses the pack, each retry reads the same
cached picture, and the unit stands as its flat painting. If the size did not change, the new mesh wears the old paint.

This is the likely cause of a flat Phalangite in a playtest after the map was switched to 2D and back (#3876): #3840 had just taken
its picture from 1536x1280 to 1536x1024. It was not confirmed in that browser. A unit is also painted while its pack is on its way,
after any failed fetch or unpacking, and when `pose_units` leaves it out. The console tells them apart: `3D map: no pack
unit-phalangite`, with `paint.webp is not [1536, 1024]`, is this one.

`mapSurface.ts` now adds the manifest's sha256 of each file to its address (`?v=`), so a changed file is always a new address.
Other files under a fixed name can have the same fault if the live site gives them a cache lifetime. Not all have one
(`guide/peoples.json` is `max-age=0`), so check the headers it sends.
