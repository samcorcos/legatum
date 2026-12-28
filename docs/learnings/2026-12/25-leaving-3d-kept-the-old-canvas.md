# Leaving 3D kept the old canvas for as long as the page was open

2026-12-25 (issue 2353). Every switch from 3D to 2D and back kept 90 to 150 MB more in the browser's graphics process, without end:
on turn 303 at 2880x1800, 1.90 GB became 3.17 GB after 12 rounds.

- **The device was destroyed, and that was not enough.** wgpu 31 (`backend/webgpu.rs`, `on_uncaptured_error`) forgets its error
  listener and leaves it to the browser's garbage collection. The listener holds the page's callback through the WASM table,
  the callback held the canvas, the canvas its context, the context the device, and the device the listener. A ring through
  the WASM table is never collected.
- **The cut is in `mapSurface.ts` (`tether`):** the renderer gets a callback that lets go of the page's own when the map is given up.
  The canvas also goes to 0x0 at once. After it: 2.04 GB after the first round and 2.01 after the thirtieth.
- Anything else handed to a wgpu callback in the browser is kept the same way. Hand it something that can be cut.
- **How to find one:** take a heap snapshot after five rounds and count `GPUDevice` and `GPUCanvasContext`. Then follow what holds them.
- The page's own process grows for about six rounds (420 to 530 MB) and then stays level for the next 24.
