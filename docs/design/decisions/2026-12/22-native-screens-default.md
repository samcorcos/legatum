# The iPhone app plays only on its native screens

Date: 2026-12-22 (the Phase 2b exit in `plans/native-client.md`; issue 2611, part of 2556)

**Decisions.**
1. The iPhone app opens straight into its SwiftUI screens around the Rust map. It no longer loads the web build to
   play: the Capacitor web view, the iOS Settings test switch ("New game screens (test)"), the "Classic screens"
   rows on the title and in the game menu, and the web view's engine bridge are gone.
2. The game menu's "Turn times" readout goes. It existed to compare the two clients while the native screens were
   behind the switch (UI review of PR 2335: a diagnostic may show without a toggle only while behind the test
   switch). On-device timing is measured in Instruments, or comes back as an explicit opt-in if it is needed.
3. The old screens' game comes across, unless two newer games are already in the app. On the first launch after the update, a hidden web view at the old screens' address
   (`capacitor://localhost`) reads their autosaves (IndexedDB `legatum-autosave-v1`, and the older localStorage
   slot) and brings each game's newest 3 turns into the native saves (`ClassicSavesImport.swift`,
   `legatum_saves_import`). An imported game ranks by when it was saved, so an old one never pushes out a newer
   native game, and a game the app already carries further (mirrored by the old autosave mirror, then played on
   here) is left alone. It runs once; a phone that never ran the old screens has no such storage and opens no web
   view; while it reads, the title's Continue waits. The old storage is kept as it is. The web build's autosave mirror
   (`app/src/platform/appSaves.ts`, PR 2334) is retired. Only saves come across: the old screens' advisor memory
   (which tips were seen) does not, so the native advisor starts fresh.
4. What the native screens still lack is said plainly where the player looks for it ("not in the app yet"), since
   there are no other screens to send them to. At the time of writing (Supply, Gold to a teammate and Age cards paid
   later landed in PRs 2566 and 2559): watching an online game as an observer, and hosting a saved game with other
   players (the website does it). A newer game with other players does not block Continue: Continue opens the newest
   game the app can play, and the title names the other game on a line of its own.
   The maintainer decided (2026-12-22) that both are built natively before this merges; two other lanes are doing
   them. This change keeps its "not in the app yet" wording until then, and whichever lands second removes it.
5. The app still carries the web build's files (`public/`: art, audio, films, the Guide's `phone.json`,
   `app-config.json`), which the native screens read. Dropping the web build's own code from the app (its scripts,
   styles and WebAssembly) and Capacitor itself needs the iPhone workflow changed, so it is a separate change for the
   maintainer.

**Why.** The decision of 2026-12-20 (`20-native-apps-allowed.md`): the app must play well for everyone, Lockdown
Mode included (no JIT, no WebAssembly), and at least as smoothly as the website. The web view could not; the native
screens can, and keeping both doubled every change and left players to find a hidden switch.

**How it is checked (maintainer, 2026-12-22).** TestFlight builds only come from `master`, so this merges once its
reviews pass; the maintainer then checks the TestFlight build (a fresh install, an update over a phone with an
old-screens autosave, Continue, New game, online, the Guide, music and films, and Lockdown Mode), and we revert or
fix forward if needed.
