// The desktop app's smoke test (e2e/offline.spec.ts): the real Electron app on app/dist, driven by Playwright's
// Electron support, with the network cut. LEGATUM_DESKTOP_EXECUTABLE tests a packaged app instead of the checkout.
//   tools/release/app-dist.sh && cd desktop && npm run e2e
const { defineConfig } = require('@playwright/test');

module.exports = defineConfig({
  testDir: '.',
  workers: 1,
  timeout: 240_000,
  expect: { timeout: 20_000 },
  outputDir: require('node:path').join(__dirname, '../test-results'),
  reporter: 'list',
  use: { trace: 'off', screenshot: 'off' },
});
