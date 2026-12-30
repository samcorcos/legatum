// @vitest-environment happy-dom
import { act, lazy, Suspense } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { knownBounds } from '../map/knownBounds';
import { hexToPixel } from '../hex';
import { useGame } from '../store';
import { useMapTouch } from '../map/mapTouch';
import { centerOnWorld, mapViewport } from '../map/camera';
import { setOverlay } from '../map/overlays';
import { loadRustMap } from './load';
import RustMap from './RustMap';
import type { FromMap, ToMap } from './rustmap.worker';

vi.mock('../commands', async (original) => ({
  ...(await original<typeof import('../commands')>()), issueMapMove: vi.fn(), moveSelected: vi.fn(), rangedSelected: vi.fn(), addWaypointSelected: vi.fn(),
}));
const commands = await import('../commands');

// The page's side of the worker. The drawing itself runs in e2e-hosted/rustmap.spec.ts.
class FakeWorker {
  static last: FakeWorker;
  sent: ToMap[] = [];
  onmessage: ((e: { data: FromMap }) => void) | null = null;
  onerror: ((e: ErrorEvent) => void) | null = null;
  terminate = vi.fn();
  constructor() { FakeWorker.last = this; }
  postMessage(m: ToMap) { this.sent.push(m); }
  say(data: FromMap) { this.onmessage!({ data }); }
}

const view = { me: 0, width: 20, height: 14, tiles: [], players: [], units: [], cities: [] } as never;
const drawn: FromMap & { type: 'drawn' } = { type: 'drawn', settled: false, ms: 1 };
let root: Root;
let onFail: ReturnType<typeof vi.fn<() => void>>;

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('Worker', FakeWorker);
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  (HTMLCanvasElement.prototype as { transferControlToOffscreen?: unknown }).transferControlToOffscreen = () => ({});
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ views: [view], seat: 0 });
  onFail = vi.fn<() => void>();
  root = createRoot(document.body.appendChild(document.createElement('div')));
});
afterEach(() => {
  act(() => root.unmount());
  delete (HTMLCanvasElement.prototype as { transferControlToOffscreen?: unknown }).transferControlToOffscreen;
  document.body.innerHTML = '';
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});
const show = () => act(() => root.render(<RustMap webgl={false} onFail={onFail} />));

it('gives up when the worker stays silent, but not while it is still loading or once it has the whole picture', () => {
  show();
  for (let i = 0; i < 4; i++) {
    vi.advanceTimersByTime(15_000);
    FakeWorker.last.say({ type: 'loading' });
  }
  expect(onFail).not.toHaveBeenCalled();
  FakeWorker.last.say({ ...drawn, settled: true });
  vi.advanceTimersByTime(60_000);
  expect(onFail).not.toHaveBeenCalled();
  act(() => root.render(null));
  show();
  FakeWorker.last.say({ type: 'ready', backend: 'webgl2' });
  vi.advanceTimersByTime(20_000);
  expect(onFail).toHaveBeenCalledOnce();
});

it('gives up when the painting stalls after a first, unfinished frame', () => {
  show();
  FakeWorker.last.say(drawn);
  vi.advanceTimersByTime(20_000);
  expect(onFail).toHaveBeenCalledOnce();
});

it('allows two minutes for the program to download', () => {
  show();
  FakeWorker.last.say({ type: 'downloading' });
  vi.advanceTimersByTime(110_000);
  expect(onFail).not.toHaveBeenCalled();
  FakeWorker.last.say({ type: 'loading' });
  vi.advanceTimersByTime(20_000);
  expect(onFail).toHaveBeenCalledOnce();
});

it('waits for as long as the page is hidden, and starts the wait again when it is back', () => {
  const hidden = vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
  show();
  vi.advanceTimersByTime(60_000);
  expect(onFail).not.toHaveBeenCalled();
  vi.advanceTimersByTime(15_000);
  hidden.mockReturnValue(false);
  document.dispatchEvent(new Event('visibilitychange'));
  vi.advanceTimersByTime(19_000);
  expect(onFail).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1_000);
  expect(onFail).toHaveBeenCalledOnce();
});

