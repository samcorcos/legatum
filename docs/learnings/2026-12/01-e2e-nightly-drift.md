## 2026-12-01: How the full browser suite drifted, and what to check first

The nightly full Playwright suite (`e2e-nightly.yml`) failed every night from 2026-11-27 with about 60 failing tests in 41 spec files. Pull requests run only the smoke subset, so specs outside it drifted for days. Most failures were stale specs after deliberate app changes; eight were real app bugs, fixed in the same pull request (#664).

Causes worth checking first when a spec breaks:

- **Lazy-loaded screens.** The game screen and the Research panel load on first use. `window.legatumMap` (and `views`) appear a moment after Continue, and the Research `<dialog>` opens a render after `techOpen` flips. Wait for the hook or the dialog, never read it straight after the click. The advisor had the same bug in the app: it looked for the dialog once and stayed behind it.
- **Full-screen decisions open at the start of a turn.** Peace talks and first-contact plates sit over the turn report. `fixtures.ts` closes first-contact plates with Continue, which moves the map: a spec that checks where the map is needs `test.use({ meetings: 'show' })`. Peace talks close with "Decide later", which changes no game state.
- **Own browser contexts skip the shared setup.** A spec that calls `browser.newContext` itself must add `skipPeopleIntro` (and the other init scripts in `soloContext`), or the intro covers the game.
- **The web build serves art as WebP.** Request routes in specs must match `.png` and `.webp`.
- **A locator that matches nothing waits out the whole test** in `scrollIntoViewIfNeeded()`. Assert visibility or count first so the error names the missing element.
- **A stubbed client method.** `timedClient` cached its wrappers by method name, so a method replaced on the client kept calling the old one. It now keys the cache by the function.

Running specs in parallel on one checkout: every Playwright run clears `app/test-results`, and a `scripts/build-web.sh` rebuild empties `app/dist` mid-run. Give each run `--output <own dir>` and rebuild under a lock, or failures that look like spec bugs (ENOENT on a shot, 404 on an asset, "Build first") come from the other run.
