import { setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';
import { afterEach, expect, it, vi } from 'vitest';
import { DIRECTIONS, hexAt, hexToPixel, neighbor, tileIndex } from '../hex';
import { createMapSurface, resetMapSurfaceWarmForTest, warmMapSurface } from './mapSurface';
import type { RenderInput } from './render';
import { NORMAL } from './stance';
import { tableStandIn } from './tableStandIn';
import { ownerColor } from './unitModel';

function pending() {
  let finish!: () => void;
  const wait = new Promise<void>(resolve => { finish = resolve; });
  return { wait, finish };
}

// The page has its own tests (tablePage.test.ts), and no painted ground is loaded unless a test hands one over.
const pageGone = vi.hoisted(() => vi.fn());
const pagesForgot = vi.hoisted(() => vi.fn());
const pageFails = vi.hoisted(() => ({ with: (_: unknown) => {} }));
vi.mock('./tablePage', () => ({ TablePage: class { constructor(_map: unknown, _redraw: unknown, failed: (why: unknown) => void) { pageFails.with = failed; } update() {} forget() { pagesForgot(); } dispose() { pageGone(); pageFails.with = () => {}; } } }));
const paintings = vi.hoisted(() => new Set<string>());
vi.mock('./groundTerrain', async (load) => {
  const ready = (kind: string) => paintings.has(kind) ? { kind } : undefined;
  return { ...await load<object>(), openGround: ready };
});

type Pack = NonNullable<NonNullable<Parameters<typeof createMapSurface>[3]>['pack']>;
function activation(pack: Pack = async () => ({})) {
  vi.stubGlobal('navigator', {gpu: {}});
  const window = new EventTarget(), document = Object.assign(new EventTarget(), {baseURI: 'https://game.test/play/', visibilityState: 'visible', createElement: () => ({ getContext: () => ({ drawImage: vi.fn() }) })});
  vi.stubGlobal('window', window);
  vi.stubGlobal('document', document);
  // No time passes, however busy the machine: a frame that takes long leaves its picture to the next.
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  const owner = new AbortController(), lost = vi.fn(), redraw = vi.fn();
  const map = {
    ...tableStandIn(6, 1), update: vi.fn(), update_shores: vi.fn(), update_cities: vi.fn(), update_improvements: vi.fn(), update_roads: vi.fn(), update_borders: vi.fn(), update_units: vi.fn(),
    pose_units: vi.fn((_rows: Float32Array) => new Uint32Array()), install_ground: vi.fn(), packs_wanted: vi.fn((): string[] => []), packs_ahead: vi.fn((): string[] => []), packs_close: vi.fn((): string[] => []), towns: vi.fn(() => new Uint32Array()), works: vi.fn(() => new Uint32Array()), work_sides: vi.fn(() => new Float32Array()), wonders: vi.fn(() => new Uint32Array()), get_ready: vi.fn(() => true), update_sites: vi.fn(), update_landmarks: vi.fn(), update_fish: vi.fn(), update_caravans: vi.fn(), landmarks: vi.fn(() => new Uint32Array()), install_pack: vi.fn(), install_page: vi.fn(),
    set_low_quality: vi.fn(), set_unit_squads: vi.fn(), draw_view: vi.fn((_w: number, _h: number, _seconds: number) => true), painting: vi.fn(() => false), ambient: vi.fn(() => 0), rising: vi.fn(() => false), turn_range: vi.fn(() => false), look_away: vi.fn(), busy: vi.fn(() => false), has_pending_frame: vi.fn(() => true), free: vi.fn(),
  };
  const open = vi.fn(async (_canvas: HTMLCanvasElement, _lost: (reason: string) => void, _low: boolean) => map);
  const init = vi.fn(async (_options: {module_or_path: Request}) => {});
  const load = vi.fn(async () => ({ default: init, open_map: open }));
  const start = (quality: 'high' | 'low' = 'high', known?: RenderInput['view'], squads = false) => createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, lost, owner.signal, { quality, squads, known, pack, redraw, runtime: { load: load as never, wasm: './assets/legatum_map_bg-1.wasm' } });
  return { start, owner, lost, map, open, init, load, redraw, window, document };
}
type Surface = Awaited<ReturnType<ReturnType<typeof activation>['start']>>;

/** Six tiles in a row, one seat's own view of them. */
const tile = (over: object = {}) => ({ explored: true, visible: true, terrain: 'Grassland', river: 0, road: 0, owner: 0, ...over });
const land = (tiles: object[] = Array.from({ length: 6 }, () => tile()), more: object = {}) => ({
  me: 0, team: 0, turn: 1, width: tiles.length, height: 1, tiles, units: [], cities: [],
  players: [{ id: 0, team: 0, faction: 'Rome', era: 1 }], diplomacy: { met: [], relations: [], proposals: [] }, ...more,
}) as unknown as RenderInput['view'];
const frame = (surface: Surface, view: RenderInput['view'], more: object = {}) => ({
  view, cam: { x: 0, y: 0, zoom: 1, table: { ...NORMAL, board: surface.board } }, width: 720, height: 450, dpr: 2, time: 4000, unitPos: new Map(), unitShift: new Map(), ghosts: [], ...more,
}) as unknown as RenderInput;
const sent = (call: { mock: { lastCall?: unknown[] } }) => JSON.parse(call.mock.lastCall![0] as string);

afterEach(() => { vi.unstubAllGlobals(); vi.unstubAllEnvs(); vi.restoreAllMocks(); vi.useRealTimers(); paintings.clear(); pageGone.mockClear(); });