it('gives up when the worker says so or crashes, and a crash stays off the crash card', () => {
  show();
  FakeWorker.last.say(drawn);
  FakeWorker.last.say({ type: 'failed', why: 'graphics device lost' });
  expect(onFail).toHaveBeenCalledOnce();
  const crash = new Event('error', { cancelable: true }) as ErrorEvent;
  FakeWorker.last.onerror!(crash);
  expect(onFail).toHaveBeenCalledTimes(2);
  expect(crash.defaultPrevented).toBe(true);
});

it.each([
  ['worker', () => vi.stubGlobal('Worker', class { constructor() { throw new DOMException('no workers here', 'SecurityError'); } })],
  ['canvas transfer', () => { (HTMLCanvasElement.prototype as { transferControlToOffscreen?: unknown }).transferControlToOffscreen = () => { throw new Error('no transfer'); }; }],
  ['first message', () => vi.spyOn(FakeWorker.prototype, 'postMessage').mockImplementation(() => { throw new Error('not cloned'); })],
])('puts the ordinary map back, and leaves nothing behind, when the browser refuses the %s', (what, refuse) => {
  FakeWorker.last = undefined as never;
  refuse();
  show();
  expect(onFail).toHaveBeenCalledOnce();
  expect(document.querySelector('canvas.map-canvas')).toBeNull();
  if (what === 'worker') expect(FakeWorker.last).toBeUndefined();
  else expect(FakeWorker.last.terminate).toHaveBeenCalledOnce();
  document.dispatchEvent(new Event('visibilitychange'));
  vi.advanceTimersByTime(300_000);
  expect(onFail).toHaveBeenCalledOnce();
});

it('keeps the camera inside the padded known area', () => {
  show();
  const { camera, redraw } = (window as unknown as { legatumRustMap: { camera: { x: number; y: number }; redraw(): void } }).legatumRustMap;
  Object.assign(camera, { x: 1e6, y: -1e6 });
  redraw();
  const world = knownBounds(view, false);
  expect(camera.x).toBeLessThanOrEqual(world.maxX);
  expect(camera.y).toBeGreaterThanOrEqual(world.minY - 40);
  expect(FakeWorker.last.sent.at(-1)).toMatchObject({ type: 'camera', x: camera.x, y: camera.y });
});

it('asks for the ordinary map when its own files do not arrive', async () => {
  const Lazy = lazy(() => loadRustMap(() => Promise.reject(new Error('offline'))));
  await act(async () => root.render(<Suspense fallback={null}><Lazy webgl={false} onFail={onFail} /></Suspense>));
  expect(onFail).toHaveBeenCalledOnce();
});

it('tells the worker what is in hand, asks it what a right-click does, and carries out its answer', async () => {
  useGame.setState({ selection: { kind: 'unit', id: 4 }, orders: [[]] });
  show();
  const worker = FakeWorker.last;
  const turn = worker.sent.findLast((m) => m.type === 'turn');
  expect(turn && JSON.parse(turn.json)).toMatchObject({ selected: { kind: 'unit', id: 4 }, orders: [], tap: null });
  const wrap = document.querySelector('[data-rust-map]')!;
  const click = new MouseEvent('contextmenu', { clientX: 0, clientY: 0, cancelable: true, bubbles: true });
  wrap.dispatchEvent(click);
  expect(click.defaultPrevented).toBe(true);
  const asked = worker.sent.at(-1)!;
  expect(asked.type).toBe('tap');
  if (asked.type !== 'tap') return;
  expect(JSON.parse(asked.json)).toMatchObject({ seat: 0, now: true, selected: { kind: 'unit', id: 4 } });
  const order = { type: 'MoveUnit', unit: 4, to: JSON.parse(asked.json).hex };
  await act(async () => worker.say({ type: 'tapped', id: asked.id, answer: JSON.stringify({ action: 'order', order }) }));
  expect(commands.issueMapMove).toHaveBeenCalledWith(order);
});

