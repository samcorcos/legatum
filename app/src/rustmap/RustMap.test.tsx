// @vitest-environment happy-dom
import { act, lazy, Suspense } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { worldBounds } from '../map/render';
import { useGame } from '../store';
import { loadRustMap } from './load';
import RustMap from './RustMap';
import type { FromMap, ToMap } from './rustmap.worker';

vi.mock('../commands', () => ({ issueMapMove: vi.fn(), moveSelected: vi.fn(), rangedSelected: vi.fn() }));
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
  expect(document.querySelector('canvas')).toBeNull();
  if (what === 'worker') expect(FakeWorker.last).toBeUndefined();
  else expect(FakeWorker.last.terminate).toHaveBeenCalledOnce();
  document.dispatchEvent(new Event('visibilitychange'));
  vi.advanceTimersByTime(300_000);
  expect(onFail).toHaveBeenCalledOnce();
});

it('keeps the camera on the world', () => {
  show();
  const { camera, redraw } = (window as unknown as { legatumRustMap: { camera: { x: number; y: number }; redraw(): void } }).legatumRustMap;
  Object.assign(camera, { x: 1e6, y: -1e6 });
  redraw();
  const world = worldBounds(view);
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
