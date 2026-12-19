# The iPhone app was already offline except for its films

2026-12-19, issue 2268.

- The Capacitor shell (`mobile/capacitor.config.json`, `webDir: ../app/dist`) copies the whole web build into the app, so everything the game loads by a relative path (engine, art, terrain, wonders, all of `public/audio/` including the 48 music tracks) is on the phone. A feature only works offline in the app if it avoids absolute URLs: the cinematics (`manifest.json` pins `https://cinematics.playlegatum.com/...`) were the one exception, and offline each film fell back to its card silently (`<video onError>`).
- The fix packs the films at build time (`tools/release/bundle-films.mjs`, run by `tools/release/app-dist.sh` for both installed apps), not in the repository: binaries stay out of Git (`filmManifest.test.ts`), and the website keeps streaming them (Cloudflare Pages' file limits). In the app, `filmUrl()` switches on `inPackagedApp()` (the iPhone or the desktop app) to `cinematics/<id>/<sha256>.mp4`. A new remote asset family must get the same treatment, or it is silently missing in the app offline.
- When the agent environment can't download Binaryen for `wasm-opt`, `LEGATUM_WASM_NO_OPT=1 scripts/build-web.sh` still builds a working site (unoptimised engine).
- Game-history uploads already survive a flight: they are queued in IndexedDB and retried on the `online` event and at start-up (`platform/archive.ts`). Live voice feedback does not: the Web Speech API recognises on the vendor's servers, and only text is kept, so nothing said offline is captured.
