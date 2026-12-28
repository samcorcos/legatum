# 2026-12-28: Auto-enable hardware Vulkan/WebGPU in Linux hosted-3D Playwright when `/dev/dri/renderD128` is present

## Finding

On headless Linux with a hardware DRM render node (`/dev/dri/renderD128`) and the hardware Vulkan ICD pinned (`VK_DRIVER_FILES`), plain headless Chromium already gets hardware WebGL2, but does **not** expose a hardware WebGPU adapter (`navigator.gpu.requestAdapter()` returns `null`) without explicit ANGLE/Vulkan + WebGPU launch flags. Meanwhile, `app/e2e-hosted/mapSurface.spec.ts`, `app/e2e-hosted/rustmap.spec.ts`, and `tools/perf/rustmap-frames.cjs` gated WebGPU launch flags strictly on macOS (`darwin` / `--use-angle=metal`).

**Important 2D canvas & screenshot-pixel caveat:** Passing `--use-gl=angle --use-angle=vulkan --enable-features=Vulkan` also changes 2D canvas and DOM font/surface rasterization pixels relative to default Chromium rendering. Pixel-sensitive 2D checks — `app/playwright.config.ts` (`app/e2e/contrast.spec.ts`, which measures exact screenshot pixel contrast against a 4.5 minimum and needs no WebGPU/WebGL), `tools/art/launch-chromium.mjs` (`distinctness.py --check`), and `tools/render-golden/web-*.cjs` — **must not** add hardware ANGLE/Vulkan flags, or they produce false contrast/distinctness failures and driver-dependent golden dumps.

## Fix

Added a shared detector (`app/e2e/chromiumGpu.ts`) and wired it into the 3D/WebGPU-hosted entry points only — `app/e2e-hosted/playwright.config.ts`, `app/e2e-hosted/mapSurface.spec.ts`, `app/e2e-hosted/rustmap.spec.ts`, and `tools/perf/rustmap-frames.cjs` (leaving `app/playwright.config.ts`, `tools/art/launch-chromium.mjs`, and `tools/render-golden/web-*.cjs` untouched):
- On Linux hosts where `/dev/dri/renderD128` is readable and writable (and `LEGATUM_SOFTWARE !== '1'`), Chromium launches with `--use-gl=angle --use-angle=vulkan --enable-features=Vulkan --enable-unsafe-webgpu --ignore-gpu-blocklist --disable-software-rasterizer`.
- `LEGATUM_SOFTWARE=1` consistently opts out across all configs and specs (taking precedence over `LEGATUM_WEBGPU=1`).
- On headless Linux CI runners without `/dev/dri/renderD128`, behavior is unchanged (zero CI impact).
- Verified on Linux with Intel UHD Graphics 770 (Mesa Vulkan 1.4): Playwright gets hardware WebGPU (`gen-12lp`) + WebGL2 (`ANGLE Vulkan`), renders 60 full 1440×900 shader frames in ~174 ms (~345 FPS), passes all 3D `mapSurface` tests, and keeps all 4 `app/e2e/contrast.spec.ts` checks passing.
