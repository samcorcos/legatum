# Load telemetry missed the slow part of a game start; the app shell's uploads were refused

2026-12-11. A sample of the last day's uploads (75 records with a `perf` summary) had `startToTurn1Ms` at 30-120 ms on every desktop, while a game start on an iPhone visibly took many seconds. `startToTurn1Ms` stops when the engine has made the game (`afterLoad`), before React mounts the game screen and the map is first drawn, which is where a slow device spends its time. The summary now also records `newGameMs` (the engine making the map) and `firstDrawMs` (Start game or loading a save, to the first map draw), and splits the engine load into its download (`wasmDownloadMs`, from resource timing) and the rest.

None of those uploads came from a phone. Two reasons: the uploads came from the website only (no phone layout starts that day), and the iPhone app shell serves the page from `capacitor://localhost`, an origin the games Worker's `ALLOWED_ORIGINS` does not list, so its uploads get 403 and stay queued in the app. Allowing that origin is a Worker config change (`infra/games/wrangler.jsonc`), which deploys from `master` through `games.yml`.

Loads that never finish upload nothing, because the first upload happens once a game exists. `app/src/loadTelemetry.ts` keeps the phase of the current visit in local storage (boot, engine, title, starting, playing, crashed); the next visit on that device counts the previous one if it stopped before the title screen, before a started game's map was drawn, or at the crash card, and the next uploaded game carries the counts as `perf.prior`. Players who never come back are still invisible; a small beacon endpoint on the Worker would be needed for them.

The crash card (`ui/CrashScreen.tsx`) must not import app code, so it writes the `crashed` phase to the same storage key itself.

App Store privacy answers that match what the uploads hold: "Diagnostics: Performance Data" and "Other Diagnostic Data" and "Usage Data: Product Interaction" (the game record), each not linked to the user's identity and not used for tracking. No identifiers, no location, no contact info.

Device categories are reduced in the page (`deviceClass`): form (phone, tablet, desktop), OS family, browser family and shell (web tab, installed web app, iOS or Android app). No user-agent string, version, model or screen size leaves the page. `analyse_games.py perf-report` reads them only by matching its own word lists, so record text never reaches an agent.
