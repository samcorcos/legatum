# Synced games on the native screens: keep the sent bytes, not a hash of them (2026-12-21, #2370)

Signing in and cloud saves for the iPhone app's own screens (`crates/native/src/cloud.rs`, `NativeAccount.swift`).

- **The accounts server recognises an upload sent twice, so a lost answer needs no special protocol.** `PUT
  /v1/saves/<id>` answers 200 with the revision it already gave when the same text comes with the base it was first sent
  with. The phone writes each upload to a file before sending and sends that file again until it is answered, then sends
  the newest turn. The web cannot (its older turns may be gone from the browser), so it keeps the sent turn's SHA-256
  and sends `X-Save-Predecessor-Hash`; the phone never needs that header.
- **Say how a game came to be once, at its first save.** The web claims a new game for the account only when it is
  created. The native session keeps saying "new" unless that is taken away after the first save, and then signing in
  mid-game would claim a game the player never chose to sync.
- **Going back a turn must be remembered for the game's account, signed in or not.** The server refuses a lower turn
  sent without `X-Save-Rewind` as `stale`, which looks the same as "another device is ahead". The phone dropped the mark
  while signed out, took the refusal as settled, said "Synced" and offered the abandoned later turn. The mark is now
  written whoever is signed in, and a refused upload is never settled. Comparing the save times instead does not work:
  another device can save later than this phone's own unsent turn, and the two clocks need not agree.
- **A 401 never proves that an account was deleted.** After Delete account with no answer, the next 401 usually means the
  delete worked, but the session may only have expired (90 days) or been ended elsewhere, and the account still be there.
  The phone read it as deleted and threw away turns it had not sent. It now signs out, says the account "may already be
  deleted" and keeps what is unsent. Only a 200 to the delete, or the same address signing in to a new account id,
  clears it; any answer from 200 to 499 but 401 shows the session works, so the delete did not. A delete that never left
  the phone is not remembered: `URLSessionTaskMetrics` with no `requestStartDate` on any try. The error code alone does
  not say so, since `URLSession` may resend a `DELETE` by itself and report only the last try.
- **A game deleted on another device comes back if this phone uploads it again.** The server inserts any upload whose
  game it does not have, whatever base revision it names. So the phone reads the list before every upload, and a game
  the server had that is missing from a list of fewer than 10 is no longer sent (10 is the server's limit: from a full
  list it may only have been pushed out). A delete that lands between that list and the upload can still be undone; only
  the server can close that (#2441). Update 2026-12-22 (#2441): the accounts Worker now refuses, for 90 days, an upload that names a base revision for a game the player deleted (`22-cloud-save-delete-marker.md`). The live server does this only once the maintainer deploys it.
- **An upload that names no revision can replace another device's copy**, because the server then goes by the time of
  the save. So a game that is in the list, with turns here but no revision known here, is held as a conflict instead of
  sent, unless the list shows this phone's own first upload (same turn, same time), whose answer was lost.
- **The autosaves keep two games, so a third one can delete turns that were never sent.** Reading the list before every
  upload made it likelier: with no connection, no upload file is written. The first fix copied such a game aside when
  the native screens played another, and missed the classic screens, whose autosaves go through `legatum_saves_keep`
  and never reach `cloud.rs`. So the rule is where games are dropped: `saves::keep` keeps the newest turn of every
  synced game named in `unsent.json`, which `cloud.rs` writes with its own list. It also has to be written in time: marking a
  turn waited behind the network queue, so with one request hanging, two new games could still drop the first. A turn
  is now marked under a lock, on the engine thread, right after it is kept.
- **A game removed from the account can be the only copy of turns the server refused.** Removing the synced copy, here
  or on another device, now leaves those turns on the phone, listed with a Sync button, and never sends them unasked.
- **"Continue" is the native title's only way back to a game.** Offering a newer synced game in its place hid the
  phone's own newest one when that was never synced or was refused. It is offered only if the Account page could open
  the phone's game again.
- **"Continue" must ask what only this phone has, not which game was played last.** Unsent turns of an older game were
  lost when another game was the newest here and a second device had played the older one on.
- **The iOS Keychain outlives the app.** Deleting the app leaves the session token, so a reinstall would come up signed
  in. The app keeps a mark in UserDefaults (which goes with the app) and clears the Keychain when it is missing. Neither
  can be read before the phone's first unlock, when iOS may already start the app: check `isProtectedDataAvailable`
  first, or the missing mark deletes a good session. A delete that fails takes the mark away, so the next launch tries
  again instead of reading a session the player signed out of.
- **A simulator app linked by hand with `swiftc` carries no entitlements, and the Keychain is expected to refuse it**
  (`errSecMissingEntitlement`, -34018). Then the server sees `verify-code` 200 followed at once by `sign-out`: the app got a session, could not keep
  it and ended it. That is what the first simulator try showed. The number was not logged then, so the cause is inferred
  from the code (nothing else sends that pair), not seen; `NativeAccount.swift` now logs it. Link such an app with
  `application-identifier` and `keychain-access-groups` in its `__TEXT,__entitlements` section, as Xcode's own simulator
  builds have, before blaming the code. With them, the same tour signed in, and
  stayed signed in after a relaunch (2026-12-22, run 50956767940).
- **SwiftUI: a `TextField` placeholder that looks like an email address is drawn as a blue link.** A string literal there
  is read as Markdown. Use `prompt: Text(verbatim:)`.
- **Swift: `URLSession` follows redirects with the headers it was given.** A request carrying a bearer token refuses
  them in the delegate. A size limit on an answer belongs in `didReceive data`, which sees the bytes unpacked: the
  `Content-Length` of a gzip answer says nothing about what it unpacks to.
