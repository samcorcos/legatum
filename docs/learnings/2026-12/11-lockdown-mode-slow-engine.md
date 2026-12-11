# Excluding the app from Lockdown Mode still runs the game slowly

On an iPhone with Lockdown Mode on, excluding the app (Settings > Privacy & Security > Lockdown Mode > Configure Web Browsing) brings `WebAssembly` back, but the game then took a long time to start and about 30 seconds per turn. With Lockdown Mode fully off, the same build ran at normal speed. Lockdown Mode also turns off the JavaScript and WebAssembly compilers, and the exclusion did not bring them back on that device.

- No web API reports Lockdown Mode, so the title screen times a short integer loop (`app/src/platform/slowEngine.ts`): compiled code runs it in a few milliseconds, an interpreter in a hundred or more. Over 40 ms, the title shows a notice with the setting to change. It runs 600 ms after the first paint so it never delays the screen.
- The crash card for a missing `WebAssembly` now says to turn Lockdown Mode off rather than to exclude the app.
- Separately, WebKit has no canvas `filter`, so the map's JS blur fallback dominated the first frame (about 2.6 s on an iPhone simulator vs 0.1 s with the GPU filter). The fallback now blurs a downscaled copy for radius 4 and up and uses sliding-sum box kernels (`boxBlurRGBA`, tested against the old kernel in `app/src/map/boxBlur.test.ts`). With 4x CPU throttling the start went from 26-34 s to about 14 s and the longest frame from about 11 s to 4 s.
- An app shell can override Lockdown Mode for its own web view with `WKWebpagePreferences.isLockdownModeEnabled` (iOS 16+), which Apple documents for per-site or similar user settings.
