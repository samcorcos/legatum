import { defineConfig } from '@playwright/test';

const engine = process.env.LEGATUM_E2E_BROWSER;
const browserName = engine === 'firefox' || engine === 'webkit' ? engine : 'chromium';

// Never run WebKit on the macOS host: its screenshots go through WindowServer, which aborted three
// times (2026-10-05, 2026-10-05, 2026-10-07: the last during the release check's one-worker run),
// logging the user out. Use Chromium locally, or run WebKit on Linux from app/ after building:
//   npx playwright install --with-deps webkit && LEGATUM_E2E_BROWSER=webkit npx playwright test
if (engine === 'webkit' && process.platform === 'darwin') {
  throw new Error('WebKit never runs on the macOS host (it crashes WindowServer). Use Chromium locally, or run WebKit on Linux from app/ after building (`npx playwright install --with-deps webkit && LEGATUM_E2E_BROWSER=webkit npx playwright test`).');
}

export default defineConfig({
  testDir: './e2e',
  workers: 1,
  timeout: 45_000,
  expect: { timeout: 10_000 },
  use: { browserName, headless: true, viewport: { width: 1440, height: 1100 }, screenshot: 'only-on-failure', trace: 'retain-on-failure' },
  projects: [{ name: 'game' }],
});
