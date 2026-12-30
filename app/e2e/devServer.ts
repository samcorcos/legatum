import { test as base } from '@playwright/test';
import { createServer } from 'vite';

/** For specs that need the dev build (its test hooks, or modules imported from /src); `./fixtures` serves the built site.
 *  Every spec using this shares one Vite server per worker. */
export const test = base.extend<{}, { devURL: string; accountsURL: string }>({
  accountsURL: ['', { scope: 'worker', option: true }],
  devURL: [async ({ accountsURL }, use, { parallelIndex }) => {
    // Concurrent workers must not write into the same Vite optimizer cache.
    const server = await createServer({
      define: accountsURL ? { 'import.meta.env.VITE_LEGATUM_ACCOUNTS_URL': JSON.stringify(accountsURL) } : {},
      cacheDir: `node_modules/.vite/e2e-${parallelIndex}`, server: { host: '127.0.0.1', port: 0 } });
    await server.listen();
    try {
      // A cold dev server transforms the app and optimises its dependencies on the first request; under a full suite on a
      // busy machine that outlasted the first navigation's wait ("Single Player" not found). Do that work before any test
      // navigates.
      await server.warmupRequest('/src/main.tsx');
      await server.warmupRequest('/src/test/celebrationFixture.ts');
      await server.waitForRequestsIdle();
      const address = server.httpServer!.address();
      if (!address || typeof address === 'string') throw new Error('Vite did not bind a port');
      await use(`http://127.0.0.1:${address.port}`);
    } finally { await server.close(); }
  }, { scope: 'worker' }],
  baseURL: async ({ devURL }, use) => { await use(devURL); },
});
export { expect } from '@playwright/test';
