# The peoples' paintings on the native pages (2026-12-21)

- **Native art comes from the repository, not the web build's output.** The build's WebP copies of the same paintings are
  5 MB smaller, but their names carry a hash and an app built without the web build (the simulator screenshots) has
  none. The app's size is no constraint, so it carries the 512 px PNGs. SVG art still needs a raster copy: ImageIO
  does not draw it.
- **The phone's rows on the web show paintings, never emblems.** The faction glyph appears on the phone only in the race
  pill at the top; crests and seals are for desktop and celebration plates. Check the web row before adding an emblem.
- **A portrait column costs the name its width at 320 pt.** The race row keeps a readable name only because the rank left
  its own column for the line under the name ("2nd · War").
- **An unmet empire's people must not reach the page.** The session sends no `faction` for one (`RaceTeam::face` is
  none), so no view can show its face by mistake; `client_diplomacy.rs` checks it.
- **Look at every people in a crop, not one.** The web's `center 18%` strip cuts the taller head in most of the 13
  paintings at 160 pt (Rome's man lost everything above the eyes). Cut 8% down, both heads are whole in all of them.
  The web's setup card still has the 18% crop.
- **A small harness app shows a native page in minutes.** The Swift package's sources, a short `main.swift` and the
  simulator build of `liblegatum_native.a` compile with one `swiftc` call; a fixture save opened through
  `NativeGame.launch { $0.openFile(data) }` gives real rivals. Wait for the title's save check first: `launch` ignores
  a call while it runs.