it('fails, for the 2D map to take over, in a build without the renderer', async () => {
  activation();
  await expect(createMapSurface({} as HTMLCanvasElement, vi.fn(), new AbortController().signal,
    { runtime: { load: undefined, wasm: undefined } })).rejects.toThrow('This build has no 3D map');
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

// wgpu keeps its error listener, and so the page's callback, for as long as the page is open. Every switch to 2D and
// back kept another canvas, about 90 MB of graphics memory at 2880x1800.
it('lets the old canvas go although the renderer keeps the callback', async () => {
  const boot = activation(), kept: ((reason: string) => void)[] = [];
  setFlagsFromString('--expose-gc');
  const gc = runInNewContext('gc') as () => void;
  const open = async (_canvas: HTMLCanvasElement, lost: (reason: string) => void) => { kept.push(lost); return boot.map; };
  const visit = async () => {
    const canvas = { width: 2880, height: 1800 } as HTMLCanvasElement, lost = vi.fn(() => canvas.width);
    const surface = await createMapSurface(canvas, lost, new AbortController().signal,
      { pack: async () => ({}), runtime: { load: async () => ({ default: async () => {}, open_map: open }) as never, wasm: './assets/legatum_map_bg-1.wasm' } });
    surface.dispose();
    expect([canvas.width, canvas.height]).toEqual([0, 0]);
    kept[0]!('The graphics device was lost');
    expect(lost).not.toHaveBeenCalled();
    return new WeakRef(canvas);
  };
  const old = await visit();
  vi.restoreAllMocks(); // a mock remembers what it was called with
  for (let i = 0; i < 5 && old.deref(); i++) { await new Promise(resolve => setTimeout(resolve)); gc(); }
  expect(old.deref()).toBeUndefined();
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
  boot.open.mock.calls[0][1]('lost');
  expect(boot.lost).not.toHaveBeenCalled();
  expect(boot.map.free).toHaveBeenCalledOnce();
  expect(boot.map.draw_view).not.toHaveBeenCalled();
});

it('sends only what this seat knows of the land, once a view, and never reads what it does not', async () => {
  const boot = activation(), surface = await boot.start();
  const hidden = () => { throw new Error('private field read'); };
  const tiles = [
    tile({ river: 5 }), tile({ terrain: 'Forest', visible: false, road: 1 }),
    { explored: false, get terrain() { return hidden(); }, get visible() { return hidden(); }, get road() { return hidden(); }, get improvement() { return hidden(); }, get resource() { return hidden(); } },
  ];
  const view = land(tiles);
  expect(surface.draw(frame(surface, view))).toBe(true);
  expect(surface.draw(frame(surface, view))).toBe(true);
  for (const call of ['update', 'update_cities', 'update_improvements', 'update_roads'] as const) expect(boot.map[call], call).toHaveBeenCalledOnce();
  expect(boot.map.draw_view).toHaveBeenCalledTimes(2);
  expect(sent(boot.map.update)).toEqual({ format: 7, seat: 0, size: [3, 1], tiles: [['Grassland', true, 17], ['Forest', false, 0], null] });
  expect([...boot.map.update_roads.mock.lastCall![0]]).toEqual([0, 1, 0]);
  surface.draw(frame(surface, land([tiles[0], { ...tiles[1], visible: true }, tiles[2]])));
  expect(sent(boot.map.update).tiles[1]).toEqual(['Forest', true, 0]);
  surface.dispose();
});

it('sends only visible mineral deposits on explored tiles and omits organic or unexplored resources', async () => {
  const boot = activation(), surface = await boot.start();
  const tiles = [
    tile({ terrain: 'Hills', resource: 'Copper' }),
    tile({ terrain: 'Hills', visible: false, resource: 'Iron' }),
    tile({ terrain: 'Plains', resource: 'Wheat' }),
    tile({ terrain: 'Desert', resource: 'Oil' }),
    tile({ terrain: 'Hills', resource: 'Silicon' }),
    tile({ terrain: 'Hills', explored: false, visible: false, resource: 'Coal' }),
  ];
  surface.draw(frame(surface, land(tiles)));
  expect(sent(boot.map.update).resources).toEqual([[0, 'Copper'], [1, 'Iron'], [4, 'Silicon']]);
  // Removing Iron (e.g. a seat without Iron Working) removes it from resources.
  surface.draw(frame(surface, land(tiles.map((t, i) => i === 1 ? { ...t, resource: null } : t))));
  expect(sent(boot.map.update).resources).toEqual([[0, 'Copper'], [4, 'Silicon']]);
  surface.dispose();
});

it('sends the towns in sight and the remembered ones, names the solid ones, and says nothing of one on unexplored land', async () => {
  const boot = activation(), surface = await boot.start();
  const lost = { id: 12, visible: false, pos: { q: 2, r: 0 }, get population() { throw new Error('hidden city field read'); } };
  const view = land([tile(), tile({ visible: false }), tile({ explored: false, visible: false }), tile()], { cities: [
    { id: 11, pos: { q: 1, r: 0 }, visible: false, population: 5, owner: 0, walls: true, walls_level: 2 },
    { id: 13, pos: { q: 3, r: 0 }, visible: true, population: 8, owner: 0 }, { id: 10, pos: { q: 0, r: 0 }, visible: true, population: 1, owner: 0 }, lost,
  ] });
  boot.map.towns.mockReturnValue(Uint32Array.of(3));
  const input = frame(surface, view);
  surface.draw(input);
  const color = ownerColor(view, 0);
  expect(sent(boot.map.update_cities)).toEqual([0, [[0, 10, 0, 1, 'Rome', 0, 0, 0, color, 1], [1, 11, 1, 1, 'Rome', 2, 0, 0, color, 5], [3, 13, 2, 1, 'Rome', 0, 0, 0, color, 8]]]);
  expect([...input.modeledCities!]).toEqual([3]);
  surface.dispose();
});

it('sends each road and river to the side of the hex it leaves by', async () => {
  const boot = activation(), surface = await boot.start(), fords: object[] = [];
  const from = 12, here = hexAt(from, 5);
  for (const [d] of DIRECTIONS.entries()) {
    const there = neighbor(here, d), to = tileIndex(there, 5, 5), back = (d + 3) % 6;
    const side = (dir: number) => ({ road: 1 << dir, river: 1 << dir });
    const tiles = Array.from({ length: 25 }, (_, i) => tile(i === from ? side(d) : i === to ? side(back) : {}));
    surface.draw(frame(surface, land(tiles, { width: 5, height: 5 })));
    // The board counts sides clockwise from the east, a sixth of a turn each.
    const a = hexToPixel(here, 36), b = hexToPixel(there, 36), clockwise = (Math.round(Math.atan2(b.y - a.y, b.x - a.x) / (Math.PI / 3)) + 6) % 6;
    const sight = sent(boot.map.update), roads = [...boot.map.update_roads.mock.lastCall![0] as Uint8Array];
    expect([sight.tiles[from][2], roads[from]], `direction ${d}`).toEqual([1 << clockwise, 1 << clockwise]);
    expect([sight.tiles[to][2], roads[to]], `back from ${d}`).toEqual([1 << (clockwise + 3) % 6, 1 << (clockwise + 3) % 6]);
    fords.push({ direction: d, from, land: sight, roads });
  }
  // The renderer's own test (board/bridges.rs) reads these: one bridge for each.
  await expect(JSON.stringify(fords) + '\n').toMatchFileSnapshot('../../../crates/render/tests/fixtures/board-fords.json');
  surface.dispose();
});

it('names the sides of a country where its border is drawn, and none on unexplored land', async () => {
  const boot = activation(), surface = await boot.start();
  // An owner's two hexes in a row, then another's, one nobody owns and one the seat has not explored.
  surface.draw(frame(surface, land([tile({ owner: 1 }), tile({ owner: 1 }), tile({ owner: 2 }), tile({ owner: null }), tile({ owner: 1, explored: false })])));
  expect([...boot.map.update_borders.mock.lastCall![0] as Uint8Array]).toEqual([0b111110, 0b110111, 0b111111, 0, 0]);
  surface.dispose();
});

it('moves a clearing with the line when a claim is shown, not before', async () => {
  const boot = activation(), surface = await boot.start();
  const view = land([tile({ owner: 1 }), tile({ owner: 1 })]);
  const held = { sig: 'claim', owner: new Map([[1, null]]), towns: new Set(), walls: new Set(), pop: new Map(), era: new Map(), cityOwner: new Map(), unscored: new Set(), resources: new Set() };
  // A mine may turn for the new line, so the page asks again where it stands, once the works are set out.
  boot.map.work_sides.mockImplementation(() => new Float32Array(boot.map.update_borders.mock.calls.length > 1 ? [1, 0, 20, 17] : [1, 20, 0, 17]));
  const show = (more?: object) => { const at = frame(surface, view, more); surface.draw(at); return at.workSides?.get(1); };
  expect(show({ moments: { hold: held } })).toEqual({ x: 20, y: 0, reach: 17 });
  const last = () => [...boot.map.update_borders.mock.lastCall![0] as Uint8Array];
  expect(last()).toEqual([0b111111, 0]);
  expect(show()).toEqual({ x: 0, y: 20, reach: 17 });
  expect(last()).toEqual([0b111110, 0b110111]);
  const [ready, asked] = [boot.map.get_ready, boot.map.work_sides].map((f) => f.mock.invocationCallOrder.at(-1)!);
  expect(asked).toBeGreaterThan(ready!);
  const times = boot.map.work_sides.mock.calls.length;
  show();
  expect(boot.map.update_borders).toHaveBeenCalledTimes(2);
  expect(boot.map.work_sides).toHaveBeenCalledTimes(times);
  surface.dispose();
});

it('turns the engine\'s road directions into the map\'s edges', async () => {
  const boot = activation(), surface = await boot.start();
  surface.draw(frame(surface, land([1, 2, 4, 8, 16, 32].map((road) => tile({ road })))));
  expect([...boot.map.update_roads.mock.lastCall![0]]).toEqual([1, 32, 16, 8, 4, 2]);
  surface.dispose();
});

it('names the units once a view, places them every frame, and publishes only the ones the renderer took', async () => {
  const boot = activation(), surface = await boot.start();
  const view = land(undefined, { units: [1, 2].map((id) => ({ id, kind: 'Spearman', owner: 0, pos: { q: id, r: 0 }, hp: 100, military: true })) });
  boot.map.pose_units.mockReturnValue(Uint32Array.of(2));
  let input!: RenderInput;
  for (let i = 0; i < 3; i++) surface.draw(input = frame(surface, view));
  expect(boot.map.update_units).toHaveBeenCalledOnce();
  expect(sent(boot.map.update_units)[1].map((u: { id: number }) => u.id)).toEqual([1, 2]);
  expect(boot.map.pose_units).toHaveBeenCalledTimes(3);
  expect([...input.modeledUnits!.keys()]).toEqual([2]);
  surface.dispose();
});

it('fetches each model once, stands towns as pictures until theirs is in, and keeps going without one that fails', async () => {
  const wait = pending(), warn = vi.spyOn(console, 'warn').mockImplementation(() => {}), asked: string[] = [];
  const boot = activation(async (name) => { asked.push(name); await wait.wait; if (name === 'unit-foot') throw new Error('404'); return { 'manifest.json': new Uint8Array(1) }; });
  const missing = new Set(['town-ancient-town', 'unit-foot']);
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); boot.map.towns.mockReturnValue(Uint32Array.of(0)); });
  const surface = await boot.start(), view = land(undefined, { cities: [{ id: 10, pos: { q: 0, r: 0 }, visible: true, population: 1, owner: 0 }] });
  const input = frame(surface, view);
  surface.draw(input); surface.draw(input);
  expect(asked).toEqual(['town-ancient-town', 'unit-foot']);
  expect(input.modeledCities?.size).toBe(0);
  wait.finish();
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  surface.draw(input);
  expect(boot.map.install_pack).toHaveBeenCalledOnce();
  expect([...input.modeledCities!]).toEqual([0]);
  await vi.waitFor(() => expect(warn).toHaveBeenCalledOnce());
  surface.draw(frame(surface, land()));
  expect(asked).toHaveLength(2);
  surface.dispose();
});

