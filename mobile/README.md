# The iPhone app shell

The game is a web app. This folder wraps the web build (`app/dist`) in a native iPhone app with
[Capacitor](https://capacitorjs.com), so it can be installed from TestFlight and reach what a browser on an iPhone
cannot (haptics, through `@capacitor/haptics`; see `app/src/feel/haptics.ts`). It holds no game code: the same
files the website serves are copied into the app when it is built, so an installed app shows a change only after
a new build. The app also carries every cinematic, which the website streams, so a whole game plays with no
connection (`tools/release/bundle-films.mjs`; without that step the app shows each film's card instead).

- `capacitor.config.json`: the app's name, and where the web build is.
- `ios/`: the Xcode project, made once by `npx cap add ios` (Capacitor 8, Swift packages, no CocoaPods). The app
  icon comes from `tools/design/app-icon/build.mjs`; the launch image is the page's own boot colour (`#e6dcc4`).
- `scripts/add-licenses.mjs`: adds Capacitor's licence notices to the build's `THIRD_PARTY_LICENSES.txt`.

Test builds are cut on GitHub, not here, by the **iPhone test build** workflow
(`.github/workflows/ios-testflight.yml`): on a merge that changes this folder or `app/src/mobile/`, nightly when
the game changed, or by hand from `master`. Setup and steps are in `docs/ops/releasing.md`.

## Run it on a Mac

Needs Xcode and Node (the version in `.nvmrc`).

```sh
scripts/build-web.sh                 # from the repository root: builds app/dist
node tools/release/bundle-films.mjs app/dist   # packs the cinematics (about 270 MB), so the app plays offline
cd mobile && npm ci && node scripts/add-licenses.mjs && npx cap sync ios
npx cap open ios                     # then Run in Xcode, on a simulator or a phone
```

`npx cap sync ios` copies `app/dist` into the app and rewrites `ios/App/CapApp-SPM/Package.swift` from the
installed plugins. After changing a Capacitor version here, run it and commit that file.