// A board for the inputs: your Spearman at (5, 5) on open ground.
const unitAt = { q: 3, r: 5 };
const warrior = { id: 4, owner: 0, kind: 'Spearman', pos: unitAt, military: true, max_moves: 2, moves_left: 2, ranged: 0, range: 0, hp: 100, occupation_lock: null };
const board = { me: 0, turn: 3, width: 12, height: 10, finished: false, tiles: Array.from({ length: 120 }, () => ({ explored: true, visible: true, terrain: 'Grassland', ruin: false, owner: null })), players: [{ id: 0, team: 0, faction: 'Rome' }], units: [warrior], cities: [], aircraft: [], diplomacy: { relations: [], actions: [] } } as never;
const pointer = (type: string, at: { x: number; y: number }, extra: Partial<PointerEventInit> = {}) =>
  new PointerEvent(type, { clientX: at.x, clientY: at.y, pointerId: 1, pointerType: 'touch', button: 0, bubbles: true, cancelable: true, ...extra });
const lastTurn = (w: FakeWorker) => JSON.parse((w.sent.findLast((m) => m.type === 'turn') as { json: string }).json);
const lastAsk = (w: FakeWorker) => w.sent.findLast((m) => m.type === 'tap') as ToMap & { type: 'tap' };

function onBoard() {
  useGame.setState({ views: [board], seat: 0, orders: [[]], selection: { kind: 'unit', id: 4 } });
  show();
  const { camera, redraw } = (window as unknown as { legatumRustMap: { camera: { x: number; y: number; zoom: number }; redraw(): void } }).legatumRustMap;
  // The middle of the (zero-sized) map is the tile the test taps.
  Object.assign(camera, hexToPixel({ q: 6, r: 2 }, 36), { zoom: 1 });
  redraw();
  return { worker: FakeWorker.last, wrap: document.querySelector<HTMLElement>('[data-rust-map]')!, canvas: document.querySelector('canvas.map-canvas')! };
}

it('can be reached by keyboard like the ordinary map, and pans with the arrow keys', () => {
  const { wrap } = onBoard();
  expect(wrap.tabIndex).toBe(0);
  expect(wrap.getAttribute('role')).toBe('application');
  expect(wrap.getAttribute('aria-label')).toBeTruthy();
  wrap.focus();
  const { camera } = (window as unknown as { legatumRustMap: { camera: { x: number } } }).legatumRustMap;
  const x = camera.x;
  act(() => { wrap.dispatchEvent(new KeyboardEvent('keydown', { key: 'd', bubbles: true })); });
  act(() => { vi.advanceTimersByTime(50); });
  window.dispatchEvent(new KeyboardEvent('keyup', { key: 'd' }));
  expect(camera.x).toBeGreaterThan(x);
});

it('keeps a first tap waiting in the store MapCanvas reads, with its touch card, and orders on the second tap', async () => {
  const { worker, canvas } = onBoard();
  const tap = async () => {
    act(() => { canvas.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 })); canvas.dispatchEvent(pointer('pointerup', { x: 0, y: 0 })); });
  };
  await tap();
  const first = lastAsk(worker);
  expect(JSON.parse(first.json)).toMatchObject({ now: false, tap: null });
  const order = { unit: 4, seat: 0, turn: 3, mode: 'normal', target: JSON.parse(first.json).hex };
  await act(async () => worker.say({ type: 'tapped', id: first.id, answer: JSON.stringify({ action: 'preview', order }) }));
  expect(useMapTouch.getState().tapPreview).toEqual(order);
  expect(useMapTouch.getState().touchInfo).toMatchObject({ hex: order.target, context: false });
  expect(document.querySelector('.map-touch-card')).not.toBeNull();
  expect(lastTurn(worker).tap).toEqual(order);
  act(() => { vi.advanceTimersByTime(400); });
  await tap();
  const second = lastAsk(worker);
  expect(JSON.parse(second.json)).toMatchObject({ now: false, tap: order });
  const move = { type: 'MoveUnit', unit: 4, to: order.target };
  await act(async () => worker.say({ type: 'tapped', id: second.id, answer: JSON.stringify({ action: 'order', order: move }) }));
  expect(commands.issueMapMove).toHaveBeenCalledWith(move);
  expect(useMapTouch.getState()).toMatchObject({ tapPreview: null, touchInfo: null });
});

