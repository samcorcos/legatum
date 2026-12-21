# The peoples' paintings on the native pages (2026-12-21)

- **iOS reads the web build's WebP.** ImageIO decodes WebP since iOS 14, so the native pages use the same
  `people-<id>-512` files the website serves, with no conversion of their own. Vite puts a hash in each name, so
  `tools/release/native-portraits.sh` copies them to `people/<id>.webp` after the build and stops when one is missing.
  All 13 add 1.2 MB to the app. SVG art still needs a raster copy: ImageIO does not draw it.
- **The phone's rows on the web show paintings, never emblems.** The faction glyph appears on the phone only in the race
  pill at the top; crests and seals are for desktop and celebration plates. Check the web row before adding an emblem.
- **A portrait column costs the name its width at 320 pt.** The race row keeps a readable name only because the rank left
  its own column for the line under the name ("2nd · War").
- **An unmet empire's people must not reach the page.** The session sends no `faction` for one (`RaceTeam::face` is
  none), so no view can show its face by mistake; `client_diplomacy.rs` checks it.
