# Mobile is removed: Legatum is for desktop web and the desktop app (2026-12-29)

**Decision:** The native iPhone app and the phone web layout are deleted (issue 4149). The game is for desktop web and the
desktop app. A window under 700 px wide, or a touch screen 480 px tall or less, says the game needs a bigger
screen. Touch on tablets and touchscreen laptops stays.

**Why:** The maintainer decided that mobile is a distraction now: almost nobody plays that way, and a lot of time went into it.
Every screen was built, reviewed and tested two or three times. We don't keep code we aren't using.

This is not a decision never to make an iPhone game. No phone work is done until the maintainer asks for it.

**Getting it back:** the tag `mobile-final` is the last commit with everything. As a starting point:
`git checkout mobile-final -- mobile crates/native app/src/mobile`. The shared code (`crates/client`, `crates/render`,
`crates/wasm`, the web UI) will have moved on by then, so expect to fit the two together.

**Supersedes:**

- `15-iphone-test-builds-from-github.md`
- `15-phone-city-production.md`
- `15-phone-native-zero-base.md`
- `15-phone-ui-mobile-native.md`
- `16-iphone-test-builds-cut-automatically.md`
- `16-phone-density-and-phone-review.md`
- `17-every-phone-gets-the-shell.md`
- `18-phone-setup-scrolls-with-roster.md`
- `19-iphone-app-plays-offline.md`
- `20-iphone-native-engine.md`
- `20-native-apps-allowed.md`, for the iPhone app
- `20-native-client-plan.md`; the Rust map on the web goes on in `plans/map-surface.md`
- `21-app-autosave-store.md`
- `21-native-2a-turn-loop.md`
- `21-native-game-ids.md`
- `21-native-simplicity-mobile-first.md`; its point that the normal game UI is too complex, and that one call to action always in
  the same place is better, still holds for the desktop
- `23-one-iphone-release.md`
- `27-web-first-defer-native-iphone.md`

`19-desktop-app-returns.md` stands.
