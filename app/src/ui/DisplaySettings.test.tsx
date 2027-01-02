// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from '@testing-library/react';
import { renderToStaticMarkup } from 'react-dom/server';
import { afterEach, expect, it, vi } from 'vitest';

afterEach(() => { cleanup(); vi.unstubAllEnvs(); vi.unstubAllGlobals(); vi.resetModules(); });

it.each([['browser', undefined], ['computer', { platform: 'linux' }]])('says which %s cannot show the 3D map', async (what, legatumDesktop) => {
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  vi.stubGlobal('legatumDesktop', legatumDesktop);
  const { DisplaySettings } = await import('./DisplaySettings');
  expect(renderToStaticMarkup(<DisplaySettings />)).toContain(`This ${what} cannot show the 3D map.`);
});

it('shows the opt-in 3D unit squads Beta toggle only when 3D is active and persists choices', async () => {
  const stored = new Map<string, string>();
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  vi.stubGlobal('navigator', { gpu: {} });
  vi.stubGlobal('localStorage', { getItem: (k: string) => stored.get(k) ?? null, setItem: (k: string, v: string) => stored.set(k, v) });
  const { DisplaySettings } = await import('./DisplaySettings');
  const { chooseMap, useMapDisplay } = await import('../platform/mapDisplay');
  render(<DisplaySettings />);
  const group = screen.getByRole('group', { name: /3D unit squads/i });
  expect(group.parentElement?.textContent).toContain('Beta');
  expect(screen.getByText('Show soldiers and riders as small squads instead of single figures. A squad has fewer figures when the unit is hurt.')).toBeTruthy();
  const onBtn = group.querySelector('button:first-child') as HTMLButtonElement;
  const offBtn = group.querySelector('button:last-child') as HTMLButtonElement;
  expect(offBtn.getAttribute('aria-pressed')).toBe('true');
  expect(onBtn.getAttribute('aria-pressed')).toBe('false');
  fireEvent.click(onBtn);
  expect(useMapDisplay.getState().unitSquads).toBe(true);
  expect(stored.get('legatum.map-squads.v1')).toBe('on');
  expect(onBtn.getAttribute('aria-pressed')).toBe('true');
  fireEvent.click(offBtn);
  expect(useMapDisplay.getState().unitSquads).toBe(false);
  expect(stored.get('legatum.map-squads.v1')).toBe('off');
  chooseMap('2d');
  cleanup();
  render(<DisplaySettings />);
  expect(screen.queryByRole('group', { name: /3D unit squads/i })).toBeNull();
});
