# WebKit's missing canvas filter made the first map frame slow

WebKit has no canvas `filter`, so the map's JS blur fallback (`blurCanvas` in `app/src/map/noise.ts`) ran about ten full-resolution box blurs while building the terrain cache. In the iOS simulator that build took about 2.6 s, against 0.1 s with the GPU filter in Chrome; the engine itself took under 0.1 s.

- Blurs of radius 4 and up now run on a copy scaled down by half the radius (at most 4x) and are drawn back smoothed. The box kernels use per-channel sliding sums and a running sum over whole rows (`boxBlurRGBA`, tested against the old kernel in `app/src/map/boxBlur.test.ts`, difference at most 1 per channel).
- Cloud Chromium at 390x844, 4x CPU throttle, `?blur=js`: start to turn 1 went from 26-34 s to about 14 s; the longest frame from 10.5-12.8 s to about 4 s. JS and GPU paths render the same map (mean pixel difference 0.9-2.7 of 255).
- The JS path still skips the soft fog edge and the border blur (gated on `canvasFilterSupported` in `terrain.ts`); now that the JS blur is cheap they could be enabled there too.
