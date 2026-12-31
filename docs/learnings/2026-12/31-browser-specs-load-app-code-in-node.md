## 2026-12-31: one line in the app stopped 101 browser spec files from loading

- **Symptom (#4706):** any Playwright run that included one of 101 of the 164 spec files stopped with "No tests found". The cause was above it in the log: `Cannot read properties of undefined (reading 'VITE_LEGATUM_ACCOUNTS_URL')`.
- **Cause:** those specs import app code (fixture builders) in Node, where `import.meta.env` does not exist. #4679 made `lobby.ts` reach `platform/accounts.ts`, which read the setting as it loaded.
- **Why CI passed:** a pull request runs only four specs, and those four import nothing that reaches it. The rest run nightly.
- **Fix:** `import.meta.env?.NAME` in any module a spec can reach. Vite still fills in the value. `app/src/e2eSpecsLoad.test.ts` lists every spec, so a pull request now fails when one can't load.
