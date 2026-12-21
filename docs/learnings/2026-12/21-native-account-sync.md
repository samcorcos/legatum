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
- **The iOS Keychain outlives the app.** Deleting the app leaves the session token, so a reinstall would come up signed
  in. The app keeps a mark in UserDefaults (which goes with the app) and clears the Keychain when it is missing. Neither
  can be read before the phone's first unlock, when iOS may already start the app: check `isProtectedDataAvailable`
  first, or the missing mark deletes a good session.
- **Swift: `URLSession` follows redirects with the headers it was given.** A request carrying a bearer token refuses
  them in the delegate. A size limit on an answer belongs in `didReceive data`, which sees the bytes unpacked: the
  `Content-Length` of a gzip answer says nothing about what it unpacks to.
