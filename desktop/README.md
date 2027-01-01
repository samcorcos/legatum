# The desktop app shell

The game is a web app. This folder wraps the web build (`app/dist`) in a desktop app for Windows, macOS and Linux
(Steam Deck) with [Electron](https://www.electronjs.org), so it can be downloaded from a store such as Steam and played
with no connection. Today it holds no game code of its own: the same files the website serves,
the 3D map included, with every cinematic packed in (`tools/release/app-dist.sh`), are copied into the app when it is built.

- `main.cjs`: the window, served from `legatum://app/` (one fixed origin, so saves in localStorage and IndexedDB stay
  put between launches). The page is sandboxed and context-isolated with no Node. It cannot navigate away or open
  windows, and web links open in the system browser. On macOS it has the standard app menu.
- `serve.cjs`: serves the build's files (content types, byte ranges for films and music, 404 for anything else).
- `graphics.cjs`: turns on 3D on Linux X11 desktops, where Chromium only offers it when the whole app draws with Vulkan.
  If the graphics process fails, or the window isn't up within 5 seconds of the page loading or 20 of the start, whichever comes first, the app starts
  again without Vulkan. If the whole app ends first, its next start goes without. That version of the app then stays in 2D on X11.
  Delete `no-vulkan` in its data folder (`~/.config/Legatum`) to try 3D again.
- `preload.cjs`: tells the page it runs in the desktop app (`window.legatumDesktop`, read by `app/src/platform/app.ts`),
  and nothing more.
- Electron bundles the same Chrome engine the game is tuned for, so the app plays like the website on every system.
  It has no speech service, so live voice feedback is not offered in it.

Packages are built and tested on GitHub by the **Desktop app** workflow (`.github/workflows/desktop.yml`) on a pull
request or merge that changes the shell, or by hand. It plays each packaged app offline (`e2e/offline.spec.ts`)
and keeps the Windows zip, macOS zip and Linux tar.gz/AppImage as artifacts for 14 days. They are unsigned and
not published anywhere yet: Steam, signing and store uploads are later steps (`docs/ops/releasing.md`).

## Run it from a checkout

Needs Node (the version in `.nvmrc`) and an app build:

```sh
tools/release/app-dist.sh            # from the repository root: app/dist with the 3D map and the films packed in
cd desktop && npm ci
npm start                            # the app, on app/dist
npm test                             # unit tests: serving files, and the start with 3D on X11
npm run e2e                          # the offline play test (on Linux without a display: xvfb-run -a npm run e2e)
npx electron-builder --dir           # an unpacked app in release/; LEGATUM_DESKTOP_EXECUTABLE=<its binary> npm run e2e tests it
```

The play test checks that every model of the 3D map is in the app, and that the game opens in 3D on a computer with a graphics chip
and in 2D on one without. On a Mac it fails unless 3D starts. `LEGATUM_EXPECT_3D=1` asks the same of another computer, and 0 of none. Under `xvfb-run` the map is 2D.

`LEGATUM_WEB_ROOT` points the app at another build, and `LEGATUM_USER_DATA` keeps its saves in another folder.

## Pinned build packages

`overrides` in `package.json` replaces four packages electron-builder 26 uses while packaging (`tar`, `minimatch`,
`plist`, `semver`) with versions that have no known vulnerabilities. None of them is in the finished app. `plist` 5 needs
Node 22.12 or later. When moving to electron-builder 27, remove each override it no longer needs and check that
`npm audit` stays clean (27.0.0-alpha.18 still pins the old `plist`).
