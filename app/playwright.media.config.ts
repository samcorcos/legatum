// The README and launch clips (docs/media/src/refresh.sh, e2e/media/). Not part of the e2e gate: the files end in .media.ts.
//   MEDIA_ONLY=land MEDIA_OUT=/some/folder npx playwright test -c playwright.media.config.ts
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './e2e/media',
  testMatch: '**/*.media.ts',
  // One graphics chip, one clip at a time.
  workers: 1,
  timeout: 600_000,
  expect: { timeout: 30_000 },
  reporter: 'list',
  // The README clips set their own size (stage.ts); this is for the older specs in the folder.
  use: { browserName: 'chromium', headless: true, viewport: { width: 1440, height: 810 }, deviceScaleFactor: 4 / 3 },
});
