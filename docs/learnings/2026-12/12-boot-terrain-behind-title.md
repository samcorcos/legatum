# Title no longer waits for the terrain art (2026-12-12)

- Boot used to mount React only after `loadTerrainSprites()` and the WASM engine. On a phone at 9 Mbps that held the title for ~17 s, with ~6 MB of ground, improvement and rock PNGs in the critical path.
- Now the title mounts after the engine alone. `terrainSpritesReady()` (memoized) loads the art behind it, and every lazy screen that paints terrain (Lobby, Join, Online lobby, Game) awaits it with its chunk import, so no screen draws bare ground.
- Once the title shows, the Lobby chunk and the setup portraits (`warmSetupArt`) are warmed, so the next screen opens with its art.
- The seven big painted terrain PNGs ship as WebP copies (quality 88, ~1/12 the bytes, mean pixel difference 0.03 on the map at 390x844 and 1000x600). The PNGs stay the editable masters; `tools/art/web_copies.py` rewrites the copies after a repaint.
- Measured (iPhone 13 emulation, 9 Mbps / 60 ms, local no-opt WASM): title visible 17.1 s -> 12.5 s; the rest is the WASM download.
