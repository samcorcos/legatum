# Phone city leftovers: three traps

**Date:** 2026-12-17

Found while replacing the phone shell's Full city sheet and rival city sheet (issue 2138).

- **A save's standing refusal pops up on any queue edit.** In the turn-203 save Thun's queue holds a Castle the core refuses ("Thun can't build Castle: build Upgrade Walls instead."). Any production edit re-submits that queue, and the game's error toast appeared over whatever tray was up, covering its back button and head (#2131). On a phone the toast now stands above the bottom surface (`--m-surface`) with a 44 px ×. An e2e that edits a queue should use a city whose orders stand, or tap only after checking the control is uncovered.
- **`original_capital` and other false flags are missing from the view, not `false`.** The core skips serialising them when false, so a probe of `city.original_capital` reads `undefined`. Treat absence as false, and doctor a view (`useGame.setState({ views })`) when a save lacks the state an e2e needs (no captured city in any checked-in late save).
- **The production queue in the view has no head.** `detail.production_queue` lists what follows `detail.producing`; `orders.ts::productionQueue` puts the head back in front. A fixture that copies the head into `production_queue` counts it twice.
- **Offering an upgrade with its building changes what "unavailable" means.** Once `upgradeChain` lets a Mill be queued with its Granary, a test that expected a locked upgrade to be unqueueable fails; the rule moved, not the test's subject. Both the desktop panel and the phone card now read the chain from `ui/productionChoices.ts`.