it('is complete once the GPU has finished a frame with every solid piece in it', async () => {
  const wait = pending(), boot = activation(async (name) => { await wait.wait; if (name === 'unit-foot') throw new Error('404'); return {}; });
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const missing = new Set(['trees', 'unit-foot']);
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); });
  const surface = await boot.start(), input = frame(surface, land()), draw = () => { surface.draw(input); return surface.complete(); };
  boot.map.has_pending_frame.mockReturnValue(false);
  expect([draw(), draw(), draw()]).toEqual([false, false, false]);
  wait.finish();
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  boot.map.has_pending_frame.mockReturnValue(true);
  boot.map.painting.mockReturnValue(true);
  expect(draw()).toBe(false);
  boot.map.painting.mockReturnValue(false);
  expect(draw()).toBe(false);
  boot.map.has_pending_frame.mockReturnValue(false);
  expect(surface.complete()).toBe(true);
  // On a slow GPU that always has one more to do, taking the third frame says the first is done.
  boot.map.has_pending_frame.mockReturnValue(true);
  expect([surface.complete(), draw(), draw()]).toEqual([false, false, true]);
  surface.dispose();
});

it('works out a new map a little each frame before it shows it, and keeps the last picture up while a big turn takes longer than a frame', async () => {
  const wait = pending(), warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
  const boot = activation(async (name) => { await wait.wait; if (name === 'wonders') throw new Error('404'); return {}; }), surface = await boot.start();
  const missing = new Set(['trees', 'works', 'wonders']), first = frame(surface, land());
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); });
  // The works and the wonders shape the land, so it waits for them.
  expect(surface.draw(first)).toBe('defer');
  expect(boot.map.get_ready).not.toHaveBeenCalled();
  wait.finish();
  await vi.waitFor(() => expect(warn).toHaveBeenCalled());
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  const steps = [false, false, false, true];
  boot.map.get_ready.mockImplementation(() => { now += 5; return steps.shift() ?? false; });
  expect([surface.draw(first), surface.draw(first)]).toEqual(['defer', true]);
  expect(boot.map.get_ready).toHaveBeenCalledTimes(4);
  expect(boot.map.update).toHaveBeenCalledOnce();
  expect(boot.map.draw_view).toHaveBeenCalledOnce();
  // A small change is drawn within its first frame.
  steps.push(true);
  expect(surface.draw(frame(surface, land(undefined, { turn: 2 })))).toBe(true);
  expect(surface.board.waiting).toBe(false);
  // An ordinary turn is worked out within one frame and drawn in the next.
  steps.push(false, true);
  const turn = frame(surface, land(undefined, { turn: 2 }));
  boot.map.get_ready.mockClear(); boot.map.draw_view.mockClear();
  expect(surface.draw(turn)).toBe('defer');
  expect(surface.board.waiting).toBe(true);
  expect(boot.map.draw_view).not.toHaveBeenCalled();
  expect(surface.draw(turn)).toBe(true);
  expect(surface.board.waiting).toBe(false);
  expect(boot.map.get_ready).toHaveBeenCalledTimes(2);
  // The whole map found at once is not: nothing of the picture or the view changes until it is.
  steps.push(...Array<boolean>(4).fill(false), true);
  const big = frame(surface, land(undefined, { turn: 3 }));
  const view = vi.spyOn(boot.map, 'set_view'); boot.map.draw_view.mockClear();
  expect(surface.draw(big)).toBe('defer');
  expect(view).not.toHaveBeenCalled();
  expect(boot.map.draw_view).not.toHaveBeenCalled();
  expect(surface.board.waiting).toBe(true);
  expect(surface.draw(big)).toBe('defer');
  expect(surface.draw(big)).toBe(true);
  expect(surface.board.waiting).toBe(false);
  expect(surface.draw(frame(surface, land(undefined, { me: 1 })))).toBe('defer');
  surface.dispose();
});

it('keeps the painting of a built wonder until its pack is in, and says nothing of the land under one nobody has explored', async () => {
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const missing = new Set(['landmark-maribdam', 'landmark-fab18']), boot = activation(async (name) => { if (name === 'landmark-fab18') throw new Error('404'); return {}; });
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); });
  boot.map.landmarks.mockImplementation(() => Uint32Array.from(missing.has('landmark-maribdam') ? [] : [1]));
  boot.map.works.mockReturnValue(Uint32Array.of(5));
  const built = (building: string) => ({ building, city: 3, of: 1 }), dark = tile({ explored: false, visible: false, terrain: 'Mountain', river: 1, landmark: built('Fab18') });
  const surface = await boot.start(), input = frame(surface, land([tile(), tile({ visible: false, landmark: built('MaribDam') }), dark, tile(), tile(), tile()]));
  expect(surface.draw(input)).toBe(true);
  expect(sent(boot.map.update_landmarks)).toEqual([0, [[1, 'MaribDam'], [2, 'Fab18']]]);
  expect(sent(boot.map.update).tiles.slice(1, 3)).toEqual([['Grassland', false, 0], null]);
  expect([...input.modeledLandmarks!]).toEqual([]);
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalledTimes(2));
  expect(surface.draw(input)).toBe(true);
  // The one whose pack failed stays painted. A field last seen under the other is gone.
  expect([...input.modeledLandmarks!]).toEqual([1]);
  expect([...input.modeledImprovements!]).toEqual([5, 1]);
  expect(boot.map.update_landmarks).toHaveBeenCalledOnce();
  surface.dispose();
});

it('takes in one pack a frame, those that shape the land first, and waits for none that is missing', async () => {
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const missing = new Set(['trees', 'unit-foot', 'wonders', 'works']), boot = activation(async (name) => { if (name === 'works') throw new Error('404'); return {}; });
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); });
  const surface = await boot.start(), input = frame(surface, land());
  expect(surface.draw(input)).toBe('defer');
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalledTimes(4));
  for (const [i, name] of ['wonders', 'trees', 'unit-foot'].entries()) {
    expect(surface.draw(input)).toBe(true);
    expect(boot.map.install_pack.mock.calls.map(([n]) => n)).toHaveLength(i + 1);
    expect(boot.map.install_pack).toHaveBeenLastCalledWith(name, {});
  }
  // The one that failed holds nothing up, and the picture counts as whole without it.
  expect(surface.draw(input)).toBe(true);
  boot.map.has_pending_frame.mockReturnValue(false);
  expect(surface.complete()).toBe(true);
  surface.dispose();
});

/** A board that wants these packs, on a clock of our own. `asked` counts how often each was asked for, and `down` holds the ones that fail. */
async function shaky(names: string[], down: Set<string>) {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {}), missing = new Set(names), asked: Record<string, number> = {};
  const boot = activation(async (name) => { asked[name] = (asked[name] ?? 0) + 1; if (down.has(name)) throw new Error('Failed to fetch'); return {}; });
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); });
  boot.map.pose_units.mockImplementation(() => missing.has('unit-foot') ? new Uint32Array() : Uint32Array.of(3));
  const surface = await boot.start(), unit = { id: 3, owner: 0, kind: 'Archer', pos: { q: 1, r: 0 }, military: true, hp: 100, created_turn: 1 };
  const input = frame(surface, land(undefined, { units: [unit] }));
  return { ...boot, warn, surface, input, asked };
}

it('asks again for a pack that failed, and takes it in when it comes', async () => {
  const down = new Set(['unit-foot', 'trees']), { surface, input, asked, redraw, map } = await shaky(['unit-foot', 'trees'], down);
  expect(surface.draw(input)).toBe(true);
  await vi.advanceTimersByTimeAsync(0);
  expect(surface.draw(input)).toBe(true);
  // Meanwhile the unit and the woods are painted, and the picture counts as whole.
  expect([[...input.modeledUnits!.keys()], [...input.paintedUnits!.keys()], input.paintedWoods]).toEqual([[], [3], true]);
  map.has_pending_frame.mockReturnValue(false);
  expect(surface.complete()).toBe(true);
  down.clear();
  await vi.advanceTimersByTimeAsync(1900);
  expect(asked).toEqual({ 'unit-foot': 1, trees: 1 });
  redraw.mockClear();
  await vi.advanceTimersByTimeAsync(200);
  expect(asked).toEqual({ 'unit-foot': 2, trees: 2 });
  expect(redraw).toHaveBeenCalled();
  for (let i = 0; i < 2; i++) expect(surface.draw(input)).toBe(true);
  expect(map.install_pack).toHaveBeenCalledTimes(2);
  expect([[...input.modeledUnits!.keys()], input.paintedUnits, input.paintedWoods]).toEqual([[3], undefined, false]);
  await vi.advanceTimersByTimeAsync(3_600_000);
  expect(asked).toEqual({ 'unit-foot': 2, trees: 2 });
  surface.dispose();
});

