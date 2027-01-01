// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, expect, it, vi } from 'vitest';

afterEach(() => { vi.unstubAllEnvs(); vi.unstubAllGlobals(); vi.resetModules(); });

it.each([['browser', undefined], ['computer', { platform: 'linux' }]])('says which %s cannot show the 3D map', async (what, legatumDesktop) => {
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  vi.stubGlobal('legatumDesktop', legatumDesktop);
  const { DisplaySettings } = await import('./DisplaySettings');
  expect(renderToStaticMarkup(<DisplaySettings />)).toContain(`This ${what} cannot show the 3D map.`);
});
