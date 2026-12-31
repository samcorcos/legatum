## 2026-12-31: Cloudflare compresses by content type, and raw bytes are not on its list (#4684)

- **What happened:** the live site sent the 3D map's binary files (`mesh.v`, `mesh.i`, `skin.v`, `poses.f32`, `high.u16`, about 45 MB in all) uncompressed. Cloudflare Pages gives an unknown file ending the type `application/octet-stream`, which is not among the [types Cloudflare compresses](https://developers.cloudflare.com/speed/optimization/content/compression/).
- **Fix:** `app/hosted/_headers` gives these endings a type that is on the list. Measured on a preview for `unit-foot`: `mesh.v` 155 to 83 KB, `mesh.i` 53 to 24 KB, `poses.f32` 159 to 125 KB. `text/plain` gave the same sizes. `application/x-protobuf` was chosen because it is a binary type, so nothing treats the bytes as text.
- **A repeat visit still costs nothing:** the ETag becomes a weak one (`W/"..."`), and asking again with it still answers 304.
- **A new kind of binary file under `/map-gpu/` needs its own rule.** `app/scripts/hosted-headers.test.mjs` fails without one.
- **Testing headers is cheap:** a folder with a few files and a `_headers` file is enough for a Pages preview. It needs no build of the game.
