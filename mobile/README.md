# The iPhone app shell

The game is a web app. This folder wraps the web build (`app/dist`) in a native iPhone app with
[Capacitor](https://capacitorjs.com), so it can be installed from TestFlight and reach what a browser on an iPhone
cannot (haptics, through `@capacitor/haptics`; see `app/src/feel/haptics.ts`). Today the same
files the website serves are copied into the app when it is built, so an installed app shows a change only after
a new build. The app also carries every cinematic, which the website streams, so a whole game plays with no
connection (`tools/release/bundle-films.mjs`; without that step the app shows each film's card instead).

- `capacitor.config.json`: the app's name, and where the web build is.
- `ios/`: the Xcode project, made once by `npx cap add ios` (Capacitor 8, Swift packages, no CocoaPods). The app
  icon comes from `tools/design/app-icon/build.mjs`; the launch image is the page's own boot colour (`#e6dcc4`).
- `scripts/add-licenses.mjs`: adds the native engine's Rust crates and Capacitor's licence notices to the build's `THIRD_PARTY_LICENSES.txt`.
- `ios/App/LegatumEngine/`: the game's engine as native code. The app does not run the engine as WebAssembly, which
  Lockdown Mode turns off in the app's web view (or runs with no compilers, at about 30 s a turn): it links the Rust
  crate `crates/native` (the same `legatum_wasm::Game` the website runs, behind a JSON request per call), and
  `EngineBridge.swift` answers the page's `prompt("legatum-engine:…")` calls with it, synchronously, so the web
  build's engine calls stay ordinary function calls (`app/src/platform/nativeEngine.ts`). The page knows it is there
  from `window.legatumNativeEngine`; the website and the desktop app never set it. A turn takes milliseconds this
  way, so the engine runs on the page's main thread (`docs/design/decisions/2026-12/20-iphone-native-engine.md`).
- `NativeMapViewController.swift`: the map drawn natively, by the Rust renderer (`crates/render`) into a Metal
  layer, from the game the engine holds: the first step of the native client (`plans/native-client.md`). For now a
  test screen: hold three fingers on the game to open it; it shows frames actually submitted per second, the longest
  gap between them and the renderer's time per frame, and hides the map if the game is closed.
  The land is painted with the web build's art (`public/terrain/`, which `tools/release/app-dist.sh` fills: city, improvement, landmark, ruin and resource art, the unit
  miniatures and roundels, every icon and the faction glyphs; the fonts the names and banners are lettered in are checked in at `public/terrain/fonts`) through `legatum_map_set_art`; without it the map falls back to flat colours.

Test builds are cut on GitHub, not here, by the **iPhone test build** workflow
(`.github/workflows/ios-testflight.yml`): on a merge that changes this folder or `app/src/mobile/`, nightly when
the game changed, or by hand from `master`. Setup and steps are in `docs/ops/releasing.md`.

## Run it on a Mac

Needs Xcode and Node (the version in `.nvmrc`).

```sh
scripts/build-web.sh                 # from the repository root: builds app/dist
node tools/release/bundle-films.mjs app/dist   # packs the cinematics (about 270 MB), so the app plays offline
tools/release/ios-engine.sh          # builds the native engine (needs Rust from rust-toolchain.toml)
cd mobile && npm ci && node scripts/add-licenses.mjs && npx cap sync ios
npx cap open ios                     # then Run in Xcode, on a simulator or a phone
```

`npx cap sync ios` copies `app/dist` into the app and rewrites `ios/App/CapApp-SPM/Package.swift` from the
installed plugins. After changing a Capacitor version here, run it and commit that file.
