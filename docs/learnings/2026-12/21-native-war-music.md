## 2026-12-21: Native war music: the choice in Rust, and what a recorded game does to it

- `crates/client/src/music.rs` is a port of the choice in `app/src/feel/sound.ts`; `NativeSound.swift` only plays the
  file it is told. The app brings the random number, so the Rust stays deterministic and `app/src/music.wasm.test.ts`
  can drive the real web player (faked audio, `Math.random` fixed) and the Rust with the same 1,500 steps and compare
  the one track left playing after each.
- War and Peace rarely flip in real games. Eight recorded human games (`tools/sim/fixtures/human-games/`), replayed on
  this engine with Hard in the other seats, change mood once or twice in up to 100 turns; the shortest Peace was two
  turns (Egypt, turns 192 to 194). So the web's rule needs no delay of its own. What can pile up is fast End turns,
  where a flip arrives inside the 3 s crossfade: the native player lets the crossing finish, then takes only the last
  choice.
- `AVAudioPlayer` starts again at 0 when it is made anew, so the native player keeps each track's place itself; the web
  gets that from its media elements. Without it, every return to Peace would restart the opening track.
- `scripts/build-web.sh` copies `app/public/audio` whole, so a file missing from the app means a file missing from the
  repository: the Rust test checks every file the choice can name. On the phone, manifest entries without a file are
  dropped before the choice, so a missing track is skipped, never silence.
- `swiftc -typecheck` passes code that does not compile (a closure in `init` that captured `self` too early); `swiftc
  -emit-sil -wmo -o /dev/null` with the same arguments catches it.
- Three audio session traps, found by reading, none seen on a phone. `setActive(false)` stops every player in the app, so
  live game feedback ending would have cut the music; it now sets the category back to `.ambient` instead (which also
  makes the silent switch count again). During a call the app can still be on screen, so a pause at its start is not
  enough: a timer or a new War could start a track over the call until an `interrupted` flag held it. And iOS 15 reports
  an interruption with the reason `appWasSuspended` after the app is back, with no end to follow: ignore it.
- Nobody has listened to it. Checked: the sequence of tracks over recorded games. Playback (fades, places, interruptions)
  has not been checked in a simulator or on a phone.
