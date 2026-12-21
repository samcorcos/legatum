# The iPhone app's games were never uploaded: the engine named them `native-` (2026-12-21)

Native game uploads and live game feedback (`crates/native/src/feedback.rs`, `NativeUploads.swift`,
`LiveFeedback.swift`).

- **Since the app ran the engine as native code, none of its games reached the team, on either screens.** The
  engine's `history::game_id()` named non-browser games `native-<nanos>-<pid>-<n>`; the upload server accepts only
  `web-<13-digit ms>-<16 hex>-<16 hex>` (`infra/games` `GAME_ID_RE`), and the web's `uploadGameHistory` quietly drops
  any id not starting `web-` as done. So the classic screens in the iPhone app, which call the native engine
  through the bridge, stopped uploading too. Native builds now name games in the browser's form (random from
  `getrandom`). Changing the server instead would have touched `infra/` (a governance path).
- **The native app needs the games server's address at run time.** The web build bakes `VITE_LEGATUM_GAMES_URL`
  into its JavaScript; the app now also gets `public/app-config.json` from `tools/release/app-dist.sh` (same
  `LEGATUM_GAMES_URL`, no workflow change). Uploads send `Origin: capacitor://localhost`: the server refuses
  requests whose origin it does not list, and URLSession sends none by itself.
- **Gzip in Rust, not Swift.** iOS 15 has no gzip writer (the Compression framework writes raw deflate, without
  the header and CRC the server's `DecompressionStream('gzip')` needs); `flate2` was already in the build. The
  engine writes the file whole and renames it in place; the app moves a file aside while sending, so a newer
  checkpoint written meanwhile is never the one deleted.
- **A continued game uploads only if its save still has its archive.** A save's archive is dropped on load when
  the rules fingerprint differs (any engine change), so after an app update an older game has no record to send
  until a new game starts. Same as the web.
- **Speech:** `SFSpeechRecognizer` gives partial results and a final one only when the request ends, so a line is
  ended after 1.6 s with no new words (`endAudio`), and a new request starts at once with the microphone still
  running. A recognition that ends after a long silence is not counted as a failure; five immediate failures in a
  row stop it with a plain reason in the menu.
