## 2026-12-24: Picture tour: `map: true` waits too long for anything that leaves by itself (issue 2885)

- **`map: true` waits 15 seconds after the page has opened.** The Undo notice leaves after 6, so its picture would have shown
  no notice, and the page would still have passed: `shown` reads the session, which keeps the notice. For such a page, call
  `Paintings.arrive` before the step that brings the thing up (`undo` in `mobile/ios/screens/TopBarPages.swift`).
- **Stopping the map does not stop the turn's news.** The cards held back for the fights appear when the app thinks the fights
  are over, map stopped or not, and cover the picture. `FightStop` puts them away, and `shown` checks that none is up.