it('stops asking for a pack that never comes, but for once each time the page comes back, and not at all once 3D is left', async () => {
  const { surface, input, asked, warn, window, document } = await shaky(['works'], new Set(['works']));
  expect(surface.draw(input)).toBe('defer');
  await vi.advanceTimersByTimeAsync(0);
  expect(surface.draw(input)).toBe(true);
  await vi.advanceTimersByTimeAsync(3_600_000);
  expect(asked.works).toBe(5);
  expect(surface.draw(frame(surface, land()))).toBe(true);
  await vi.advanceTimersByTimeAsync(3_600_000);
  expect(asked.works).toBe(5);
  window.dispatchEvent(new Event('online'));
  await vi.advanceTimersByTimeAsync(3_600_000);
  expect(asked.works).toBe(6);
  document.visibilityState = 'hidden';
  document.dispatchEvent(new Event('visibilitychange'));
  await vi.advanceTimersByTimeAsync(0);
  expect(asked.works).toBe(6);
  document.visibilityState = 'visible';
  document.dispatchEvent(new Event('visibilitychange'));
  await vi.advanceTimersByTimeAsync(0);
  expect(asked.works).toBe(7);
  expect(warn).toHaveBeenCalledOnce();
  surface.dispose();
  window.dispatchEvent(new Event('online'));
  document.dispatchEvent(new Event('visibilitychange'));
  await vi.advanceTimersByTimeAsync(3_600_000);
  expect(asked.works).toBe(7);
});

it('drops a wait for a pack when 3D is left', async () => {
  const { surface, input, asked } = await shaky(['trees'], new Set(['trees']));
  expect(surface.draw(input)).toBe(true);
  await vi.advanceTimersByTimeAsync(0);
  expect(vi.getTimerCount()).toBe(1);
  surface.dispose();
  expect(vi.getTimerCount()).toBe(0);
  expect(asked.trees).toBe(1);
});

it('shows the land without the packs that shape it when they do not come', async () => {
  const boot = activation(() => new Promise(() => {})), surface = await boot.start(), input = frame(surface, land());
  boot.map.packs_wanted.mockReturnValue(['works']);
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  expect(surface.draw(input)).toBe('defer');
  now += 3900;
  expect(surface.draw(input)).toBe('defer');
  now += 200;
  expect(surface.draw(input)).toBe(true);
  expect(surface.complete()).toBe(false);
  surface.dispose();
});

it('paints no ruin while its solid piece is still on its way, however late the land showed, but does when that fails or takes too long', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const begin = async () => {
    const asks: { come: (files: object) => void; fail: (why: Error) => void }[] = [];
    const boot = activation(() => new Promise((resolve, reject) => { asks.push({ come: resolve as (files: object) => void, fail: reject }); }));
    let now = 1000;
    vi.spyOn(performance, 'now').mockImplementation(() => now);
    boot.map.packs_wanted.mockReturnValue(['works']);
    boot.map.install_pack.mockImplementation(() => { boot.map.packs_wanted.mockReturnValue([]); boot.map.works.mockReturnValue(Uint32Array.of(3)); });
    const surface = await boot.start();
    expect(surface.draw(frame(surface, land()))).toBe('defer');
    now += 4100;
    expect(surface.draw(frame(surface, land()))).toBe(true);
    // The land shows, and only now is a ruin found.
    const found = frame(surface, land());
    expect(surface.draw(found)).toBe(true);
    expect([found.ruinsOnTheirWay, found.modeledImprovements!.size]).toEqual([true, 0]);
    return { ...boot, surface, found, asks };
  };
  const slow = await begin();
  slow.asks[0].come({});
  await vi.advanceTimersByTimeAsync(0);
  expect(slow.surface.draw(slow.found)).toBe(true);
  expect([slow.found.ruinsOnTheirWay, [...slow.found.modeledImprovements!]]).toEqual([false, [3]]);
  slow.surface.dispose();

  const broken = await begin();
  broken.asks[0].fail(new Error('404'));
  await vi.advanceTimersByTimeAsync(0);
  expect(broken.surface.draw(broken.found)).toBe(true);
  expect(broken.found.ruinsOnTheirWay).toBe(false);
  // It is asked for again after two seconds. The painting stays until the piece is in.
  await vi.advanceTimersByTimeAsync(2100);
  expect(broken.asks.length).toBe(2);
  expect(broken.surface.draw(broken.found)).toBe(true);
  expect([broken.found.ruinsOnTheirWay, broken.found.modeledImprovements!.size]).toEqual([false, 0]);
  broken.asks[1].come({});
  await vi.advanceTimersByTimeAsync(0);
  expect(broken.surface.draw(broken.found)).toBe(true);
  expect([broken.found.ruinsOnTheirWay, [...broken.found.modeledImprovements!]]).toEqual([false, [3]]);
  broken.surface.dispose();

  const stuck = await begin();
  stuck.redraw.mockClear();
  await vi.advanceTimersByTimeAsync(19_900);
  expect(stuck.redraw).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(200);
  expect(stuck.redraw).toHaveBeenCalled();
  expect(stuck.surface.draw(stuck.found)).toBe(true);
  expect(stuck.found.ruinsOnTheirWay).toBe(false);
  stuck.surface.dispose();
});

it('has the browser hold the packs a seat will probably need, one at a time once the others are in, and installs none of them', async () => {
  const boot = activation(), wait = pending(), later: ReturnType<typeof pending>[] = [], missing = new Set(['trees']);
  const hold = vi.fn((_name: string) => { const w = pending(); later.push(w); return w.wait; });
  boot.map.packs_wanted.mockImplementation(() => [...missing]);
  boot.map.install_pack.mockImplementation((name: string) => { missing.delete(name); });
  boot.map.packs_ahead.mockReturnValue(['landmark-maribdam', 'town-rome-2']);
  const surface = await createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, boot.lost, boot.owner.signal, { runtime: { load: boot.load as never, wasm: './assets/legatum_map_bg-1.wasm' }, pack: async () => { await wait.wait; return {}; }, hold, redraw: boot.redraw });
  const turn = frame(surface, land());
  expect(surface.draw(turn)).toBe(true);
  expect(hold).not.toHaveBeenCalled();
  wait.finish();
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  surface.draw(turn); surface.draw(turn);
  expect(hold.mock.calls.map(([name]) => name)).toEqual(['landmark-maribdam']);
  later[0]!.finish();
  await vi.waitFor(() => expect(hold).toHaveBeenCalledTimes(2));
  later[1]!.finish();
  await Promise.resolve();
  surface.draw(turn);
  expect(hold.mock.calls.map(([name]) => name)).toEqual(['landmark-maribdam', 'town-rome-2']);
  expect(boot.map.install_pack.mock.calls.map(([name]) => name)).toEqual(['trees']);
  surface.dispose();
});

it('asks for each file of a pack by its sum, so that no browser serves an old picture for a new mesh', async () => {
  const boot = activation(), asked: string[] = [];
  vi.stubGlobal('createImageBitmap', async () => ({ close() {} }));
  vi.stubGlobal('fetch', async ({ pathname, search }: URL) => {
    asked.push(pathname.split('/').slice(-2).join('/') + search);
    return new Response(pathname.endsWith('.json') ? JSON.stringify({ sha256: { 'mesh.v': 'a'.repeat(64), 'paint.webp': 'b'.repeat(64) } }) : new Uint8Array(2));
  });
  boot.map.packs_wanted.mockReturnValueOnce(['trees']);
  boot.map.packs_ahead.mockReturnValue(['works']);
  const surface = await createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, boot.lost, boot.owner.signal, { redraw: boot.redraw, runtime: { load: boot.load as never, wasm: './assets/legatum_map_bg-1.wasm' } });
  const files = (name: string) => [`${name}/manifest.json`, `${name}/mesh.v?v=${'a'.repeat(16)}`, `${name}/paint.webp?v=${'b'.repeat(16)}`];
  surface.draw(frame(surface, land()));
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  expect(asked).toEqual(files('trees'));
  // One fetched ahead must have the same addresses, or it is fetched twice.
  surface.draw(frame(surface, land()));
  await vi.waitFor(() => expect(asked).toEqual([...files('trees'), ...files('works')]));
  surface.dispose();
});

