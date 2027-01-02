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

it('has no way into 3D in a build without it: not the saved choice, the address or the test event', async () => {
  getItem.mockReturnValue('3d');
  const { chooseMap, useMapDisplay } = await start(false, true, '?map3d=1');
  expect(useMapDisplay.getState().enabled).toBe(false);
  chooseMap('3d');
  expect(useMapDisplay.getState().enabled).toBe(false);
  expect(getItem).not.toHaveBeenCalled();
  expect(setItem).not.toHaveBeenCalled();
});

it('opens in 3D from the address in a build with it', async () => {
  expect((await start(true, true, '?map3d=1')).useMapDisplay.getState().enabled).toBe(true);
});

it('starts in 3D and remembers a deliberate choice, which a failure never changes', async () => {
  const { chooseMap, useMapDisplay } = await start(true);
  expect(useMapDisplay.getState().enabled).toBe(true);
  chooseMap('2d', false);
  expect(setItem).not.toHaveBeenCalled();
  chooseMap('3d');
  expect(setItem).toHaveBeenCalledWith(key, '3d');
  getItem.mockReturnValue('3d');
  const next = await start(true);
  expect(next.useMapDisplay.getState().enabled).toBe(true);
  next.mapFailed('running');
  expect(next.useMapDisplay.getState()).toMatchObject({ enabled: false, failed: 'running' });
  expect(setItem.mock.calls).toEqual([[key, '3d']]);
  expect((await start(true)).useMapDisplay.getState().enabled).toBe(true);
  next.chooseMap('3d');
  expect(next.useMapDisplay.getState()).toMatchObject({ enabled: true, failed: undefined });
  next.chooseMap('2d');
  expect(setItem).toHaveBeenLastCalledWith(key, '2d');
  getItem.mockReturnValue('2d');
  expect((await start(true)).useMapDisplay.getState().enabled).toBe(false);
});

it('keeps playing with unavailable WebGPU or blocked storage', async () => {
  getItem.mockReturnValue('3d');
  expect((await start(true, false)).useMapDisplay.getState().enabled).toBe(false);
  getItem.mockImplementation(() => { throw Error('blocked'); });
  setItem.mockImplementation(() => { throw Error('blocked'); });
  const { chooseMap, useMapDisplay } = await start(true);
  expect(useMapDisplay.getState().enabled).toBe(true);
  chooseMap('2d');
  expect(useMapDisplay.getState().enabled).toBe(false);
});

it('remembers only a deliberate quality choice across failure, 2D and reload', async () => {
  const values = new Map<string, string>();
  getItem.mockImplementation(k => values.get(k));
  setItem.mockImplementation((k, v) => values.set(k, v));
  const { chooseQuality, useMapDisplay, mapFailed, chooseMap } = await start(true);
  expect(useMapDisplay.getState().quality).toBe('high');
  chooseQuality('low');
  mapFailed('running');
  chooseMap('2d');
  const next = await start(true);
  expect(next.useMapDisplay.getState()).toMatchObject({ enabled: false, quality: 'low' });
  next.chooseMap('3d');
  expect(next.useMapDisplay.getState().quality).toBe('low');
  next.chooseQuality('high');
  expect((await start(true)).useMapDisplay.getState().quality).toBe('high');
});

it('ignores unknown quality values and stays usable when saving is blocked', async () => {
  getItem.mockReturnValue('unknown');
  setItem.mockImplementation(() => { throw Error('blocked'); });
  const { chooseQuality, useMapDisplay } = await start(true);
  expect(useMapDisplay.getState().quality).toBe('high');
  chooseQuality('low');
  expect(useMapDisplay.getState().quality).toBe('low');
});

it('defaults 3D unit squads to off and remembers a deliberate choice across failure, 2D and reload', async () => {
  const values = new Map<string, string>();
  getItem.mockImplementation(k => values.get(k));
  setItem.mockImplementation((k, v) => values.set(k, v));
  const { chooseUnitSquads, useMapDisplay, mapFailed, chooseMap } = await start(true);
  expect(useMapDisplay.getState().unitSquads).toBe(false);
  chooseUnitSquads(true);
  expect(useMapDisplay.getState().unitSquads).toBe(true);
  mapFailed('running');
  chooseMap('2d');
  const next = await start(true);
  expect(next.useMapDisplay.getState()).toMatchObject({ enabled: false, unitSquads: true });
  next.chooseMap('3d');
  expect(next.useMapDisplay.getState().unitSquads).toBe(true);
  next.chooseUnitSquads(false);
  expect((await start(true)).useMapDisplay.getState().unitSquads).toBe(false);
});

it('keeps 3D unit squads off without WebGPU, ignores unknown stored values, and tolerates blocked storage', async () => {
  getItem.mockReturnValue('on');
  const noGpu = await start(true, false);
  expect(noGpu.useMapDisplay.getState().unitSquads).toBe(false);
  noGpu.chooseUnitSquads(true);
  expect(noGpu.useMapDisplay.getState().unitSquads).toBe(false);

  getItem.mockReturnValue('invalid');
  setItem.mockImplementation(() => { throw Error('blocked'); });
  const { chooseUnitSquads, useMapDisplay } = await start(true);
  expect(useMapDisplay.getState().unitSquads).toBe(false);
  chooseUnitSquads(true);
  expect(useMapDisplay.getState().unitSquads).toBe(true);
});
