## 2026-12-08: happy-dom has an OffscreenCanvas whose getContext returns null

- The app's unit tests now run on one fake DOM, happy-dom; jsdom was removed as a second, duplicate test dependency.
- `map/noise.ts::makeCanvas` prefers `OffscreenCanvas` when it exists. jsdom has no `OffscreenCanvas`, so map code fell back to `<canvas>` elements, which a test can mock through `HTMLCanvasElement.prototype.getContext`. happy-dom defines `OffscreenCanvas`, but its `getContext('2d')` returns null, so terrain drawing crashes with "Cannot read properties of null (reading 'setTransform')".
- A test that draws the map must hide it first: `vi.stubGlobal('OffscreenCanvas', undefined)` and restore the original afterwards (see `map/spriteIdleVisibility.test.ts`).