it('fetches the files a pack lists, its pictures unpacked with their numbers as they are', async () => {
  const boot = activation(), asked: string[] = [], picture = { width: 8 }, unpack = vi.fn(async () => picture);
  vi.stubGlobal('createImageBitmap', unpack);
  vi.stubGlobal('fetch', async (url: URL) => {
    asked.push(url.pathname);
    return new Response(url.pathname.endsWith('.json') ? JSON.stringify({ sha256: { 'mesh.v': '', 'paint.webp': '' } }) : new Uint8Array(2));
  });
  boot.map.packs_wanted.mockReturnValueOnce(['trees']);
  const surface = await createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, boot.lost, boot.owner.signal, { redraw: boot.redraw, runtime: { load: boot.load as never, wasm: './assets/legatum_map_bg-1.wasm' } });
  surface.draw(frame(surface, land()));
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  surface.draw(frame(surface, land()));
  expect(asked).toEqual(['manifest.json', 'mesh.v', 'paint.webp'].map((f) => '/play/map-gpu/board/trees/' + f));
  expect(unpack).toHaveBeenCalledExactlyOnceWith(expect.anything(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
  const [name, files] = boot.map.install_pack.mock.lastCall!;
  expect(name).toBe('trees');
  expect(Object.keys(files)).toEqual(['manifest.json', 'mesh.v', 'paint.webp']);
  expect(files['paint.webp']).toBe(picture);
  surface.dispose();
});

it('asks for the finer models of a near town only once a picture is up, and draws without them', async () => {
  const slow = pending(), asked: string[] = [];
  const boot = activation(async (name) => { asked.push(name); if (name.endsWith('-close')) await slow.wait; return {}; });
  boot.map.packs_wanted.mockReturnValueOnce(['town-ancient']);
  boot.map.packs_close.mockReturnValue(['town-ancient-close']);
  boot.map.draw_view.mockImplementation(() => { expect(asked).not.toContain('town-ancient-close'); return true; });
  const surface = await boot.start();
  surface.draw(frame(surface, land()));
  expect(boot.map.draw_view).toHaveBeenCalledOnce();
  expect(asked).toEqual(['town-ancient', 'town-ancient-close']);
  // Later frames neither wait for it nor ask again.
  boot.map.draw_view.mockImplementation(() => true);
  surface.draw(frame(surface, land()));
  expect(boot.map.draw_view).toHaveBeenCalledTimes(2);
  expect(asked).toHaveLength(2);
  slow.finish();
  await vi.waitFor(() => { surface.draw(frame(surface, land())); expect(boot.map.install_pack).toHaveBeenCalledWith('town-ancient-close', {}); });
  surface.dispose();
});

it('asks for the finer models of a near unit only once a picture is up, and draws without them', async () => {
  const slow = pending(), asked: string[] = [];
  const boot = activation(async (name) => { asked.push(name); if (name.endsWith('-close')) await slow.wait; return {}; });
  boot.map.packs_wanted.mockReturnValueOnce(['unit-foot']);
  boot.map.packs_close.mockReturnValue(['unit-foot-close']);
  boot.map.draw_view.mockImplementation(() => { expect(asked).not.toContain('unit-foot-close'); return true; });
  const surface = await boot.start();
  surface.draw(frame(surface, land()));
  expect(boot.map.draw_view).toHaveBeenCalledOnce();
  expect(asked).toEqual(['unit-foot', 'unit-foot-close']);
  // Later frames neither wait for it nor ask again.
  boot.map.draw_view.mockImplementation(() => true);
  surface.draw(frame(surface, land()));
  expect(boot.map.draw_view).toHaveBeenCalledTimes(2);
  expect(asked).toHaveLength(2);
  slow.finish();
  await vi.waitFor(() => { surface.draw(frame(surface, land())); expect(boot.map.install_pack).toHaveBeenCalledWith('unit-foot-close', {}); });
  surface.dispose();
});

it('asks again for the finer models of a unit that the renderer has let go of, and once more after a failed download', async () => {
  const asked: string[] = [], close = 'unit-foot-close';
  const boot = activation(async (name) => { asked.push(name); if (asked.length === 1) throw new Error('offline'); return {}; });
  const surface = await boot.start(), drawn = () => surface.draw(frame(surface, land()));
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  drawn();
  expect(asked).toEqual([]);
  boot.map.packs_close.mockReturnValue([close]);
  // As the renderer does, at once and not in its next picture (`nothing_is_asked_for_twice_nor_for_the_seat_before` in close_units.rs).
  boot.map.install_pack.mockImplementation(() => { boot.map.packs_close.mockReturnValue([]); });
  drawn();
  // It failed, and the map goes on without it.
  await vi.waitFor(() => expect(console.warn).toHaveBeenCalledOnce());
  expect(drawn()).toBe(true);
  expect(asked).toEqual([close]);
  window.dispatchEvent(new Event('online'));
  await vi.waitFor(() => { drawn(); expect(boot.map.install_pack).toHaveBeenCalledOnce(); });
  drawn();
  expect(asked).toEqual([close, close]);
  boot.map.packs_close.mockReturnValue([close]);
  await vi.waitFor(() => { drawn(); expect(boot.map.install_pack).toHaveBeenCalledTimes(2); });
  expect(asked).toHaveLength(3);
  surface.dispose();
});

it('installs what the map needs before what only makes it finer, even if that came first', async () => {
  const slow = pending(), asked: string[] = [];
  const boot = activation(async (name) => { asked.push(name); await slow.wait; return {}; });
  const surface = await boot.start();
  boot.map.packs_close.mockReturnValue(['unit-foot-close']);
  surface.draw(frame(surface, land()));
  boot.map.packs_wanted.mockReturnValue(['unit-tank']);
  surface.draw(frame(surface, land()));
  expect(asked).toEqual(['unit-foot-close', 'unit-tank']);
  slow.finish();
  await new Promise((done) => setTimeout(done));
  surface.draw(frame(surface, land()));
  surface.draw(frame(surface, land()));
  expect(boot.map.install_pack.mock.calls.map(([name]) => name).slice(0, 2)).toEqual(['unit-tank', 'unit-foot-close']);
  surface.dispose();
});

/** A pack with one picture, which counts how often it is given back. */
const pictured = () => { const close = vi.fn(); return { close, files: { 'mesh.v': new Uint8Array(1), 'paint.webp': { close } as unknown as ImageBitmap } }; };

it('fetches what the seat already knows it needs while the renderer starts, and asks for none of it twice', async () => {
  const pack = vi.fn<Pack>(async () => ({})), boot = activation(pack), opening = pending();
  boot.open.mockImplementationOnce(async () => { await opening.wait; return boot.map; });
  boot.map.packs_wanted.mockReturnValue(['cliff', 'trees', 'tufts', 'unit-foot', 'wonders', 'works']);
  const view = land([tile({ wonder: 'Uluru' }), tile({ terrain: 'Mountains' })]), asked = () => pack.mock.calls.map(([name]) => name);
  const starting = boot.start('high', view);
  await vi.waitFor(() => expect(boot.open).toHaveBeenCalled());
  expect(asked()).toEqual(['works', 'trees', 'tufts', 'wonders']);
  opening.finish();
  const surface = await starting;
  for (let n = 0; n < 8; n++) { surface.draw(frame(surface, view)); await new Promise((next) => setImmediate(next)); }
  expect(asked().slice(4)).toEqual(['cliff', 'unit-foot']);
  expect(boot.map.install_pack).toHaveBeenCalledTimes(6);
  surface.dispose();
});

it('fetches ahead no wonders the seat has not seen, no land for a view of water, and nothing when the browser saves data', async () => {
  const pack = vi.fn<Pack>(async () => ({})), boot = activation(pack);
  const view = land([tile(), { explored: false, wonder: 'Uluru', terrain: 'Mountains' }]);
  (await boot.start('high', view)).dispose();
  expect(pack.mock.calls.map(([name]) => name)).toEqual(['works', 'trees', 'tufts']);
  pack.mockClear();
  (await boot.start('high', land([tile({ terrain: 'Ocean' }), tile({ terrain: 'Coast' }), { explored: false, terrain: 'Plains' }]))).dispose();
  expect(pack).not.toHaveBeenCalled();
  (await boot.start('high', land([tile({ terrain: 'Coast', wonder: 'GreatBarrierReef' })]))).dispose();
  expect(pack.mock.calls.map(([name]) => name)).toEqual(['wonders']);
  pack.mockClear();
  vi.stubGlobal('navigator', { gpu: {}, connection: { saveData: true } });
  (await boot.start('high', view)).dispose();
  expect(pack).not.toHaveBeenCalled();
});

it.each(['come', 'still on their way'])('gives back the pictures it fetched ahead when the map closes before it opens, if they have %s', async (when) => {
  const all: ReturnType<typeof pictured>[] = [], slow = pending(), opening = pending();
  const boot = activation(async () => { const one = pictured(); all.push(one); if (when !== 'come') await slow.wait; return one.files; });
  boot.open.mockImplementationOnce(async () => { await opening.wait; return boot.map; });
  const starting = boot.start('high', land());
  await vi.waitFor(() => expect(boot.open).toHaveBeenCalled());
  boot.owner.abort();
  slow.finish();
  opening.finish();
  await expect(starting).rejects.toMatchObject({ name: 'AbortError' });
  await vi.waitFor(() => expect(all.map((one) => one.close.mock.calls.length)).toEqual([1, 1, 1]));
});

it('gives back the pictures of packs it never installed when 3D is left, and the page of marks', async () => {
  const waiting = pictured(), late = pictured(), slow = pending();
  const boot = activation(async (name) => { if (name === 'late') { await slow.wait; return late.files; } return waiting.files; });
  boot.map.packs_wanted.mockReturnValue(['waiting', 'late']);
  const surface = await boot.start();
  surface.draw(frame(surface, land()));
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  expect(waiting.close).not.toHaveBeenCalled();
  surface.dispose();
  expect(waiting.close).toHaveBeenCalledOnce();
  expect(pageGone).toHaveBeenCalledOnce();
  slow.finish();
  await vi.waitFor(() => expect(late.close).toHaveBeenCalledOnce());
  expect(boot.map.install_pack).not.toHaveBeenCalled();
});

it('gives back the pictures of a pack the renderer refuses', async () => {
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const bad = pictured(), boot = activation(async () => bad.files), surface = await boot.start();
  boot.map.packs_wanted.mockReturnValue(['bad']);
  boot.map.install_pack.mockImplementation(() => { throw 'Invalid pack'; });
  surface.draw(frame(surface, land()));
  await vi.waitFor(() => expect(boot.redraw).toHaveBeenCalled());
  surface.draw(frame(surface, land()));
  expect(boot.map.install_pack).toHaveBeenCalledOnce();
  expect(bad.close).toHaveBeenCalledOnce();
  surface.dispose();
});

it('gives back the pictures of a pack with a file missing, the ones still on their way too', async () => {
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  const boot = activation(), slow = pending(), close = vi.fn();
  vi.stubGlobal('createImageBitmap', async () => ({ close }));
  vi.stubGlobal('fetch', async ({ pathname }: URL) => {
    if (pathname.endsWith('late.webp')) await slow.wait;
    if (pathname.endsWith('mesh.v')) return new Response(null, { status: 404 });
    return new Response(pathname.endsWith('.json') ? JSON.stringify({ sha256: { 'paint.webp': '', 'mesh.v': '', 'late.webp': '' } }) : new Uint8Array(2));
  });
  boot.map.packs_wanted.mockReturnValue(['trees']);
  const surface = await createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, boot.lost, boot.owner.signal, { redraw: boot.redraw, runtime: { load: boot.load as never, wasm: './assets/legatum_map_bg-1.wasm' } });
  surface.draw(frame(surface, land()));
  await vi.waitFor(() => expect(close).toHaveBeenCalledOnce());
  slow.finish();
  await vi.waitFor(() => expect(close).toHaveBeenCalledTimes(2));
  surface.dispose();
});

