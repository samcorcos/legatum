# Desktop shell: what an Electron wrapper around app/dist needs

2026-12-19, issue 2270.

- **Serve from a fixed custom scheme, not `file://` or a local port.** `protocol.registerSchemesAsPrivileged` with `standard` and `secure`, plus `protocol.handle`, gives the page a real origin (`legatum://app`). ES modules, `fetch`, streaming WebAssembly and IndexedDB then behave as on the website, and saves survive restarts. A random-port local server would change the origin, and so lose the saves, on every launch. The handler must send `application/wasm` and answer `Range` requests (`desktop/serve.cjs`), or films and music do not play.
- **Electron has `webkitSpeechRecognition` but no speech service behind it**, so live voice feedback must be gated off (`speechRecognitionSupported()` checks `inDesktopApp()`), not left to fail at runtime.
- **Playwright's Electron driver hangs after a navigation the app refused.** After `will-navigate` + `preventDefault`, the page's URL in Playwright reads `""` and later actions wait for "navigation to finish" forever, while `webContents.getURL()` is unchanged. Test refused navigation last, and read the URL from the main process.
- **To test "offline" in Electron, cut the network rather than only routing it:** launch with `--proxy-server=http://127.0.0.1:9` so every http(s) request fails, and also `context().route()` the same URLs to record them. The custom scheme is unaffected.
- **Wait for the autosave before quitting in a restart test.** The autosave lands in IndexedDB a moment after the turn resolves, and a quit in between continues one turn earlier. The shell also calls `session.flushStorageData()` on `before-quit`.
- **Ubuntu 24.04 blocks Electron's sandbox** for unprivileged users (AppArmor `apparmor_restrict_unprivileged_userns`). CI sets the sysctl to 0. Players on such systems may need the AppImage's or Steam runtime's own handling: check this before the Linux store release.
- The container here runs as root and Electron started under `xvfb-run` with no extra flags; `electron-builder --linux --dir` builds a 488 MB unpacked app (about 270 MB of it films, plus 103 MB of music).
