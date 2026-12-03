## 2026-12-02: The 3D map is removed; the 2D map is the only map

- The opt-in real-time 3D map (`app/src/map3d/`, three.js, the M key and the minimap's 3D / 2D switch) is gone, with its assets (`app/public/models/`, `app/public/textures/map3d/`), the 3D unit model kit (`tools/art/anim3d/`, its archived sources dropped from `tools/art/sources-manifest.json`), the hosted CSP's `blob:` allowance that only GLTFLoader needed, and the SwiftShader flags in the hosted Playwright config. The 2D map is the direction; keeping a second renderer at parity cost every map change twice.
- Shared map code lost its 3D-only hooks: `drawLens` and `drawYieldIcons` no longer take a projection (`at`, `hexPx`), and `map/camera.ts` no longer hands the camera centre between two maps (`takeMapHandoff`).
- The `docs/learnings/2026-11/*map3d*` and `*3d-unit*` entries describe code that no longer exists; read them as history. Git history keeps the removed code if it is ever needed.
- `perfTelemetry`'s `renderer` field stays (always `2d`) so older and newer uploaded summaries share one shape.
