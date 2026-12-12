# Phone title: what made it read as a web page, and native haptics without a package (2026-12-11)

- The phone title read as a web page because of its print styling, not its art: a double frame stopping short of the
  glass, a paper card over the painting's horizon, tracked capitals as labels, a disabled Continue on first launch and
  a two-line build string over the painting. Removing them and putting the menu at the foot did more than any motion.
- A pointer parallax does nothing on a phone, and a 90 s Ken Burns zoom is too slow to notice. A slow pan along the
  16:9 panorama (the image at full height, `aspect-ratio: 16 / 9`, a `translate3d` between two `calc()` offsets in
  `svh`) is visible and stays on the compositor. Splitting one painting into sky and land layers to fake depth ghosts
  the clouds near the seam, so it was not used.
- The Capacitor shell injects `window.Capacitor` with `nativePromise(plugin, method, options)`. Calling
  `nativePromise('Haptics', 'impact', { style: 'MEDIUM' })` reaches the shell's `@capacitor/haptics` without adding
  `@capacitor/core` to the web build. A selection tick (`selectionStart`, `selectionChanged`, `selectionEnd`) was too faint to
  notice on a tap, so a tap plays a light impact on iOS instead.
- `feel.*` plays a sound with every haptic. Menu taps use `touchHaptic` (haptic only), because routine click sounds
  were unwelcome.
- In this cloud container Playwright's `recordVideo` writes nothing (browser build mismatch). A CDP
  `Page.startScreencast` capture, with frames joined by ffmpeg using their timestamps, records the motion instead.
