import { afterEach, expect, it, vi } from 'vitest';
import { createMapSurface } from './mapSurface';

function pending() {
  let finish!: () => void;
  const wait = new Promise<void>(resolve => { finish = resolve; });
  return { wait, finish };
}

function activation() {
  vi.stubGlobal('navigator', {gpu: {}});
  vi.stubGlobal('document', {baseURI: 'https://game.test/play/'});
  const owner = new AbortController();
  const lost = vi.fn();
  const map = { update: vi.fn(), draw: vi.fn(), busy: vi.fn(), free: vi.fn() };
  const open = vi.fn(async (_canvas: HTMLCanvasElement, _lost: () => void) => map);
  const init = vi.fn(async (_options: {module_or_path: Request}) => {});
  const load = vi.fn(async () => ({ default: init, open_map: open }));
  const start = () => createMapSurface({} as HTMLCanvasElement, lost, owner.signal, { load, wasm: './assets/legatum_map_bg-1.wasm' });
  return { start, owner, lost, map, open, init, load };
}

afterEach(() => { vi.unstubAllGlobals(); });

it('fails, for the 2D map to take over, in a build without the renderer', async () => {
  activation();
  await expect(createMapSurface({} as HTMLCanvasElement, vi.fn(), new AbortController().signal,
    { load: undefined, wasm: undefined })).rejects.toThrow('This build has no 3D map');
});

it('skips retired imports and never starts WASM after a late import', async () => {
  const boot = activation();
  const pendingImport = boot.start();
  boot.owner.abort();
  await expect(pendingImport).rejects.toMatchObject({name: 'AbortError'});
  await expect(boot.start()).rejects.toMatchObject({name: 'AbortError'});
  expect(boot.load).toHaveBeenCalledOnce();
  expect(boot.init).not.toHaveBeenCalled();
});

it('aborts the WASM request, skips canceled waiters and retries with a fresh owner', async () => {
  const first = activation(), skipped = activation(), next = activation();
  const downloading = pending(), drain = pending();
  first.init.mockImplementationOnce(async ({module_or_path}) => {
    downloading.finish();
    await drain.wait;
    module_or_path.signal.throwIfAborted();
  });
  const old = first.start();
  await downloading.wait;
  const request = first.init.mock.calls[0][0].module_or_path;
  expect(request.url).toBe('https://game.test/play/assets/legatum_map_bg-1.wasm');
  expect(request.signal.aborted).toBe(false);
  first.owner.abort();
  expect(request.signal.aborted).toBe(true);
  const queued = skipped.start(), retry = next.start();
  // Allow both imports to settle while initialization is still draining.
  await new Promise<void>(resolve => setImmediate(resolve));
  skipped.owner.abort();
  expect(next.init).not.toHaveBeenCalled();
  drain.finish();
  await expect(old).rejects.toMatchObject({name: 'AbortError'});
  await expect(queued).rejects.toMatchObject({name: 'AbortError'});
  const active = await retry;
  expect(first.open).not.toHaveBeenCalled();
  expect(skipped.init).not.toHaveBeenCalled();
  expect(next.init.mock.calls[0][0].module_or_path.signal.aborted).toBe(false);
  expect(next.open).toHaveBeenCalledOnce();
  active.dispose();
  active.dispose();
  expect(next.map.free).toHaveBeenCalledOnce();
});

it('does not open a device if initialization succeeds after cancellation', async () => {
  const boot = activation();
  boot.init.mockImplementationOnce(async () => boot.owner.abort());
  await expect(boot.start()).rejects.toMatchObject({name: 'AbortError'});
  expect(boot.open).not.toHaveBeenCalled();
});

it('releases a late device exactly once and ignores its loss callback', async () => {
  const boot = activation();
  const acquiring = pending(), device = pending();
  boot.open.mockImplementationOnce(async () => {
    acquiring.finish();
    await device.wait;
    return boot.map;
  });
  const surface = boot.start();
  await acquiring.wait;
  boot.owner.abort();
  device.finish();
  await expect(surface).rejects.toMatchObject({name: 'AbortError'});
  boot.open.mock.calls[0][1]();
  expect(boot.lost).not.toHaveBeenCalled();
  expect(boot.map.free).toHaveBeenCalledOnce();
  expect(boot.map.draw).not.toHaveBeenCalled();
});