it('starts over after a rejected upload, and draws nothing of the view it could not send', async () => {
  const boot = activation(), surface = await boot.start(), view = land();
  boot.map.update_cities.mockImplementationOnce(() => { throw 'Invalid city'; });
  expect(() => surface.draw(frame(surface, view))).toThrow();
  expect(boot.map.draw_view).not.toHaveBeenCalled();
  expect(surface.draw(frame(surface, view))).toBe(true);
  expect(boot.map.update).toHaveBeenCalledTimes(2);
  surface.dispose();
});

it('lets go of the pages of marks for another seat, and gives up 3D when one painted between frames fails', async () => {
  const { start, lost } = activation(), surface = await start();
  surface.draw(frame(surface, land()));
  pagesForgot.mockClear();
  surface.draw(frame(surface, land()));
  expect(pagesForgot).not.toHaveBeenCalled();
  surface.draw(frame(surface, land(undefined, { me: 1, players: [{ id: 1, team: 1, faction: 'Rome', era: 1 }] })));
  expect(pagesForgot).toHaveBeenCalledTimes(1);
  pageFails.with(new Error('No page'));
  expect(lost).toHaveBeenCalledWith('Error: No page');
  lost.mockClear();
  const late = pageFails.with;
  surface.dispose();
  late(new Error('No page'));
  expect(lost).not.toHaveBeenCalled();
});

it('only renews ambient frames for the last presented view and skips hidden time', async () => {
  const boot = activation(), surface = await boot.start(), view = land();
  boot.map.ambient.mockReturnValue(8);
  surface.draw(frame(surface, view));
  expect(surface.board.ambient).toBe(8);
  boot.map.ambient.mockReturnValue(0);
  boot.map.draw_view.mockReturnValueOnce(false);
  expect(surface.draw(frame(surface, view))).toBe('defer');
  expect(surface.board.ambient).toBe(8);
  boot.document.visibilityState = 'hidden';
  document.dispatchEvent(new Event('visibilitychange'));
  boot.document.visibilityState = 'visible';
  surface.draw(frame(surface, view, { time: 65000 }));
  expect(boot.map.draw_view).toHaveBeenLastCalledWith(1440, 900, 4);
  expect(surface.board.ambient).toBe(0);
  boot.map.ambient.mockReturnValue(8);
  surface.draw(frame(surface, view, { reducedMotion: true }));
  expect(surface.board.ambient).toBe(0);
  surface.dispose();
});

it('draws again at once while something new rises, and lets nothing settle in an earlier turn', async () => {
  const boot = activation(), surface = await boot.start(), turn = (n: number) => land(undefined, { turn: n });
  const draw = (n: number) => { boot.redraw.mockClear(); surface.draw(frame(surface, turn(n))); return boot.redraw.mock.calls.length; };
  expect(draw(4)).toBe(0);
  boot.map.rising.mockReturnValue(true);
  expect(draw(5)).toBe(1);
  boot.map.rising.mockReturnValue(false);
  expect(draw(5)).toBe(0);
  expect(boot.map.look_away).not.toHaveBeenCalled();
  draw(3);
  expect(boot.map.look_away).toHaveBeenCalledOnce();
  surface.dispose();
});

it('works out a mountain range that turned out of view in small steps before the next picture', async () => {
  const boot = activation(), surface = await boot.start(), input = frame(surface, land());
  boot.map.turn_range.mockReturnValueOnce(true);
  expect(surface.draw(input)).toBe(true);
  expect(boot.redraw).toHaveBeenCalled();
  // The last picture stays up until the land is ready.
  boot.map.get_ready.mockReturnValueOnce(false).mockReturnValue(true);
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now += 20);
  expect(surface.draw(input)).toBe('defer');
  expect(boot.map.draw_view).toHaveBeenCalledOnce();
  surface.dispose();
});

it('stops the clock with reduced motion, and holds both layers while the GPU is full', async () => {
  const boot = activation(), surface = await boot.start(), view = land();
  surface.draw(frame(surface, view));
  surface.draw(frame(surface, view, { reducedMotion: true }));
  expect(boot.map.draw_view.mock.calls).toEqual([[1440, 900, 4], [1440, 900, 0]]);
  boot.map.busy.mockReturnValue(true);
  expect(surface.draw(frame(surface, land()))).toBe('defer');
  expect(boot.map.update).toHaveBeenCalledOnce();
  boot.map.busy.mockReturnValue(false);
  boot.map.draw_view.mockReturnValueOnce(false);
  const late = frame(surface, view);
  expect(surface.draw(late)).toBe('defer');
  expect(late.modeledUnits).toBeUndefined();
  surface.dispose();
  expect(surface.draw(late)).toBe(false);
});

it('waits five seconds for a GPU that finishes nothing, not counting time the page was hidden or asleep', async () => {
  const boot = activation(), surface = await boot.start(), input = frame(surface, land());
  let now = 1000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  const wait = (seconds: number) => { for (let i = 0; i < seconds * 10; i++) { now += 100; expect(surface.draw(input)).toBe('defer'); } };
  expect(surface.draw(input)).toBe(true);
  boot.map.busy.mockReturnValue(true);
  expect(surface.draw(input)).toBe('defer');
  wait(4.4);
  now += 600_000;
  expect(surface.draw(input)).toBe('defer');
  wait(0.1);
  now += 100;
  expect(() => surface.draw(input)).toThrow('WebGPU queue stopped responding');
  // A frame it finishes starts the count again.
  boot.map.busy.mockReturnValue(false);
  expect(surface.draw(input)).toBe(true);
  boot.map.busy.mockReturnValue(true);
  expect(surface.draw(input)).toBe('defer');
  wait(5);
  surface.dispose();
});

it('lays each painted ground once, tundra when this seat first knows some, and all again after a lost device', async () => {
  const boot = activation(), laid = () => boot.map.install_ground.mock.calls.splice(0).map(([name]) => name as string).sort();
  for (const kind of ['Plains', 'Grassland', 'Desert', 'Tundra']) paintings.add(kind);
  const see = (over: object) => land([tile({ terrain: 'Tundra', ...over })]);
  const surface = await boot.start();
  surface.draw(frame(surface, see({ explored: false })));
  expect(laid()).toEqual(['Desert', 'Grassland', 'Plains']);
  // The seat finds the tile, but its painting is still on its way.
  paintings.delete('Tundra');
  const found = see({ visible: false });
  surface.draw(frame(surface, found));
  expect(laid()).toEqual([]);
  paintings.add('Tundra');
  surface.draw(frame(surface, found));
  surface.draw(frame(surface, found));
  expect(laid()).toEqual(['Tundra']);
  boot.open.mock.calls[0]![1]('refused');
  expect(boot.lost).toHaveBeenCalledExactlyOnceWith('refused');
  surface.dispose();
  const next = await boot.start();
  next.draw(frame(next, found));
  expect(laid()).toEqual(['Desert', 'Grassland', 'Plains', 'Tundra']);
  next.dispose();
});

