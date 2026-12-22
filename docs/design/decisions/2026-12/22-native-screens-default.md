# The iPhone app plays only on its native screens

Date: 2026-12-22 (the Phase 2b exit in `plans/native-client.md`; issue 2611, part of 2556)

**Decisions.**
1. The iPhone app opens straight into its SwiftUI screens around the Rust map. It no longer loads the web build to
   play: the Capacitor web view, the iOS Settings test switch ("New game screens (test)"), the "Classic screens"
   rows on the title and in the game menu, and the web view's engine bridge are gone.
2. The game menu's "Turn times" readout goes. It existed to compare the two clients while the native screens were
   behind the switch (UI review of PR 2335: a diagnostic may show without a toggle only while behind the test
   switch). On-device timing is measured in Instruments, or comes back as an explicit opt-in if it is needed.
3. Nobody loses a game. On the first launch after the update, a hidden web view at the old screens' address
   (`capacitor://localhost`) reads their autosaves (IndexedDB `legatum-autosave-v1`, and the older localStorage
   slot) and brings each game's newest 3 turns into the native saves (`ClassicSavesImport.swift`,
   `legatum_saves_import`). An imported game ranks by when it was saved, so an old one never pushes out a newer
   native game, and a game the app already carries further (mirrored by the old autosave mirror, then played on
   here) is left alone. It runs once; a phone that never ran the old screens has no such storage and opens no web
   view. The old storage is kept as it is. The web build's autosave mirror (`app/src/platform/appSaves.ts`, PR 2334)
   is retired.
4. What the native screens still lack is said plainly where the player looks for it ("not in the app yet"), since
   there are no other screens to send them to. At the time of writing: Supply (PR 2566), Gold to a teammate and an
   Age card paid later or by Triumph (PR 2559), watching an online game as an observer, and hosting a saved game with
   other players (the website does it).
5. The app still carries the web build's files (`public/`: art, audio, films, the Guide's `phone.json`,
   `app-config.json`), which the native screens read. Dropping the web build's own code from the app (its scripts,
   styles and WebAssembly) and Capacitor itself needs the iPhone workflow changed, so it is a separate change for the
   maintainer.

**Why.** The decision of 2026-12-20 (`20-native-apps-allowed.md`): the app must play well for everyone, Lockdown
Mode included (no JIT, no WebAssembly), and at least as smoothly as the website. The web view could not; the native
screens can, and keeping both doubled every change and left players to find a hidden switch.

**Still to check.** The maintainer checks a TestFlight build before this merges: a fresh install, an update over a
phone with an old-screens autosave, Continue, New game, online, the Guide, music and films, and Lockdown Mode.
