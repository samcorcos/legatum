// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { warmMapSurface } from '../map/mapSurface';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import { useMapWarmUp } from './mapWarmUp';

vi.mock('../map/mapSurface', () => ({ warmMapSurface: vi.fn(async () => {}) }));

const Title = ({ saved }: { saved: boolean }) => { useMapWarmUp(saved); return null; };
let root: ReturnType<typeof createRoot>, idle: (() => void) | undefined;
const show = (saved: boolean) => act(() => root.render(<Title saved={saved} />));
const pass = async (ms: number) => { await vi.advanceTimersByTimeAsync(ms); await vi.dynamicImportSettled(); };

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  vi.useFakeTimers();
  idle = undefined;
  window.requestIdleCallback = (run) => { idle = run as () => void; return 1; };
  useMapDisplay.setState({ enabled: true });
  useGame.setState(useGame.getInitialState(), true);
  root = createRoot(document.createElement('div'));
});
afterEach(() => {
  act(() => root.unmount());
  vi.useRealTimers();
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.mocked(warmMapSurface).mockClear();
});

it('begins once the title has arrived and the page is idle', async () => {
  show(true);
  await pass(2900);
  expect(idle).toBeUndefined();
  await pass(200);
  expect(warmMapSurface).not.toHaveBeenCalled();
  idle!();
  await pass(0);
  expect(warmMapSurface).toHaveBeenCalledOnce();
});

it('does nothing once the player has left, without a saved game, or on the 2D map', async () => {
  show(true);
  await pass(3100);
  show(false);
  idle!();
  await pass(5000);
  show(true);
  await pass(3100);
  useMapDisplay.setState({ enabled: false });
  idle!();
  await pass(0);
  expect(warmMapSurface).not.toHaveBeenCalled();
});

it('does nothing where the browser asks pages to save data', async () => {
  vi.stubGlobal('navigator', Object.create(navigator, { connection: { value: { saveData: true } } }));
  show(true);
  await pass(3100);
  idle!();
  await pass(0);
  expect(warmMapSurface).not.toHaveBeenCalled();
});

it.each([
  ['a saved game opens', { views: [] }, false],
  ['a game opens on its film', { views: [], introSeats: [0] }, true],
  ['the player goes to the setup screen', { views: null }, true],
])('once begun, when %s', async (_, state, calledOff) => {
  show(true);
  await pass(3100);
  idle!();
  await pass(0);
  const signal = vi.mocked(warmMapSurface).mock.lastCall![0]!;
  useGame.setState(state);
  act(() => root.render(null));
  expect(signal.aborted).toBe(calledOff);
});
