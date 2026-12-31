## 2026-12-31: one line in the app stopped 101 browser spec files from loading

- **Symptom (#4706):** 101 of the 164 spec files in `app/e2e` failed to load, with `Cannot read properties of undefined (reading 'VITE_LEGATUM_ACCOUNTS_URL')`. `npx playwright test --list` over all 164 found 0 tests, so the last line of the log ("No tests found") hides the cause above it.
- **Cause:** those specs import app code (fixture builders) in Node, where `import.meta.env` does not exist. #4679 made `lobby.ts` reach `platform/accounts.ts`, which read the setting as it loaded.
- **Why CI passed:** on a pull request, `e2e-smoke` runs four of the `app/e2e` specs, and those four import nothing that reaches it. The rest run nightly.
- **Fix:** `import.meta.env?.NAME` in any module a spec can reach. Vite still fills in the value. `app/src/e2eSpecsLoad.test.ts` lists every spec, so a pull request now fails when one can't load.