it('leaves a finger on the touch card to the card: its buttons work, and scrolling in it does not close it', async () => {
  const { worker, canvas } = onBoard();
  const opened = async () => {
    act(() => { canvas.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 })); canvas.dispatchEvent(pointer('pointerup', { x: 0, y: 0 })); });
    const ask = lastAsk(worker);
    const order = { unit: 4, seat: 0, turn: 3, mode: 'normal', target: JSON.parse(ask.json).hex };
    await act(async () => worker.say({ type: 'tapped', id: ask.id, answer: JSON.stringify({ action: 'preview', order }) }));
    act(() => { vi.advanceTimersByTime(400); });
    return order;
  };
  // A finger's press, lift and click on a button inside the card, as a touch screen sends them.
  const press = (el: Element) => act(() => {
    el.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 }));
    el.dispatchEvent(pointer('pointerup', { x: 0, y: 0 }));
    el.dispatchEvent(new MouseEvent('click', { clientX: 0, clientY: 0, bubbles: true, cancelable: true }));
  });
  await opened();
  const card = () => document.querySelector('.map-touch-card');
  act(() => { card()!.dispatchEvent(pointer('pointercancel', { x: 0, y: 0 })); });
  expect(card()).not.toBeNull();
  press(card()!.querySelector('button.btn.quiet')!);
  expect(card()).toBeNull();
  const order = await opened();
  press(card()!.querySelector('button.confirm-order')!);
  const asked = lastAsk(worker);
  expect(JSON.parse(asked.json)).toMatchObject({ now: false, tap: order });
  const move = { type: 'MoveUnit', unit: 4, to: order.target };
  await act(async () => worker.say({ type: 'tapped', id: asked.id, answer: JSON.stringify({ action: 'order', order: move }) }));
  expect(commands.issueMapMove).toHaveBeenCalledWith(move);
  expect(card()).toBeNull();
});

it('opens the tile\'s card on a long press, without asking the worker or ordering', () => {
  const { worker, canvas } = onBoard();
  act(() => { canvas.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 })); });
  act(() => { vi.advanceTimersByTime(600); });
  act(() => { canvas.dispatchEvent(pointer('pointerup', { x: 0, y: 0 })); });
  expect(useMapTouch.getState().touchInfo).toMatchObject({ context: true });
  expect(worker.sent.some((m) => m.type === 'tap')).toBe(false);
  expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
});

it('zooms in on a double tap where nothing is in hand', () => {
  const { canvas } = onBoard();
  act(() => useGame.setState({ selection: null }));
  const { camera } = (window as unknown as { legatumRustMap: { camera: { zoom: number } } }).legatumRustMap;
  for (let i = 0; i < 2; i++) act(() => { canvas.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 })); canvas.dispatchEvent(pointer('pointerup', { x: 0, y: 0 })); });
  expect(camera.zoom).toBeCloseTo(1.5);
});

it('draws a route dragged from the unit and orders it on release; Shift+right-click adds a stop', () => {
  const { worker, canvas, wrap } = onBoard();
  const { camera } = (window as unknown as { legatumRustMap: { camera: { x: number; y: number } } }).legatumRustMap;
  Object.assign(camera, hexToPixel(unitAt, 36));
  const mouse = { pointerType: 'mouse' };
  act(() => { canvas.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 }, mouse)); });
  act(() => { wrap.dispatchEvent(pointer('pointermove', { x: 80, y: 0 }, mouse)); });
  expect(lastTurn(worker).drag).toBeTruthy();
  act(() => { wrap.dispatchEvent(pointer('pointerup', { x: 80, y: 0 }, mouse)); });
  expect(JSON.parse(lastAsk(worker).json)).toMatchObject({ now: true });
  expect(lastTurn(worker).drag).toBeNull();
  act(() => { canvas.dispatchEvent(new MouseEvent('contextmenu', { clientX: 0, clientY: 0, shiftKey: true, bubbles: true, cancelable: true })); });
  expect(commands.addWaypointSelected).toHaveBeenCalledOnce();
  // Holding Shift tells the worker to plan from the end of the queued route.
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Shift' })); });
  expect(lastTurn(worker).stops).toBe(true);
  act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: 'Shift' })); });
  expect(lastTurn(worker).stops).toBe(false);
});

