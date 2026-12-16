# Phone screens: tour them, and point Playwright at the box's Chromium

Date: 2026-12-16. Issue 2040.

- **A cloud session's Chromium may not match the app's Playwright.** `npx playwright test` in `app/` asked for `chromium_headless_shell-1255`; the box has build 1243 at `/opt/pw-browsers/chromium`. Do not run `playwright install`. Run the specs through a throwaway config beside `playwright.config.ts` (not committed) that spreads the base config and sets `use.launchOptions.executablePath` to `/opt/pw-browsers/chromium`, and pass it with `-c`. A plain Node script gets the same by `chromium.launch({ executablePath: '/opt/pw-browsers/chromium' })`.
- **The e2e fixture refuses a `dist` not built for the e2e relay:** build with `LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh --skip-wasm`.
- **A new game on the phone shell opens with the capital selected** (its build tray), so the turn medallion is not on screen until the selection is cleared. A phone spec that wants the command cluster calls `select(null)` first.
- **Late saves open on a veteran promotion modal** (`p892-race-panel-t203`), which takes every tap until answered. A tour that is not about promotion dismisses it (`[data-testid="promo-modal-dismiss"]`).
- **What a phone tour found that tests had not:** every old surface reached from the phone shell (menu, settings, research, ledger, diplomacy, cities, unit card, promotion, moments) still renders the desktop panel. The unit tests and clear-map floors were green throughout; only screenshots at 390×664 showed it. Hence the phone tour in `legatum-ui-reviewer` (2026-12-16).
