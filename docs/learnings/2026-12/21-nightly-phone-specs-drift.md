## 2026-12-21: phone specs that drifted from the app while the nightly suite was red (#2462)

Ten phone tests failed in the nightly run. None was a player bug; each spec had gone stale in a way worth knowing:

- **Measured during an entrance animation.** A phone notice rises 12 px over 160 ms (`m-rise`), so its first frames overlap the Next plaque by 4 px, and it rests 8 px clear. `toBeVisible` passes on the first frame. Wait for the element's own `getAnimations()` to finish before comparing boxes. It passed here and failed on the slower hosted runner.
- **A new tip outranks a lesson.** Fixtures with idle Gold now bring up "Spend your Gold", and strategy tips go before discovery lessons. A spec about one lesson must remove what triggers the tips (here, set the fixture's Gold to 0).
- **The phone's one bottom surface.** A selected unit's tray hides the map tools and the Settle key. Put the unit away before looking for either.
- **The people picker is a roster grid** (`setup-hero`, then `roster-tile`), not a "Change" button with tabs.

Pull requests run only four smoke specs, so a change to a phone surface needs its own `e2e/phone-*.spec.ts` run by hand.
