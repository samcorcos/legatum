## 2026-11-28: Film completion owns its pending playback promises

- A rejected `video.play()` can arrive after Skip, media error or unmount. Retrying unconditionally can start a detached film after the player has returned to the card. The shared Cinematic now cancels late retries, pauses on exit and calls completion only once.
- Parent callback identity changes must not restart playback. Keep the latest callbacks in refs while the playback effect follows the source; preserve keyboard focus on Skip for Tab instead of treating navigation as a skip action.
- Integrating the observer-mode GameOver changes is necessary: a watched AI winning is not a personal victory or defeat. Observer results bypass those films and retain the neutral result actions.
- Focused tests exercise audible-autoplay rejection, silent retry, double failure, late rejection after skip/unmount, repeated completion events, callback rerenders, focus, reduced motion, Map animations and observer results. Actual browser playback also needs the shipping build headers and a WASM artifact matching the fixture rules.
- The real-phone tour exposed the introduction's existing height-based portrait/title sizes overflowing at 390px wide. A narrow-width header rule now keeps both the people name and story inside the viewport, and the tour asserts their horizontal fit.