it('warmMapSurface waits for the film, pre-compiles explicit-layout startup shaders once via createRenderPipelineAsync, aborts cleanly, and skips on film timeout', async () => {
  activation();
  resetMapSurfaceWarmForTest();
  const createBindGroupLayout = vi.fn((d: unknown) => d);
  const createPipelineLayout = vi.fn((d: unknown) => d);
  const createShaderModule = vi.fn(() => ({}));
  const createRenderPipelineAsync = vi.fn(async (_: { layout: unknown; vertex: { entryPoint: string }; fragment?: { entryPoint: string } }) => ({}));
  const pushErrorScope = vi.fn();
  const popErrorScope = vi.fn(async () => null);
  const destroy = vi.fn();
  const requestDevice = vi.fn(async () => ({
    createBindGroupLayout,
    createPipelineLayout,
    createShaderModule,
    createRenderPipelineAsync,
    pushErrorScope,
    popErrorScope,
    destroy,
  }));
  vi.stubGlobal('navigator', { gpu: { requestAdapter: vi.fn(async () => ({ requestDevice })) } });

  let releaseFilm!: (ok: boolean) => void;
  const filmWait = new Promise<boolean>((r) => { releaseFilm = r; });
  const init = vi.fn(async () => {});
  const shaderSources = vi.fn(() => ['// ground', '// models', '// casters', '// halve', '// finish']);
  const load = vi.fn(async () => ({ default: init, open_map: vi.fn(), shader_sources: shaderSources }));
  const runtime = { load, wasm: './assets/legatum_map_bg-1.wasm' };

  // Aborting before the film finishes skips loading WASM and shaders entirely.
  const cancelled = new AbortController();
  const abortedRun = warmMapSurface(cancelled.signal, { idleMs: 0, waitFilm: () => filmWait, runtime });
  cancelled.abort();
  releaseFilm(true);
  await abortedRun;
  expect(load).not.toHaveBeenCalled();
  expect(createRenderPipelineAsync).not.toHaveBeenCalled();

  // Skipping when the opening film times out avoids competing on a slow connection (#3502).
  await warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => false, runtime });
  expect(load).not.toHaveBeenCalled();

  // Completing warm-up initializes WASM and compiles all 20 explicit-layout startup pipelines once; a second call is a no-op.
  // On High those of the finer copies follow. Nothing waits for them, and the device stays until they are done.
  const later: (() => void)[] = [];
  createRenderPipelineAsync.mockImplementation((d) =>
    (d.vertex.entryPoint.startsWith('growing') ? new Promise((done) => later.push(() => done({}))) : Promise.resolve({})));
  await warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, runtime });
  expect(destroy).not.toHaveBeenCalled();
  await vi.waitFor(() => { later.splice(0).forEach((done) => done()); expect(destroy).toHaveBeenCalledOnce(); });
  expect(createRenderPipelineAsync.mock.calls.slice(20).map(([d]) => d.vertex.entryPoint))
    .toEqual(['growing_still', 'growing_still_sun', 'growing_simply', 'growing', 'growing']);
  createRenderPipelineAsync.mockImplementation(async () => ({}));
  await warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, runtime });
  expect(load).toHaveBeenCalledTimes(1);
  expect(init).toHaveBeenCalledTimes(1);
  expect(createBindGroupLayout).toHaveBeenCalledTimes(12);
  expect(createPipelineLayout).toHaveBeenCalledTimes(8);
  expect(createRenderPipelineAsync).toHaveBeenCalledTimes(25);
  // The layouts are those of `Ground::new`. One that lacks a group is refused, and the page then stands still for seconds while
  // the same shader compiles. Both page pipelines read two textures in the last group, one for high ranges and one for dry hills.
  const groups = (name: string) => createRenderPipelineAsync.mock.calls.map(([d]) => d)
    .filter((d) => (d.fragment ?? d.vertex).entryPoint === name)
    .map((d) => (d.layout as { bindGroupLayouts: { entries: unknown[] }[] }).bindGroupLayouts.map((g) => g.entries.length));
  expect(groups('paint_page')).toEqual([[1, 9, 2]]);
  expect(groups('paint_page_and_crops')).toEqual([[1, 9, 2]]);
  expect(groups('ground_sun')).toEqual([[1, 9]]);
  expect(groups('solid_color')[0]).toEqual([5, 5, 3, 5]);
  expect(destroy).toHaveBeenCalledTimes(1);

  // Validation failures during speculative warm-up are isolated and do not latch warmed state.
  resetMapSurfaceWarmForTest();
  popErrorScope.mockResolvedValueOnce({ message: 'invalid shader' } as never);
  await expect(warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, runtime })).resolves.toBeUndefined();
  expect(destroy).toHaveBeenCalledTimes(2);
  // Because the prior attempt saw a validation error, a subsequent call retries.
  await warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, runtime });
  await vi.waitFor(() => expect(destroy).toHaveBeenCalledTimes(3));

  // Low never shows the finer copies.
  resetMapSurfaceWarmForTest();
  createRenderPipelineAsync.mockClear();
  await warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, quality: 'low', runtime });
  expect(createRenderPipelineAsync).toHaveBeenCalledTimes(20);
  resetMapSurfaceWarmForTest();
});

/** A graphics chip whose shaders are ready once the test says so. */
function slowChip() {
  const destroy = vi.fn();
  const building: (() => void)[] = [];
  const createRenderPipelineAsync = vi.fn((_: { vertex: { entryPoint: string } }) => new Promise((done) => building.push(() => done({}))));
  const requestDevice = vi.fn(async () => ({
    createBindGroupLayout: vi.fn(), createPipelineLayout: vi.fn(), createShaderModule: vi.fn(), createRenderPipelineAsync,
    pushErrorScope: vi.fn(), popErrorScope: vi.fn(async () => null), destroy,
  }));
  vi.stubGlobal('navigator', { gpu: { requestAdapter: vi.fn(async () => ({ requestDevice })) } });
  const growing = () => createRenderPipelineAsync.mock.calls.filter(([d]) => d.vertex.entryPoint.startsWith('growing')).length;
  /** Until nothing more comes, since those that wait in line follow. */
  const finish = async () => { while (building.length) { building.splice(0).forEach((done) => done()); await new Promise((next) => setTimeout(next)); } };
  return { createRenderPipelineAsync, destroy, growing, finish };
}

it.each(['low', 'high'] as const)('a High map that starts while the title gets its %s shaders ready takes that work over, and says when it takes long', async (quality) => {
  const { load: renderer, open } = activation();
  const canvas = { width: 1440, height: 900 } as HTMLCanvasElement;
  resetMapSurfaceWarmForTest();
  const { createRenderPipelineAsync, growing, finish } = slowChip();
  const load = async () => ({ ...await renderer(), shader_sources: () => ['', '', '', '', ''] });
  const runtime = { load: load as never, wasm: './assets/legatum_map_bg-1.wasm' };
  const warming = warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, quality, runtime });
  // Two at a time while the title stands, and all the rest at once when a map waits for them.
  await vi.waitFor(() => expect(createRenderPipelineAsync).toHaveBeenCalled());
  expect(createRenderPipelineAsync).toHaveBeenCalledTimes(2);
  vi.useFakeTimers();
  const slow = vi.fn();
  const starting = createMapSurface(canvas, vi.fn(), new AbortController().signal, { runtime, slow });
  await vi.advanceTimersByTimeAsync(2900);
  expect(createRenderPipelineAsync).toHaveBeenCalledTimes(20);
  expect(slow).not.toHaveBeenCalled();
  await vi.advanceTimersByTimeAsync(200);
  expect(slow).toHaveBeenCalledOnce();
  expect(open).not.toHaveBeenCalled();
  vi.useRealTimers();
  await finish();
  await warming;
  (await starting).dispose();
  expect([createRenderPipelineAsync.mock.calls.length, growing()]).toEqual([25, 5]);
  finish();
  resetMapSurfaceWarmForTest();
});

it('a High map after a Low warm-up builds only the shaders still missing, and does not wait for them', async () => {
  const { load: renderer } = activation();
  resetMapSurfaceWarmForTest();
  const { createRenderPipelineAsync, growing, finish } = slowChip();
  const load = async () => ({ ...await renderer(), shader_sources: () => ['', '', '', '', ''] });
  const runtime = { load: load as never, wasm: './assets/legatum_map_bg-1.wasm' };
  const warming = warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, quality: 'low', runtime });
  await vi.waitFor(() => expect(createRenderPipelineAsync).toHaveBeenCalledTimes(2));
  await finish();
  await warming;
  expect(growing()).toBe(0);
  for (let map = 0; map < 2; map++) {
    (await createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, vi.fn(), new AbortController().signal, { runtime })).dispose();
    await finish();
    expect(growing()).toBe(5);
  }
  expect(createRenderPipelineAsync).toHaveBeenCalledTimes(25);
  resetMapSurfaceWarmForTest();
});

