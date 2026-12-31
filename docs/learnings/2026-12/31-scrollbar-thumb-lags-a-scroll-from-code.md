## 2026-12-31: a press right after code scrolls can miss the scrollbar thumb

- **Symptom (#4701):** the nightly `sidebar rival 1000x600` test dragged the sidebar's scrollbar and the panel did not move. The issue records 15 failures in 30 runs on master.
- **What was measured:** the test set `scrollTop = 0`, then pressed where the thumb should be. In 30 recorded runs, the 6 failures pressed 5 to 10 ms after the reset's `scroll` event, and the 24 passes 17 ms or more after it. `scrollTop` already read 0 in both, so polling it does not help.
- **Likely cause:** Chromium still had the thumb at the bottom, so the press hit the track above it. With the position set to 8 instead of 0 and an immediate press, the panel went to 0 in 19 of 20 tries, as a page up does. After two animation frames and 50 ms more, the same drag worked 20 of 20.
- **Players:** only the scripted steps reproduced this. The app also scrolls this panel from code (coalition details, the advisor), so a press straight after that could miss too; nobody has reproduced it that way.
- **Fix:** the test starts the drag where the mouse wheel left the thumb. It drags up and back down, because a press on the track also scrolls up but does not come back with the pointer.
