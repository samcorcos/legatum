# Bringing the iPhone web view's saves across when the web view goes

Date: 2026-12-22
Issue: #2611.

- **Only a page at the same address can read them.** The old screens' autosaves live in WebKit's own storage (IndexedDB
  `legatum-autosave-v1`, localStorage `legatum.autosave.v1`) for the origin `capacitor://localhost`, Capacitor's
  address for the app's files. Native code cannot read those files (an undocumented WebKit format). Without Capacitor's
  view controller, a plain `WKWebView` on the default data store with a `WKURLSchemeHandler` for `capacitor` that
  serves a short page at `capacitor://localhost/` gets the same origin, so its script sees the same databases. Check
  `WKWebsiteDataStore.default().fetchDataRecords` first: a phone that never ran the web view has none, and needs no web
  view at all.
- **An import is not an autosave.** The native store's `keep` treats the save just written as the newest game and drops
  its game's later turns (a step back). Fed old saves, it would push a newer native game out (only two games are kept)
  and, for a game mirrored before and played on natively since, delete the turns played here. The import
  (`saves::import`) ranks games by when they were saved and skips a game the store holds at a later turn; it must get a
  game's turns oldest first.
- **Older turns are gzipped.** The web store keeps only the newest 2 turns as text; older ones are `gz` ArrayBuffers,
  which `postMessage` to native cannot carry. Unpack them in the page (`DecompressionStream`) before posting.
- Not verified on a phone yet: whether Lockdown Mode leaves IndexedDB on in an app's web view. If not, the import
  finds no database, says so, and tries again on later launches (10 at most).