it('after a shader fails, builds no more on the device it gives up, and the next try builds them all', async () => {
  const { load: renderer } = activation();
  resetMapSurfaceWarmForTest();
  const { createRenderPipelineAsync, destroy, growing, finish } = slowChip();
  const runtime = { load: (async () => ({ ...await renderer(), shader_sources: () => ['', '', '', '', ''] })) as never, wasm: './assets/legatum_map_bg-1.wasm' };
  const warm = () => warmMapSurface(undefined, { idleMs: 0, waitFilm: async () => true, runtime });
  createRenderPipelineAsync.mockRejectedValueOnce(new Error('no'));
  await warm();
  expect(destroy).toHaveBeenCalledOnce();
  const begun = createRenderPipelineAsync.mock.calls.length;
  await finish();
  expect(createRenderPipelineAsync).toHaveBeenCalledTimes(begun);

  // A close-up one that fails is asked for again by the next map, without the 20.
  createRenderPipelineAsync.mockClear();
  const build = createRenderPipelineAsync.getMockImplementation()!;
  createRenderPipelineAsync.mockImplementation((d) => (d.vertex.entryPoint === 'growing_simply' ? Promise.reject(new Error('no')) : build(d)));
  const again = warm();
  await vi.waitFor(() => expect(createRenderPipelineAsync).toHaveBeenCalled());
  await finish();
  await again;
  await vi.waitFor(() => expect(destroy).toHaveBeenCalledTimes(2));
  expect([createRenderPipelineAsync.mock.calls.length, growing()]).toEqual([25, 5]);
  createRenderPipelineAsync.mockImplementation(build);
  (await createMapSurface({ width: 1440, height: 900 } as HTMLCanvasElement, vi.fn(), new AbortController().signal, { runtime })).dispose();
  await vi.waitFor(() => expect(createRenderPipelineAsync).toHaveBeenCalledTimes(27));
  await finish();
  expect([createRenderPipelineAsync.mock.calls.length, growing()]).toEqual([30, 10]);
  resetMapSurfaceWarmForTest();
});

it.each(['the module', 'the renderer'])('a warm-up called off while %s loads builds nothing', async (part) => {
  const { load: renderer, init } = activation();
  resetMapSurfaceWarmForTest();
  const { createRenderPipelineAsync } = slowChip();
  let arrive!: () => void;
  const late = new Promise<void>((done) => { arrive = done; });
  if (part === 'the renderer') init.mockImplementation(() => late);
  const load = vi.fn(async () => {
    if (part === 'the module') await late;
    return { ...await renderer(), shader_sources: () => ['', '', '', '', ''] };
  });
  const left = new AbortController();
  const warming = warmMapSurface(left.signal, { idleMs: 0, waitFilm: async () => true, runtime: { load: load as never, wasm: './assets/legatum_map_bg-1.wasm' } });
  await vi.waitFor(() => expect(part === 'the module' ? load : init).toHaveBeenCalled());
  left.abort();
  arrive();
  await warming;
  expect(init).toHaveBeenCalledTimes(part === 'the module' ? 0 : 1);
  if (part === 'the renderer') expect(init.mock.calls[0]![0].module_or_path.signal.aborted).toBe(true);
  expect(createRenderPipelineAsync).not.toHaveBeenCalled();
});

it('asks for optional packs at the new quality without resizing or sending the seat again', async () => {
  const pack = vi.fn(async () => ({}));
  const boot = activation(pack), surface = await boot.start('low'), view = land();
  expect(boot.open.mock.calls[0]![2]).toBe(true);
  let low = true;
  boot.map.set_low_quality.mockImplementation((value: boolean) => { low = value; });
  boot.map.packs_wanted.mockImplementation(() => low ? [] : ['detail']);
  surface.draw(frame(surface, view));
  expect(pack).not.toHaveBeenCalled();
  surface.draw(frame(surface, view), 'high');
  expect(pack).toHaveBeenCalledWith('detail', boot.owner.signal);
  surface.draw(frame(surface, view), 'low');
  expect(boot.map.set_low_quality.mock.calls).toEqual([[false], [true]]);
  expect(boot.map.draw_view).toHaveBeenLastCalledWith(1440, 900, 4);
  expect(boot.map.update).toHaveBeenCalledOnce();
  surface.dispose();
});

it('forwards the opt-in unit squads toggle live without re-sending the seat or rebuilding', async () => {
  const boot = activation(), surface = await boot.start('high', undefined, true), view = land();
  expect(boot.map.set_unit_squads.mock.calls).toEqual([[true]]);
  surface.draw(frame(surface, view), 'high', true);
  expect(boot.map.set_unit_squads).toHaveBeenCalledTimes(1);
  surface.draw(frame(surface, view), 'high', false);
  surface.draw(frame(surface, view), 'high', true);
  expect(boot.map.set_unit_squads.mock.calls).toEqual([[true], [false], [true]]);
  expect(boot.map.update).toHaveBeenCalledOnce();
  surface.dispose();
});

it('resends unit health and re-poses in the same frame when replay health crosses a squad threshold', async () => {
  const boot = activation(), surface = await boot.start('high', undefined, true);
  const view = land(undefined, {
    units: [{ id: 2, owner: 0, kind: 'Spearman', pos: hexAt(2, 6), hp: 40, military: true }],
  });
  const plan = {
    seat: 0, turn: 1, volley: 0, stepMs: 200, solid: true, total: 1000,
    shots: [], clashes: [], deaths: [], ghosts: new Map(), captures: [], loots: [], intercepts: [],
    wallBars: new Map(), breaches: [], moves: new Map(), cueDelay: new Map(),
    hp: new Map([['u2', [{ t: -Infinity, hp: 100 }, { t: 500, hp: 40 }]]]),
  };
  surface.draw(frame(surface, view, { fx: { plan, t: 0 } }), 'high', true);
  expect(sent(boot.map.update_units)[1][0]).not.toHaveProperty('hp');
  const unitsCallsBefore = boot.map.update_units.mock.calls.length;
  const poseCallsBefore = boot.map.pose_units.mock.calls.length;
  // Mid-replay before the blow: no redundant update_units.
  surface.draw(frame(surface, view, { fx: { plan, t: 200 } }), 'high', true);
  expect(boot.map.update_units).toHaveBeenCalledTimes(unitsCallsBefore);
  // After the blow finishes draining (500 + 380 = 880): update_units fires and pose_units immediately follows in the same draw().
  surface.draw(frame(surface, view, { fx: { plan, t: 900 } }), 'high', true);
  expect(boot.map.update_units).toHaveBeenCalledTimes(unitsCallsBefore + 1);
  expect(sent(boot.map.update_units)[1][0].hp).toBe(40);
  expect(boot.map.pose_units.mock.calls.length).toBeGreaterThan(poseCallsBefore);
  expect(boot.map.pose_units.mock.invocationCallOrder.at(-1)!).toBeGreaterThan(
    boot.map.update_units.mock.invocationCallOrder.at(-1)!,
  );
  surface.dispose();
});

it('tells the board where caravans may not go when only the events of a turn change', async () => {
  const { start, map } = activation(), surface = await start(), view = land();
  surface.draw(frame(surface, view));
  expect(sent(map.update_caravans)).toEqual([0, [], []]);
  const at = { q: 2, r: 0 }, fight = [{ type: 'Battle', at, attacker_at: null }];
  surface.draw(frame(surface, view, { events: fight }));
  expect(sent(map.update_caravans)).toEqual([0, [], [2]]);
  const calls = map.update_caravans.mock.calls.length;
  surface.draw(frame(surface, view, { events: fight }));
  expect(map.update_caravans.mock.calls.length, 'nothing new').toBe(calls);
});

it('keeps the same hexes closed to caravans while a turn plays back', async () => {
  const { start, map } = activation(), surface = await start(), settled = land();
  const town = (attacked_last_turn: boolean) => ({ ...settled, cities: [{ id: 1, owner: 0, name: 'Rome', population: 3, hp: 100, max_hp: 100, pos: { q: 2, r: 0 }, detail: { attacked_last_turn } }] }) as typeof settled;
  // Attacked the turn before and quiet in this one: the town still looks as it did until its own moment comes.
  const quiet = town(false), shut = () => sent(map.update_caravans)[2];
  surface.draw(frame(surface, town(true), { settled: quiet }));
  expect(shut()).toEqual([]);
  surface.draw(frame(surface, quiet, { settled: quiet }));
  expect(shut()).toEqual([]);
  // And the other way round it is closed from the start.
  const hit = town(true);
  surface.draw(frame(surface, quiet, { settled: hit }));
  expect(shut()).toHaveLength(1);
  surface.draw(frame(surface, hit, { settled: hit }));
  expect(shut()).toHaveLength(1);
});

it('sends traders, a scholar and a town under attack in the form the board reads', async () => {
  const { start, map } = activation(), surface = await start();
  const base = land(), road = [0, 1];
  const view = { ...base, tiles: base.tiles.map((t, i) => ({ ...t, explored: true, terrain: 'Plains', road: [1, 1 << 3, 0][i] })),
    players: [0, 1].map((id) => ({ id, team: id, name: '', alive: true, faction: id ? 'Rome' : 'Athens', era: 0 })),
    caravans: [{ path: road, load: 4, era: 0 }], scholars: [{ path: road, from: 1, era: 0, percent: 10 }] } as unknown as typeof base;
  surface.draw(frame(surface, view, { events: [{ type: 'Battle', at: { q: 1, r: 0 }, attacker_at: null }] }));
  // The Rust test `the_board_reads_the_traders_and_the_scholar_that_the_page_sends` reads this file.
  await expect(JSON.stringify([sent(map.update), sent(map.update_caravans)]) + '\n').toMatchFileSnapshot('../../../crates/render/tests/fixtures/caravans-web.json');
});
