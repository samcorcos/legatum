## 2026-12-25: The first ceremony screens stall for up to half a second, in 2D and 3D alike

- **Cause:** Chrome builds a shader program the first time the page uses an effect (glow, blur, mask, clip), and the frame waits for it. The first large moment card, the first world wonder card and first contact each bring new ones.
- **Why it comes and goes:** macOS keeps the finished programs for each app. The first time costs 100 to 270 ms, later times 1 to 2 ms. A new browser profile still gets the stored ones, so nearly every test run looks clean.
- **To repeat it,** start Chromium with `DIRHELPER_USER_DIR_SUFFIX` set to a name not used before. macOS then has no stored programs for it.
- When timing a turn, say whether the store was new, and count frames under a ceremony screen apart from the map's.
- Not cured. Drawing a sample of the effects behind the loading screen might help, at the price of a longer first load.
