# Native lenses, the world map and city alarms (2026-12-21)

The native phone screens' map tools (`plans/native-client.md`, Phase 2b, "map lenses, the world map and city alarms").

- **What the web phone actually has.** The Lens offers Default and Settle, plus the Yields overlay (`map/lenses.ts`,
  `overlays.ts`); there is no appeal, loyalty or other lens. The minimap is the world map sheet
  (`mobile/shell/MapTools.tsx`, drawn by `map/minimapView.ts`). The map's "alerts" are the city alarms
  (`siege.ts` `citiesUnderAttack`: a ring on the minimap, red for under attack, amber dashed for an army closing), a
  teammate's ping (only with a human teammate) and the battle cues after a turn. Porting "what the shell has" means
  those, not a new alert system.
- **A translucent hex outline must not overlap itself.** The Settle rim is drawn at up to 0.95 alpha; a polyline
  stroke with mitred joins overlaps at the corners and shows darker spots there. A canvas stroke of a closed hex path
  is exactly the band between two hexes whose edges are `width / 2` inside and outside, so the native draws it as six
  trapezoids (`overlay.rs` `hex_outline`, corner offset `width / 2 / cos 30°`).
- **The Settle sites are cached per view, founder, lens and the other founders' destinations.** The session asks for
  the marks after every request; scoring the whole map each time would cost a tap tens of milliseconds late in a game.
  The key uses the address of the view's shared units list (a new view always brings a new one) with the turn.
- **The minimap is a CPU image, not a GPU layer.** It is small (a phone's width), drawn only while its sheet is open,
  and the web's drawing is canvas paths (hexes, arcs, dashed rects), which tiny-skia matches closely. The base
  (terrain, fog, borders) is kept while the view and size hold; the marks are drawn over a copy each time, so a drag
  only redraws a few dozen marks.
- **Golden for a CPU image.** `crates/render/tests/minimap.rs` compares the image block by block with the web's
  drawing of the same view (`tools/render-golden/web-minimap.cjs`, the page built from `minimap/main.ts`); the Rust
  test writes the view as JSON for the page, so the fixture holds only the case and its blocks. No GPU is needed.

## Round 2 (2026-12-22)

- **Text with a middle baseline sits lower natively than in Chromium.** For Libre Franklin 700, `Baseline::Middle`
  worked out from the face's ascent and descent (ab_glyph's hhea numbers) lands a sixteenth of an em below Chromium's
  `textBaseline = 'middle'`. That is 1.5 device px at 12 px and dpr 2, which pushed the badge cases' worst block to 40.
  The Settle badges shift their text up by `px / 16`. Measure the offset against the web before adding text elsewhere
  in a golden-tested mark.
- **Screen-space marks in the world-space overlay.** The Settle badges are sprite quads built with the overlay, which
  rebuilds only when the marks or the zoom change. So they keep the web's placement relative to their hexes and to each
  other, but not its clamping to the screen's edges, the HUD or the tokens, which change with every pan.
- **Draw alarm rings last on the minimap, and nest them.** The goal cities' gilt ring was drawn after the cities and hid an attacked
  Colonia's red ring. Alarm rings now come after the goal rings and scouts, on both the web and native maps, with a dark
  keyline so they read without their hue. Last at the same radius then hid the gilt ring and a capital's frame, so round
  either the alarm ring is wider (radius 11.6 against 8.1) and both show (#2426).
