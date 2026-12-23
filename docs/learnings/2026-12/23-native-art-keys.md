# The native pages' paintings: keys from Rust, one fixture checked from both sides (2026-12-23)

- `crates/native/src/art.rs` names the file of every build and technology painting. `native-art.json` holds the answers
  for all 13 peoples: the Rust test compares it with `art.rs`, `app/src/nativeArt.test.ts` with `unlockArt.ts` and
  `techCardUnlocks.ts`. After a change on either side, run
  `UPDATE_NATIVE_ART=1 cargo test -p legatum-native --lib art::`, then the web test.
- A painting the app doesn't copy leaves a blank disc on the phone and no error. The Rust test therefore also checks that
  `tools/release/app-dist.sh` copies each kind of file `art.rs` names.
- The units' `-card.png` cuts are 64 px, half of what a 40 pt picture needs on a 3x phone. `GamePicture` cuts the 256 px
  miniature to its top three quarters instead, which gives nearly the same crop.
- `JSONDecoder` with `convertFromSnakeCase` also converts a dictionary's keys. Technology ids have no underscore, so
  `tech_art` survives; a key with one would not.
