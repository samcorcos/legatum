# A reworked 3D unit showed as its flat painting for up to four hours (2026-12-29)

The 3D map's packs sit at fixed addresses (`map-gpu/board/<pack>/<file>`). The live site makes a browser recheck the manifest and
meshes every time (`max-age=0`), but Cloudflare serves `.webp` with `max-age=14400`. After #3840 a returning player got the new
Phalangite's manifest and mesh with the old `paint.webp` from the browser's cache. Its size had changed (1536x1280 to 1536x1024),
so the renderer refused the pack, and each retry read the same cached picture. A picture of unchanged size is worse: it is
accepted, and the new mesh wears the old paint.

`mapSurface.ts` now adds the manifest's sha256 of each file to its address (`?v=`), so a changed file is always a new address.
Anything else served from `app/public` under a fixed name has the same four hours: give it an address that changes with its content.
