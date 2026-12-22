# The peoples' paintings on the native pages (2026-12-21)

- **Native art comes from the repository, not the web build's output.** The build's WebP copies of the paintings
  carry a hash in their names, and an app built without the web build (the simulator screenshots) has none.
  Converting while building needs `sharp` on Linux and `sips` on a Mac, so the JPEGs are checked in like the 112 and
  360 px ones: 1.1 MB for 13 at quality 88, against 6.5 MB of PNGs, with no difference seen in the strip at 3x. The
  360 px JPEGs (0.7 MB) are visibly softer there. SVG art still needs a raster copy: ImageIO does not draw it.
- **The phone's rows on the web show paintings, never emblems.** The faction glyph appears on the phone only in the race
  pill at the top; crests and seals are for desktop and celebration plates. Check the web row before adding an emblem.
- **A portrait column costs the name its width at 320 pt.** The race row keeps a readable name only because the rank left
  its own column for the line under the name ("2nd · War").
- **An unmet empire's people must not reach the page.** The session sends no `faction` for one (`RaceTeam::face` is
  none), so no view can show its face by mistake; `client_diplomacy.rs` checks it.
- **Size a painting's strip from the painting's width, and look at every people at every size.** A strip whose height
  followed the screen's height showed a different share of the painting on each phone: at 320 and 375x667 it lost the
  mouth and chin of Russia's woman, and 430 was worse than 390. The heads start about 2% down and the lowest chin is
  about 45% down, so the strip is the painting's top half, with a fade that starts no higher than 45%. The web's
  `center 18%` strip cuts the taller head in most of the 13 paintings at 160 pt; its setup card still has that crop.
- **A small harness app shows a native page in minutes.** The Swift package's sources, a short `main.swift` and the
  simulator build of `liblegatum_native.a` compile with one `swiftc` call; a fixture save opened through
  `NativeGame.launch { $0.openFile(data) }` gives real rivals. Wait for the title's save check first: `launch` ignores
  a call while it runs.