it('keeps hover clear through a mouse pan until the mouse moves after release', () => {
  const { worker, canvas, wrap } = onBoard();
  const mouse = (type: string, x: number) => act(() => {
    (type === 'pointerdown' ? canvas : wrap).dispatchEvent(pointer(type, { x, y: 0 }, { pointerType: 'mouse' }));
  });
  mouse('pointermove', 0);
  expect(lastTurn(worker).hover).toEqual({ q: 6, r: 2 });
  mouse('pointerdown', 0);
  mouse('pointermove', 40);
  expect(lastTurn(worker).hover).toBeNull();
  mouse('pointermove', 80);
  expect(lastTurn(worker).hover).toBeNull();
  mouse('pointerup', 80);
  expect(lastTurn(worker).hover).toBeNull();
  mouse('pointermove', 81);
  expect(lastTurn(worker).hover).toEqual({ q: 6, r: 2 });
});

it('tells the worker the hovered tile, a tile at a time', () => {
  const { worker, canvas } = onBoard();
  act(() => { canvas.dispatchEvent(pointer('pointermove', { x: 0, y: 0 }, { pointerType: 'mouse' })); });
  expect(lastTurn(worker).hover).toEqual({ q: 6, r: 2 });
  act(() => { canvas.dispatchEvent(pointer('pointerleave', { x: 0, y: 0 }, { pointerType: 'mouse' })); });
  expect(lastTurn(worker).hover).toBeNull();
});

it('knows a touch screen before its first touch: the first turn it tells the worker is a finger\'s', () => {
  const coarse = (yes: boolean) => vi.stubGlobal('matchMedia', (q: string) => ({ matches: yes && q === '(pointer: coarse)', addEventListener() {}, removeEventListener() {} }));
  coarse(true);
  show();
  expect(lastTurn(FakeWorker.last).touch).toBe(true);
  // A mouse then says otherwise.
  act(() => { document.querySelector('canvas.map-canvas')!.dispatchEvent(pointer('pointerdown', { x: 0, y: 0 }, { pointerType: 'mouse' })); });
  act(() => { document.querySelector('canvas.map-canvas')!.dispatchEvent(pointer('pointerup', { x: 0, y: 0 }, { pointerType: 'mouse' })); });
  act(() => useGame.setState({ mode: 'move' }));
  expect(lastTurn(FakeWorker.last).touch).toBe(false);
  act(() => root.render(null));
  coarse(false);
  show();
  expect(lastTurn(FakeWorker.last).touch).toBe(false);
});

it('takes the tiles where a click picks from the worker', () => {
  show();
  FakeWorker.last.say({ type: 'picks', json: JSON.stringify([{ q: 1, r: 2 }]) });
  vi.advanceTimersByTime(1_000);
  expect(onFail).not.toHaveBeenCalled();
});

it('stands the ordinary map\'s minimap, lens bar and compass beside it, and the minimap moves it', () => {
  const { worker } = onBoard();
  expect(document.querySelector('.minimap [data-testid="minimap-canvas"]')).not.toBeNull();
  expect(document.querySelector('.minimap .map-lenses [data-overlay="yields"]')).not.toBeNull();
  expect(document.querySelector('[data-rust-map] .map-compass')).not.toBeNull();
  // The minimap reads where the map looks, and a click there moves it (camera.ts).
  const { camera } = (window as unknown as { legatumRustMap: { camera: { x: number; y: number; zoom: number } } }).legatumRustMap;
  expect(mapViewport()).toMatchObject({ x: camera.x, y: camera.y, zoom: camera.zoom });
  act(() => centerOnWorld(120, 80));
  expect(worker.sent.at(-1)).toMatchObject({ type: 'camera', x: 120, y: 80 });
});

it('tells the worker the lens: the Settle sites it should wash and whether Yields is on', () => {
  setOverlay('yields', false);
  const { worker } = onBoard();
  const lastLens = () => JSON.parse((worker.sent.findLast((m) => m.type === 'lens') as { json: string }).json);
  expect(lastLens()).toEqual({ settle: [], yields: false });
  act(() => { (document.querySelector('.map-lenses [data-overlay="yields"]') as HTMLButtonElement).click(); });
  expect(lastLens()).toMatchObject({ yields: true });
  setOverlay('yields', false);
});

it('tells the worker the panels over the map, and takes the banners it drew', () => {
  show();
  expect(FakeWorker.last.sent.some((m) => m.type === 'avoid')).toBe(true);
  FakeWorker.last.say({ type: 'banners', json: JSON.stringify([{ x: 10, y: 20, w: 80, h: 30 }]) });
  vi.advanceTimersByTime(1_000);
  expect(onFail).not.toHaveBeenCalled();
});
