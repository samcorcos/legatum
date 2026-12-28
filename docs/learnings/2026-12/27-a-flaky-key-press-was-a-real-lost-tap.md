## 2026-12-27: two flaky 3D map tests: one was a lost key tap, one a GPU error nobody asked for

- The camera staying put after a test's 200 ms ArrowRight press (#3431) was the lost key tap in `27-short-key-press-between-frames.md`, not test timing: the CI trace's screencast shows no frame painted for about 1.8 s around the press. All three failed master runs predate the fix (#3401), so the hosted test keeps its plain `press`: holding the key until the camera moves would hide the same bug.
- To tell "no frame" from "input ignored": read the screencast frames in the failed run's `trace.zip`, or replace `window.requestAnimationFrame` with a queue across the press.
- Chrome may hold a WebGPU uncaptured error until something is submitted, and a still, dry 3D view submits nothing (#3420). A test that injects such errors calls `device.queue.submit([])` after them.
