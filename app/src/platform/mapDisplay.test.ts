import { afterEach, expect, it, vi } from 'vitest';

const key = 'legatum.map-view.v1';
const getItem = vi.fn();
const setItem = vi.fn();

async function start(preview: boolean, gpu = true, search = '') {
  vi.resetModules();
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', preview ? '1' : '');
  vi.stubGlobal('navigator', gpu ? { gpu: {} } : {});
  vi.stubGlobal('window', { location: { search } });
  vi.stubGlobal('localStorage', { getItem, setItem });
  return import('./mapDisplay');
}

afterEach(() => {
  vi.unstubAllEnvs();
  vi.unstubAllGlobals();
  vi.resetAllMocks();
});

it('ignores the private preference in ordinary builds and retains the test flag', async () => {
  getItem.mockReturnValue('3d');
  const ordinary = await start(false);
  expect(ordinary.useMapDisplay.getState().enabled).toBe(false);
  expect(getItem).not.toHaveBeenCalled();
  const test = await start(false, true, '?map3d=1');
  expect(test.useMapDisplay.getState().enabled).toBe(true);
  test.chooseMap('failed');
  expect(setItem).not.toHaveBeenCalled();
});

it('starts in 2D and remembers a deliberate choice, including recovery after loss', async () => {
  const { chooseMap, useMapDisplay } = await start(true);
  expect(useMapDisplay.getState().enabled).toBe(false);
  chooseMap('3d', false);
  expect(setItem).not.toHaveBeenCalled();
  chooseMap('3d');
  expect(setItem).toHaveBeenCalledWith(key, '3d');
  getItem.mockReturnValue('3d');
  const next = await start(true);
  expect(next.useMapDisplay.getState().enabled).toBe(true);
  next.chooseMap('failed');
  expect(next.useMapDisplay.getState()).toMatchObject({ enabled: false, failed: true });
  expect(setItem).toHaveBeenLastCalledWith(key, '2d');
  next.chooseMap('3d');
  expect(next.useMapDisplay.getState()).toMatchObject({ enabled: true, failed: false });
});

it('keeps playing with unavailable WebGPU or blocked storage', async () => {
  getItem.mockReturnValue('3d');
  expect((await start(true, false)).useMapDisplay.getState().enabled).toBe(false);
  getItem.mockImplementation(() => { throw Error('blocked'); });
  setItem.mockImplementation(() => { throw Error('blocked'); });
  const { chooseMap, useMapDisplay } = await start(true);
  expect(useMapDisplay.getState().enabled).toBe(false);
  chooseMap('3d');
  expect(useMapDisplay.getState().enabled).toBe(true);
});
