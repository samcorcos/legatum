## 2026-12-31: a scrollbar thumb stays in its old place for about a frame after code scrolls

- **Symptom (#4701):** the nightly `sidebar rival 1000x600` test dragged the sidebar's scrollbar and the panel did not move, in 15 of 30 runs on master.
- **Cause:** the test set `scrollTop = 0` and pressed where the thumb should then be. In 30 recorded runs, the 6 failures pressed 5 to 10 ms after the reset's `scroll` event and the 24 passes 17 ms or more after it. Chromium still had the thumb at the bottom, so the press hit the empty track above it. `scrollTop` already reads 0 by then, so polling it does not help.
- **Proof:** with the position set to 8 instead of 0 and an immediate press, the panel went to 0 in 19 of 20 tries: a page up. After two drawn frames the same drag worked 20 of 20.
- **Not a player's problem:** the app does scroll this panel from code at times (opening the coalition details, or the advisor showing a control), but the player would have to reach the thumb and press it within about a frame of that.
- **Fix:** the test drags the thumb up from where the mouse wheel left it, with no reset from code in between.
