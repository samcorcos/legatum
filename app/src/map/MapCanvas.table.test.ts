// @vitest-environment happy-dom
// The 3D table as the player handles it: the map component over the tests' own renderer view (tableStandIn.ts).
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useCombatFx } from '../feel';
import { hexEq, hexToPixel, tileIndex } from '../hex';
import { useMissionsUi } from '../missions/state';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import { FixtureClient, keepAliveCity, refreshVision, blankMap } from '../test/fixtureEngine';
import type { Event, Hex, PlayerView } from '../types';
import { centerOnWorld, toggleWholeMap } from './camera';
import { CITY_SHIMMER_MS } from './cityShimmer';
import { HEX_SIZE, stackOffset, stackSpacing, tokenHalf } from './grid';
import { EMPIRE_AGE, empireOpenIn, empireSwitchOn } from '../empireUnlock';
import { empireZoomOn, goTo, knownLand, openMiddle, panelWidth, useEmpire } from './empire';
import { NO_CHAT, useAsk, useChat } from '../ui/ask/askState';
import { destinations, searchDestinations } from '../ui/commandDestinations';
import { EMPIRE_INTRO } from '../ui/advisorTips';
import { useEmpirePanel } from './empirePanelShown';
import { drawEmpire } from './empireMap';
import { EmpireView } from './EmpireView';
import { IDLE_FPS } from './idleLife';
import { classifySurfaceReason, MapCanvas, settlerFoundTile } from './MapCanvas';
import { buildCombatPlan } from './combatFx';
import { buildMomentPlan, movesEnd } from './momentFx';
import { drawCityPins } from './pinDraw';
import { createMapSurface, type MapSurface } from './mapSurface';
import { MAX_ZOOM, MIN_ZOOM } from './gestures';
import { useMapTouch } from './mapTouch';
import { playedBoard } from './playedBoard';
import { draw, perf, standsOf } from './render';
import { dragged, LEAN_MAX, LEAN_MIN, NORMAL, setStance, useStance } from './stance';
import { MapControls, TableControls } from './TableControls';
import { tableStandIn } from './tableStandIn';
import { terrainSpritesReady } from './terrainVariant';
import { Board, worldToScreen, type Camera } from './view';
import { exploredBounds } from './knownBounds';
import { forgetWholeMap, useWholeMap } from './wholeMap';

vi.hoisted(() => { vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1'); Object.defineProperty(navigator, 'gpu', { value: {} }); });
vi.mock('./mapSurface', () => ({ createMapSurface: vi.fn() }));
vi.mock('./terrainVariant', async (original) => ({ ...await original<typeof import('./terrainVariant')>(), terrainSpritesReady: vi.fn(async () => {}) }));
vi.mock('./empire', async (original) => ({ ...await original<typeof import('./empire')>(), empireZoomOn: vi.fn(() => false) }));
vi.mock('../empireUnlock', async (original) => {
  const m = await original<typeof import('../empireUnlock')>(), empireSwitchOn = vi.fn(() => false);
  return { ...m, empireSwitchOn, useEmpireOpen: () => useGame(m.empireOpenIn) && empireSwitchOn() };
});
vi.mock('./empireMap', () => ({ drawEmpire: vi.fn(() => []), planAhead: vi.fn(), planWaits: () => false }));
vi.mock('./render', async (original) => ({ ...await original<typeof import('./render')>(), draw: vi.fn() }));

const W = 1200, H = 800;
type Hook = { toScreen(h: Hex): { x: number; y: number }; hexAt(x: number, y: number): Hex; camera: Camera; redraw(): void };
const hook = () => (window as unknown as { legatumMap: Hook }).legatumMap;
let root: Root, map: HTMLCanvasElement, frames: Map<number, FrameRequestCallback>, now: number;
let surface: MapSurface;
let own: { id: number; pos: Hex }, other: { id: number; pos: Hex }, enemy: { id: number; pos: Hex }, town: Hex;
const drawn = { pending: false, labelRects: [], bannerRects: [], bannerHits: [], liftedHits: [], unitHits: [] as unknown[], idle: false, spriteIdle: false, ring: null, ambient: [], ribbonIds: [] };
const frame = () => act(() => { const due = [...frames.values()]; frames.clear(); now += 16; due.forEach((f) => f(now)); });
const press = (type: string, x: number, y: number, more: PointerEventInit = {}, timeStamp = now) =>
  act(() => { map.dispatchEvent(Object.defineProperty(new PointerEvent(type, { clientX: x, clientY: y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true, cancelable: true, ...more }), 'timeStamp', { value: timeStamp })); });
const click = (x: number, y: number) => { press('pointerdown', x, y); press('pointerup', x, y); };

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  // Each test mounts the 2D map and asks for 3D itself.
  useMapDisplay.setState({ ...useMapDisplay.getInitialState(), enabled: false }, true);
  useCombatFx.setState({ enabled: true });
  vi.mocked(draw).mockReturnValue(drawn as never);
  frames = new Map(); now = performance.now();
  // One clock for events and frames: on a busy machine the real one ran away from the frames, and a glide never set off.
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  let id = 0;
  vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => { frames.set(++id, f); return id; });
  vi.stubGlobal('cancelAnimationFrame', (i: number) => frames.delete(i));
  vi.spyOn(window, 'matchMedia').mockReturnValue(Object.assign(new EventTarget(), { matches: false }) as MediaQueryList);
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return this.matches('.map-wrap, .map-canvas') ? new DOMRect(0, 0, W, H) : new DOMRect(0, 0, 0, 0);
  });
  const noop = () => {};
  const ctx = { save: noop, restore: noop, setTransform: noop, resetTransform: noop, clearRect: noop, beginPath: noop, rect: noop, clip: noop, fillRect: noop, drawImage: noop };
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) { return this.classList.contains('map-canvas') ? ctx : null; } as never);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const s = client.debugState();
  blankMap(s, 'Grassland');
  const mine = s.units.filter((u) => u.owner === 0).slice(0, 2), theirs = s.units.find((u) => u.owner !== 0 && u.owner !== 255 && u.kind !== 'Settler')!;
  town = { q: 8, r: 11 };
  s.units = [...mine, theirs];
  mine[0].pos = { q: 8, r: 9 }; mine[1].pos = { q: 11, r: 8 }; theirs.pos = { q: 9, r: 8 };
  keepAliveCity(s, 0, town);
  refreshVision(s);
  const view = client.view(0);
  [own, other, enemy] = [mine[0], mine[1], theirs];
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view], orders: [[]], seat: 0, selection: { kind: 'unit', id: own.id }, focus: { hex: own.pos, seq: 1 } });
  const renderer = tableStandIn(view.width, view.height, 0);
  surface = { draw: () => true, complete: () => true, dispose: () => {}, board: new Board(renderer) };
  vi.mocked(createMapSurface).mockReset().mockResolvedValue(surface);
  const host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  act(() => root.render(createElement('div', null, createElement(MapCanvas), createElement(TableControls))));
  map = host.querySelector('canvas.map-canvas')!;
  map.setPointerCapture = () => {};
  frame();
  act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '3d' })); });
  await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('3d'); });
  frame();
});
afterEach(() => { act(() => root.unmount()); document.body.innerHTML = ''; vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const STANCES = [NORMAL, { lean: 90, turn: 0 }, { lean: 20, turn: 40 }, { lean: 35, turn: -120 }, { lean: 70, turn: 180 }];
/** Until the view has come to rest. */
const rest = () => { for (let i = 0; i < 5; i++) { now += 400; frame(); } };
const stand = (s: typeof NORMAL) => { act(() => setStance(s)); rest(); expect(hook().camera.table).toMatchObject(s); };
const wheel = (at: { x: number; y: number }, deltaY: number, ctrlKey = false) => // happy-dom's wheel event carries no pointer.
  act(() => { map.dispatchEvent(Object.assign(new WheelEvent('wheel', { deltaY, bubbles: true, cancelable: true }), { clientX: at.x, clientY: at.y, ctrlKey })); });
const key = (type: 'keydown' | 'keyup', k: string) => act(() => { map.dispatchEvent(new KeyboardEvent(type, { key: k, bubbles: true, cancelable: true })); });

it('opens in the normal view and clicks land on the hex they appear to land on, in every stance', () => {
  expect(useStance.getState().stance).toEqual(NORMAL);
  const { width, height } = useGame.getState().views![0];
  let checked = 0;
  for (const s of STANCES) {
    stand(s);
    for (let r = 4; r < 16; r++) for (let q = 2; q < 16; q++) {
      const h = { q, r }, p = hook().toScreen(h);
      if (tileIndex(h, width, height) < 0 || p.x < 0 || p.y < 0 || p.x > W || p.y > H) continue;
      expect(hook().hexAt(p.x, p.y)).toEqual(h);
      checked++;
    }
    act(() => useGame.setState({ selection: null }));
    const p = hook().toScreen(other.pos);
    click(p.x, p.y);
    expect(useGame.getState().selection).toEqual({ kind: 'unit', id: other.id });
  }
  expect(checked).toBeGreaterThan(200);
});

it('waits for the painted ground and stand-ins when a game begun on the flat map turns to 3D', async () => {
  const mode = (detail: '2d' | '3d') => act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail })); });
  mode('2d');
  await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('2d'); });
  let arrive!: () => void;
  vi.mocked(terrainSpritesReady).mockImplementationOnce(() => new Promise<void>((done) => { arrive = done; }));
  vi.mocked(createMapSurface).mockClear();
  mode('3d');
  await act(async () => { await new Promise((done) => setTimeout(done, 50)); });
  expect(createMapSurface).not.toHaveBeenCalled();
  arrive();
  await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('3d'); });
});

it('asks for the ground once, not at every step of the search, when it brings a selected unit clear of the panels', async () => {
  act(() => useGame.setState({ selection: null }));
  hook().camera.zoom = 2.4;
  document.body.firstElementChild!.className = 'game';
  for (let i = 0; i < 30; i++) frame();
  const { renderer } = surface.board as unknown as { renderer: { ground(x: number, y: number): number } }, ground = vi.spyOn(renderer, 'ground');
  act(() => useGame.setState({ selection: { kind: 'unit', id: own.id } }));
  // Two places on the screen, 65 samples under each, and the few points that every selection asks for.
  await vi.waitFor(() => { frame(); expect(ground.mock.calls.length).toBeGreaterThan(130); }, { timeout: 5000 });
  for (let i = 0; i < 40; i++) frame();
  expect(ground.mock.calls.length).toBeLessThan(300);
});

it('stays exactly where it is when a unit in clear view is selected', () => {
  act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas), createElement(TableControls))));
  map = document.querySelector('canvas.map-canvas')!;
  const at = hexToPixel(own.pos, HEX_SIZE);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    for (const s of STANCES) {
      act(() => setStance(s));
      for (let i = 0; i < 5; i++) { act(() => vi.advanceTimersByTime(500)); now += 400; frame(); }
      for (let i = 0; i < 6; i++) {
        act(() => useGame.setState({ selection: null }));
        Object.assign(hook().camera, { x: at.x + 5.3 * i, y: at.y - 3.7 * i, zoom: 0.9 });
        frame();
        const before = { x: hook().camera.x, y: hook().camera.y };
        act(() => useGame.getState().select({ kind: 'unit', id: own.id }));
        act(() => vi.advanceTimersByTime(420));
        for (let k = 0; k < 6; k++) { now += 100; frame(); }
        expect({ x: hook().camera.x, y: hook().camera.y }).toEqual(before);
      }
    }
  } finally { vi.useRealTimers(); }
});

it.each([false, true])('waits for the focus frame before revealing a unit (mouse moved: %s)', (moved) => {
  const game = map.closest('.map-wrap')!.parentElement!;
  game.classList.add('game');
  const target = hexToPixel(other.pos, HEX_SIZE);
  act(() => centerOnWorld(target.x + 600, target.y));
  frame();
  expect(hook().toScreen(other.pos).x).toBeLessThan(100);
  const draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    act(() => useGame.setState({ selection: { kind: 'unit', id: other.id }, focus: { hex: other.pos, seq: 2 } }));
    now += 420; frame();
    expect(hook().camera.x).toBeCloseTo(target.x);
    act(() => vi.advanceTimersByTime(420));
    // A panel opens while the finished glide is still waiting for its first picture.
    const panel = game.appendChild(document.createElement('div'));
    panel.className = 'minimap';
    panel.getBoundingClientRect = () => new DOMRect(0, 0, W / 2, H);
    if (moved) { press('pointermove', 700, 400); press('pointermove', 730, 400); }
    draws.mockReturnValue(true);
    frame();
    expect(hook().toScreen(other.pos).x).toBeCloseTo(W / 2);
    rest();
    const x = hook().toScreen(other.pos).x;
    if (moved) expect(x).toBeCloseTo(W / 2);
    else expect(x).toBeGreaterThan(W / 2 + 100);
  } finally { vi.useRealTimers(); }
});

it('ticks visible solid movement at idle speed and stops when it leaves the camera', () => {
  act(() => useGame.setState({ selection: null }));
  for (let i = 0; i < 30; i++) frame();
  const present = vi.spyOn(surface, 'draw');
  surface.board.ambient = 4;
  for (let i = 0; i < 24; i++) frame();
  expect(present.mock.calls.length).toBeGreaterThan(0);
  expect(present.mock.calls.length).toBeLessThanOrEqual(2);
  surface.board.ambient = 8;
  present.mockClear();
  for (let i = 0; i < 24; i++) frame();
  expect(present).toHaveBeenCalledTimes(3);
  surface.board.ambient = 0;
  present.mockClear();
  for (let i = 0; i < 24; i++) frame();
  expect(present).not.toHaveBeenCalled();
});

it('leaves smoke over damaged roofs to the board clock, without ticking the painted overlay', () => {
  const view = useGame.getState().views![0];
  act(() => useGame.setState({ selection: null, views: [{ ...view, cities: view.cities.map((c) => ({ ...c, hp: 20 })) }] }));
  rest();
  vi.mocked(draw).mockClear();
  for (let i = 0; i < 10; i++) frame();
  expect(draw).not.toHaveBeenCalled();
  surface.board.ambient = 8;
  const present = vi.spyOn(surface, 'draw');
  for (let i = 0; i < 10; i++) frame();
  expect(present).toHaveBeenCalled();
});

it('keeps the solid pieces of the last frame for a partial repaint of the marks over them', () => {
  const units = new Map([[own.id, { x: 0, y: 0 }]]);
  const present = vi.spyOn(surface, 'draw').mockImplementation((input) => { input.modeledCities = new Set([3]); input.modeledUnits = units; return true; });
  // The siege ring pulses over a few boxes. The renderer does not draw for it.
  vi.mocked(draw).mockReturnValue({ ...drawn, ambient: [{ x: 200, y: 200, w: 40, h: 40 }] } as never);
  const view = useGame.getState().views![0];
  act(() => useGame.setState({ views: [{ ...view, cities: view.cities.map((c) => ({ ...c, detail: c.detail && { ...c.detail, attacked_last_turn: true } })) }] }));
  frame();
  present.mockClear();
  const clip = vi.spyOn(map.getContext('2d')!, 'clip');
  for (let i = 0; i < 5 && !clip.mock.calls.length; i++) frame();
  expect(clip).toHaveBeenCalled();
  expect(present).not.toHaveBeenCalled();
  expect(vi.mocked(draw).mock.lastCall![1]).toMatchObject({ modeledUnits: units, modeledCities: new Set([3]) });
});

it('orders a right-click move to the hex under the pointer on a turned table', () => {
  stand({ lean: 35, turn: 130 });
  const to = { q: 7, r: 9 }, p = hook().toScreen(to);
  act(() => { map.dispatchEvent(new MouseEvent('contextmenu', { clientX: p.x, clientY: p.y, bubbles: true, cancelable: true })); });
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: own.id, to }]);
});

it.each(['the selected unit', 'another unit', 'a city', 'an enemy', 'open ground'])('an Option press on %s leans and turns, and never selects, routes or orders', (what) => {
  const hex = { 'the selected unit': own.pos, 'another unit': other.pos, 'a city': town, 'an enemy': enemy.pos, 'open ground': { q: 6, r: 10 } }[what]!;
  const p = hook().toScreen(hex), before = useGame.getState(), at = { ...hook().camera };
  const same = () => {
    const s = useGame.getState();
    expect(s.selection).toEqual(before.selection); expect(s.orders).toEqual(before.orders); expect(s.mode).toBe(before.mode);
  };
  // A press alone, with each button.
  for (const button of [0, 1, 2]) { press('pointerdown', p.x, p.y, { altKey: true, button }); press('pointerup', p.x, p.y, { altKey: true, button }); same(); }
  act(() => { map.dispatchEvent(new MouseEvent('contextmenu', { clientX: p.x, clientY: p.y, altKey: true, bubbles: true, cancelable: true })); });
  same();
  expect(useStance.getState().stance).toEqual(NORMAL);
  // A drag, still leaning once Option is let go.
  press('pointerdown', p.x, p.y, { altKey: true });
  press('pointermove', p.x + 100, p.y - 60, { altKey: true });
  press('pointermove', p.x + 200, p.y - 60);
  frame();
  expect(document.querySelector('.is-routing')).toBeNull();
  expect(vi.mocked(draw).mock.lastCall![1].path).toBeNull();
  press('pointerup', p.x + 200, p.y - 60);
  same();
  expect(useStance.getState().stance).toEqual({ lean: 35, turn: -70 });
  expect({ x: hook().camera.x, y: hook().camera.y, zoom: hook().camera.zoom }).toEqual({ x: at.x, y: at.y, zoom: at.zoom });
});

it('a plain drag still routes from the selected unit, and pans from anywhere else', () => {
  const from = hook().toScreen(own.pos), to = hook().toScreen({ q: 7, r: 9 });
  press('pointerdown', from.x, from.y); press('pointermove', to.x, to.y); press('pointerup', to.x, to.y);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: own.id, to: { q: 7, r: 9 } }]);
  stand({ lean: 30, turn: 75 });
  const land = { q: 6, r: 10 }, a = hook().toScreen(land);
  press('pointerdown', a.x, a.y); press('pointermove', a.x - 90, a.y + 70); press('pointerup', a.x - 90, a.y + 70);
  frame();
  const b = hook().toScreen(land);
  expect(b.x).toBeCloseTo(a.x - 90, 1); expect(b.y).toBeCloseTo(a.y + 70, 1);
});

it.each([['a pinch', true, 3], ['two sliding fingers', false, 12], ['one step of a wheel', false, 1]])('%s holds the ground under the pointer in every frame, and ends where it was asked to', (_, pinch, events) => {
  stand({ lean: 30, turn: 75 });
  const hex = { q: 9, r: 8 }, a = hook().toScreen(hex), from = hook().camera.zoom, step = events === 1 ? -120 : -10;
  const zooms = [from];
  for (let i = 0; i < 60; i++) {
    if (i < events) wheel(a, step, pinch);
    frame();
    zooms.push(hook().camera.zoom);
    const b = hook().toScreen(hex);
    expect(b.x).toBeCloseTo(a.x, 1); expect(b.y).toBeCloseTo(a.y, 1);
  }
  const goal = from * Math.exp(-step * events * (pinch ? 0.012 : 0.0018));
  // It sets off in the first frame, only ever nears the goal, and never passes it.
  expect(zooms[1]).toBeGreaterThan(from);
  for (let i = 1; i < zooms.length; i++) expect(zooms[i]).toBeGreaterThanOrEqual(zooms[i - 1]);
  expect(zooms.at(-1)).toBeCloseTo(goal, 9);
  expect(Math.max(...zooms)).toBeLessThanOrEqual(goal + 1e-9);
});

it('a zoom turned back goes back at once', () => {
  const at = { x: 600, y: 400 };
  wheel(at, -120); frame(); frame();
  const far = hook().camera.zoom;
  wheel(at, 240); frame();
  expect(hook().camera.zoom).toBeLessThan(far);
});

it('a notch of the wheel takes the map all the way to the Empire map, and back, with no frame that stands still and none that leaps', () => {
  vi.mocked(empireZoomOn).mockReturnValue(true);
  const at = { x: 600, y: 400 };
  // To just outside the change.
  for (let i = 0; i < 40 && hook().camera.zoom > 0.75; i++) { wheel(at, 20); rest(); }
  for (const [way, end] of [[100, 1], [-100, 0], [100, 1]]) {
    const moved: number[] = [];
    let zoom = hook().camera.zoom;
    wheel(at, way);
    for (let i = 0; i < 150; i++) { frame(); const next = hook().camera.zoom; moved.push(Math.log(next / zoom) * -Math.sign(way)); zoom = next; }
    const last = moved.findLastIndex((by) => by !== 0), top = Math.max(...moved);
    expect(moved[0]).toBeGreaterThan(0);
    expect(hook().camera.table!.empire ?? 0).toBe(end);
    for (let i = 1; i < last; i++) { expect(moved[i]).toBeGreaterThan(0); expect(Math.abs(moved[i] - moved[i - 1])).toBeLessThan(top / 4); }
  }
  vi.mocked(empireZoomOn).mockReturnValue(false);
});

it('two jumps out of the Empire map, the second on the way in, end at the zoom the player plays at', () => {
  vi.mocked(empireZoomOn).mockReturnValue(true);
  const at = { x: 600, y: 400 }, jump = (q: number, r: number) => act(() => useGame.getState().jumpTo({ q, r }));
  const out = () => { for (let i = 0; i < 40 && hook().camera.table!.empire !== 1; i++) { wheel(at, 100); for (let j = 0; j < 20; j++) rest(); } };
  jump(5, 5); rest(); out();
  expect(hook().camera.table!.empire).toBe(1);
  jump(6, 6); for (let i = 0; i < 20; i++) rest();
  const play = hook().camera.zoom;
  expect(hook().camera.table!.empire ?? 0).toBe(0);
  out(); jump(6, 6);
  for (let i = 0; i < 200 && (hook().camera.table!.empire ?? 0) > 0; i++) frame();
  expect(hook().camera.zoom).toBeLessThan(play * 0.99);
  jump(8, 7); for (let i = 0; i < 20; i++) rest();
  expect(hook().camera.zoom).toBeCloseTo(play, 2);
  vi.mocked(empireZoomOn).mockReturnValue(false);
});

describe('the Empire map once a city opened from the list closes, in a window of 1000x600', () => {
  let home: Camera;
  const camera = () => { const { x, y, zoom, table } = hook().camera; return { x, y, zoom, empire: table!.empire ?? 0 }; };
  const apart = () => Math.hypot(camera().x - home.x, camera().y - home.y) * camera().zoom;
  const run = (ms: number) => { for (let i = 0; i < ms / 16; i++) frame(); };
  const open = (id: number) => act(() => useGame.setState({ selection: { kind: 'city', id } }));
  const close = () => act(() => useGame.setState({ selection: null }));
  /** Until the map has made room: that starts on a timer of its own. */
  const room = async () => { run(300); await act(async () => { await new Promise((done) => setTimeout(done, 450)); }); run(400); };
  const cities = () => useGame.getState().views![0]!.cities.filter((c) => c.owner === 0);
  const columns = (wide: boolean) => { act(() => useEmpirePanel.setState({ section: 'Cities', wide })); run(400); home = { ...hook().camera }; };

  beforeEach(async () => {
    vi.mocked(empireZoomOn).mockReturnValue(true);
    act(() => root.unmount());
    document.body.innerHTML = '';
    vi.stubGlobal('innerWidth', 1000);
    vi.mocked(HTMLElement.prototype.getBoundingClientRect).mockImplementation(function (this: HTMLElement) {
      return this.matches('.map-wrap, .map-canvas') ? new DOMRect(0, 0, 1000, 600) : this.matches('.empire-panel') ? new DOMRect(1000 - panelWidth(), 0, panelWidth(), 600)
        : this.matches('.test-city') && useGame.getState().selection ? new DOMRect(16, 72, 320, 512) : new DOMRect(0, 0, 0, 0);
    });
    // A city's name is measured before the map makes room for it.
    const marks = vi.mocked(HTMLCanvasElement.prototype.getContext).getMockImplementation()!, pen = new Proxy({} as Record<string, unknown>, {
      get: (o, k: string) => o[k] ?? (k === 'measureText' ? () => ({ width: 40, actualBoundingBoxAscent: 8, actualBoundingBoxDescent: 2 }) : k.startsWith('create') ? () => ({ addColorStop() {} }) : () => {}),
    });
    vi.mocked(HTMLCanvasElement.prototype.getContext).mockImplementation(function (this: HTMLCanvasElement, ...args: unknown[]) { return (marks as (...a: unknown[]) => unknown).apply(this, args) ?? pen; } as never);
    // All the land is known, so that its width decides the zoom, with a second city of the player's at its left.
    const view = structuredClone(useGame.getState().views![0]!), first = view.cities.find((c) => c.owner === 0)!;
    view.tiles.forEach((t) => { t.explored = true; });
    view.cities.push({ ...structuredClone(first), id: 9001, name: 'Second', is_capital: false, pos: { q: 1, r: 8 } });
    first.pos = { q: 0, r: 11 };
    useGame.setState({ views: [view], selection: null, focus: null });
    const host = document.body.appendChild(document.createElement('div'));
    host.className = 'game';
    root = createRoot(host);
    act(() => root.render(createElement('div', null, createElement(MapCanvas), createElement(EmpireView), createElement('div', { className: 'left-dock' }, createElement('div', { className: 'test-city' })))));
    map = host.querySelector('canvas.map-canvas')!;
    frame();
    act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '3d' })); });
    await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('3d'); });
    frame();
    act(() => goTo(true));
    run(3000);
    expect(camera().empire).toBe(1);
  });
  afterEach(() => { vi.mocked(empireZoomOn).mockReturnValue(false); act(() => useEmpirePanel.setState({ shown: false, section: 'Overview', wide: false })); });

  it('goes back to the middle beside the wide table, and never begins to leave', async () => {
    columns(true);
    expect(panelWidth()).toBe(560);
    open(cities()[0]!.id);
    await room();
    expect([panelWidth(), apart() > 20]).toEqual([352, true]);
    close();
    let least = 1, leap = 0;
    for (let i = 0, was = camera(); i < 60; i++) {
      frame();
      const at = camera();
      least = Math.min(least, at.empire);
      leap = Math.max(leap, Math.hypot(at.x - was.x, at.y - was.y) * at.zoom);
      was = at;
    }
    run(1500);
    expect([panelWidth(), least, camera().empire]).toEqual([560, 1, 1]);
    expect(camera().zoom).toBeCloseTo(home.zoom, 9);
    expect(apart()).toBeLessThan(0.01);
    expect(leap).toBeLessThan(60);
  });

  it('goes back also when a second city opened while it was on its way', async () => {
    columns(false);
    open(cities()[0]!.id);
    await room();
    expect(apart()).toBeGreaterThan(20);
    close();
    run(80);
    expect(apart()).toBeGreaterThan(1);
    open(cities()[1]!.id);
    await room();
    close();
    run(600);
    expect(apart()).toBeLessThan(0.01);
  });

  it('stays where Fit world put it', async () => {
    // To someone who knows little of a large land, the whole world is farther off than all they know.
    const view = useGame.getState().views![0]!;
    act(() => useGame.setState({ views: [{ ...view, tiles: view.tiles.map((t, i) => ({ ...t, explored: i % view.width < 8 && Math.abs(Math.floor(i / view.width) - 9) < 3 })) }] }));
    for (const empire of [false, true]) { act(() => goTo(empire)); run(3000); }
    columns(false);
    open(cities()[0]!.id);
    await room();
    expect(apart()).toBeGreaterThan(20);
    act(() => useGame.setState((s) => ({ observer: { ...s.observer, fitWorldSeq: (s.observer.fitWorldSeq ?? 0) + 1 } })));
    run(50);
    const fitted = camera();
    expect([fitted.empire, apart() > 1]).toEqual([1, true]);
    close();
    run(600);
    expect(camera()).toEqual(fitted);
  });
});

it('a turn just outside the change does not begin it', () => {
  vi.mocked(empireZoomOn).mockReturnValue(true);
  // A strip of known land, which fits closer in one way round than the other.
  const s = useGame.getState(), view = s.views![0]!;
  act(() => useGame.setState({ views: [{ ...view, tiles: view.tiles.map((t, i) => ({ ...t, explored: Math.abs(Math.floor(i / view.width) - 9) < 3 })) }] }));
  act(() => setStance({ lean: 50, turn: 90 })); rest();
  const from = { x: 600, y: 400 };
  for (let i = 0; i < 80; i++) { const { zoom } = hook().camera; wheel(from, 10); rest(); if (hook().camera.table!.empire) { wheel(from, -200); rest(); break; } expect(hook().camera.zoom).toBeLessThan(zoom); }
  const zoom = hook().camera.zoom;
  expect(hook().camera.table!.empire ?? 0).toBe(0);
  for (let turn = 90; turn >= -90; turn -= 15) { act(() => setStance({ lean: 50, turn })); rest(); expect([hook().camera.zoom, hook().camera.table!.empire ?? 0]).toEqual([zoom, 0]); }
  vi.mocked(empireZoomOn).mockReturnValue(false);
});

it('stays the 3D map until the Medieval Age, opens without starting the zoom itself, and locks again in an earlier turn', async () => {
  const at = { x: W / 2, y: H / 2 }, share = () => hook().camera.table!.empire ?? 0;
  const age = (world_age: number) => { act(() => useGame.setState((s) => ({ views: s.views!.map((v) => ({ ...v, world_age })) }))); rest(); };
  const out = () => { for (let i = 0; i < 40; i++) { wheel(at, 100); rest(); } };
  // How far out the map goes without the Empire view.
  age(EMPIRE_AGE - 1);
  out();
  const stops = hook().camera.zoom;
  for (let i = 0; i < 20; i++) { wheel(at, -100); rest(); }
  vi.mocked(empireSwitchOn).mockReturnValue(true);
  vi.mocked(empireZoomOn).mockImplementation(() => empireOpenIn(useGame.getState()));
  age(EMPIRE_AGE - 1);
  out();
  expect([hook().camera.zoom, share()]).toEqual([stops, 0]);
  act(() => goTo(true)); rest();
  expect(share()).toBe(0);
  document.body.firstElementChild!.className = 'game';
  act(() => toggleWholeMap()); rest();
  expect([useWholeMap.getState().on, share()]).toEqual([true, 0]);
  const before = hook().camera.zoom;
  age(EMPIRE_AGE);
  expect([hook().camera.zoom, share()]).toEqual([before, 0]);
  for (let i = 0; i < 40 && share() !== 1; i++) { wheel(at, 100); for (let j = 0; j < 20; j++) rest(); }
  expect(share()).toBe(1);
  const far = hook().camera.zoom;
  age(EMPIRE_AGE - 1);
  expect(share()).toBe(0);
  expect(hook().camera.zoom).toBeGreaterThan(far);
  act(() => goTo(true)); rest();
  expect(share()).toBe(0);
  vi.mocked(empireSwitchOn).mockReturnValue(false);
  vi.mocked(empireZoomOn).mockReset().mockReturnValue(false);
});

describe('the lock of the Empire view', () => {
  const share = () => hook().camera.table?.empire ?? 0;
  const age = (world_age: number) => { act(() => useGame.setState((s) => ({ views: s.views!.map((v) => ({ ...v, world_age })) }))); rest(); };
  beforeEach(() => {
    vi.mocked(empireSwitchOn).mockReturnValue(true);
    vi.mocked(empireZoomOn).mockImplementation(() => empireOpenIn(useGame.getState()));
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas), createElement(MapControls))));
    map = document.querySelector('canvas.map-canvas')!;
    act(() => { forgetWholeMap(); useEmpire.setState({ ready: true }); });
  });
  afterEach(() => { vi.mocked(empireSwitchOn).mockReturnValue(false); vi.mocked(empireZoomOn).mockReset().mockReturnValue(false); act(() => useEmpire.setState({ ready: false, empire: false, under: false })); });

  it('leaves nothing of the later turn on the screen when an earlier one is loaded from the Empire view', async () => {
    const wiped = vi.fn(), paper = document.querySelector<HTMLCanvasElement>('canvas.empire-layer')!;
    paper.getContext = (() => ({ save() {}, restore() {}, resetTransform() {}, clearRect: wiped })) as never;
    age(EMPIRE_AGE);
    act(() => goTo(true)); rest();
    expect(share()).toBe(1);
    const far = hook().camera.zoom;
    wiped.mockClear();
    // As loading does: another client, its own view, and a move to the unit it selects, far from the middle of the map.
    const s = useGame.getState(), client = new FixtureClient();
    const there = { q: 1, r: 1 };
    act(() => useGame.setState({ client, selection: { kind: 'unit', id: own.id }, focus: { hex: there, seq: 9 },
      views: s.views!.map((v) => ({ ...v, world_age: EMPIRE_AGE - 1, turn: v.turn - 1, units: v.units.map((u) => u.id === own.id ? { ...u, pos: there } : u) })) }));
    expect(wiped).toHaveBeenCalled();
    await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('3d'); });
    rest();
    expect([share(), useEmpire.getState().empire, useEmpire.getState().under, map.style.opacity]).toEqual([0, false, false, '']);
    expect(hook().camera.zoom).toBeGreaterThan(far);
    const p = hook().toScreen(there);
    expect([p.x > 0 && p.x < W, p.y > 0 && p.y < H]).toEqual([true, true]);
  });
  it.each(['the button', 'M', 'the command bar'])('goes back with %s from a whole map shown before it opened', (how) => {
    age(EMPIRE_AGE - 1);
    act(() => toggleWholeMap()); rest();
    const left = useWholeMap.getState().home!;
    expect(hook().camera.zoom).not.toBeCloseTo(left.zoom);
    age(EMPIRE_AGE);
    act(() => {
      if (how === 'the button') document.querySelector<HTMLButtonElement>('.whole-map')!.click();
      else if (how === 'M') toggleWholeMap();
      else destinations(useGame.getState(), () => {}, () => {}).find((r) => r.label === 'Go back on the map')!.go();
    });
    rest();
    expect(share()).toBe(0);
    expect(hook().camera).toMatchObject(left);
    // Empire does the same now, so the button is gone with the way back.
    expect(document.querySelector('.whole-map')).toBeNull();
    // The next press has nowhere to go back to.
    act(() => toggleWholeMap()); rest();
    expect(share()).toBe(1);
    act(() => toggleWholeMap()); rest();
    expect(share()).toBe(0);
  });
  it('keeps the Whole map button until Empire does the same, and always on the 2D map', () => {
    const button = () => document.querySelector('.whole-map');
    age(EMPIRE_AGE - 1);
    expect(button()).not.toBeNull();
    age(EMPIRE_AGE);
    expect(button()).toBeNull();
    act(() => useEmpire.setState({ ready: false }));
    expect(button()).not.toBeNull();
  });
  it('the command bar lists one way to each place, also when the wheel went there', () => {
    const at = { x: W / 2, y: H / 2 }, names = ['Whole map', 'Go back on the map', 'Empire view', 'Tactical view'];
    const rows = () => destinations(useGame.getState(), () => {}, () => {}), listed = () => rows().map((r) => r.label).filter((l) => names.includes(l));
    const first = (words: string) => searchDestinations(rows(), words)[0]?.label;
    age(EMPIRE_AGE - 1);
    expect(listed()).toEqual(['Whole map', 'Empire view']);
    age(EMPIRE_AGE);
    expect(listed()).toEqual(['Empire view']);
    expect([first('whole map'), first('explored')]).toEqual(['Empire view', 'Empire view']);
    for (let i = 0; i < 40 && share() !== 1; i++) { wheel(at, 100); for (let j = 0; j < 20; j++) rest(); }
    expect([share(), useWholeMap.getState().on]).toEqual([1, false]);
    expect(listed()).toEqual(['Tactical view']);
    expect([first('whole map'), first('go back')]).toEqual(['Tactical view', 'Tactical view']);
    act(() => rows().find((r) => r.label === 'Tactical view')!.go()); rest();
    expect(share()).toBe(0);
    // The whole map of before the view opened still has its way back.
    age(EMPIRE_AGE - 1);
    act(() => toggleWholeMap()); rest();
    age(EMPIRE_AGE);
    expect(listed()).toEqual(['Go back on the map', 'Empire view']);
  });
  it('puts the card of the tile under the mouse away for the introduction, and for no other big moment', async () => {
    act(() => useGame.setState({ selection: null }));
    vi.mocked(empireSwitchOn).mockReturnValue(false);
    vi.mocked(empireZoomOn).mockReturnValue(false);
    const p = hook().toScreen(own.pos);
    press('pointermove', p.x, p.y);
    const card = () => document.querySelector('.tilecard');
    await vi.waitFor(() => { frame(); expect(card()).not.toBeNull(); }, { timeout: 3000 });
    const says = (id: string) => act(() => { useChat.setState({ advice: { id } as never }); useAsk.setState({ talking: 'audience' }); });
    says('moment:war');
    expect(card()).not.toBeNull();
    act(() => useAsk.setState({ talking: null }));
    says(EMPIRE_INTRO);
    expect(card()).toBeNull();
    act(() => { useAsk.setState({ talking: null }); useChat.setState(NO_CHAT); });
  });
});

describe('a double click on the Empire map', () => {
  const at = { x: 600, y: 400 }, touch = { pointerType: 'touch' };
  const pause = (ms: number) => act(() => { now += ms; vi.advanceTimersByTime(ms); });
  const tap = (p: { x: number; y: number }, more: PointerEventInit = {}) => { press('pointerdown', p.x, p.y, more); press('pointerup', p.x, p.y, more); };
  const twice = (p: { x: number; y: number }, more: PointerEventInit = {}) => { tap(p, more); pause(150); tap(p, more); };
  const share = () => hook().camera.table!.empire ?? 0, chosen = () => useGame.getState().selection;
  /** Down in the 3D map, with the tile in the middle of the screen. */
  const downAt = (hex: Hex) => {
    for (let i = 0; i < 200; i++) frame();
    const p = hook().toScreen(hex);
    expect(share()).toBe(0); expect(hook().camera.zoom).toBeCloseTo(1, 6);
    expect(p.x).toBeCloseTo(W / 2, 0); expect(p.y).toBeCloseTo(H / 2, 0);
    expect(useGame.getState().orders[0]).toEqual([]);
  };
  beforeEach(() => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    vi.mocked(empireZoomOn).mockReturnValue(true);
    for (let i = 0; i < 40 && hook().camera.zoom > 0.75; i++) { wheel(at, 20); rest(); }
    wheel(at, 100);
    for (let i = 0; i < 150; i++) frame();
    expect(share()).toBe(1);
  });
  afterEach(() => { vi.mocked(empireZoomOn).mockReturnValue(false); vi.useRealTimers(); useMissionsUi.setState({ live: false }); });

  it.each(['mouse', 'touch'])('goes down to a city, a unit and empty land, and what the first click chose stays chosen (%s)', (pointerType) => {
    act(() => useGame.setState({ selection: null }));
    const city = useGame.getState().views![0].cities.find((c) => hexEq(c.pos, town))!;
    for (const [hex, selection] of [[town, { kind: 'city', id: city.id }], [other.pos, { kind: 'unit', id: other.id }]] as const) {
      act(() => useGame.setState({ selection: null }));
      const p = hook().toScreen(hex);
      tap(p, { pointerType });
      expect(chosen()).toEqual(selection);
      pause(150); tap(p, { pointerType });
      expect(chosen()).toEqual(selection);
      downAt(hex);
      wheel(at, 100); for (let i = 0; i < 200; i++) frame();
      wheel(at, 100); for (let i = 0; i < 200; i++) frame();
      expect(share()).toBe(1);
    }
    act(() => useGame.setState({ selection: null }));
    twice(hook().toScreen({ q: 6, r: 10 }), { pointerType });
    downAt({ q: 6, r: 10 });
  });

  it('on empty land a single click lets go of the selection at once, and a double click keeps it, however late a busy page handles the second', () => {
    const p = hook().toScreen({ q: 6, r: 10 }), before = chosen();
    expect(before).not.toBeNull();
    tap(p); expect(chosen()).toBeNull();
    pause(400);
    act(() => useGame.setState({ selection: before }));
    const made = now + 150;
    tap(p); pause(900);
    for (const type of ['pointerdown', 'pointerup']) press(type, p.x, p.y, {}, made);
    expect(chosen()).toEqual(before);
    downAt({ q: 6, r: 10 });
  });

  it('what the player does right after a click on empty land stands', () => {
    const p = hook().toScreen({ q: 6, r: 10 }), unit = { kind: 'unit' as const, id: own.id };
    act(() => useGame.getState().select(unit));
    tap(p); pause(100);
    act(() => { useGame.getState().select(unit); useGame.getState().setMode('move'); });
    pause(400);
    expect(chosen()).toEqual(unit);
    expect(useGame.getState().mode).toBe('move');
  });

  const pressPanel = () => act(() => { document.body.dispatchEvent(Object.defineProperty(new PointerEvent('pointerdown', { clientX: 40, clientY: 90, button: 0, bubbles: true }), 'timeStamp', { value: now })); });
  const set = (to: Partial<ReturnType<typeof useGame.getState>>) => act(() => useGame.setState(to));
  it.each<[string, () => void]>([
    ['the turn ends', () => { const v = useGame.getState().views![0]; set({ views: [{ ...v, turn: v.turn + 1 }] }); }],
    ['another seat takes over', () => { const v = useGame.getState().views![0]; set({ views: [v, { ...v }], orders: [[], []], seat: 1 }); }],
    ['an order is given', () => set({ orders: [[{ type: 'Fortify', unit: own.id } as never]] })],
    ['a right click', () => { press('pointerdown', 500, 90, { button: 2 }); press('contextmenu', 500, 90, { button: 2 }); press('pointerup', 500, 90, { button: 2 }); }],
    ['Escape', () => key('keydown', 'Escape')],
    ['another key', () => key('keydown', 'f')],
    ['a press on a panel', pressPanel],
    ['the wheel', () => wheel(at, 20)],
    ['another unit is chosen and let go of', () => { key('keydown', '.'); act(() => useGame.getState().select({ kind: 'unit', id: other.id })); key('keydown', 'Escape'); act(() => useGame.getState().select(null)); }],
    ['another unit is chosen', () => act(() => useGame.getState().select({ kind: 'unit', id: other.id }))],
  ])('two quick clicks with something between them are two clicks: %s', (_, between) => {
    for (const more of [{}, touch]) {
      act(() => useGame.setState({ selection: null }));
      // On empty land the first click lets go of a city, which no tap sends anywhere.
      act(() => useGame.getState().select({ kind: 'city', id: useGame.getState().views![0].cities.find((c) => hexEq(c.pos, town))!.id }));
      const p = hook().toScreen({ q: 6, r: 10 });
      tap(p, more); expect(chosen()).toBeNull();
      pause(50); between(); pause(50); tap(p, more);
      for (let i = 0; i < 200; i++) frame();
      // Another seat's map may still be opening.
      expect(hook().camera.table?.empire ?? 1).toBe(1);
      expect(chosen()?.kind).not.toBe('city');
      pause(1000);
      if (useGame.getState().seat) break;
      set({ orders: [[]] });
    }
  });

  it.each([
    ['a move', () => useGame.getState().setMode('move')],
    ['a shot', () => useGame.getState().setMode('ranged')],
    ['a ping', () => useGame.setState({ pingMode: true })],
    ['a mission', () => useMissionsUi.setState({ live: true })],
  ])('a quick click that picks a place for %s is not the second of a double click', (_, arm) => {
    act(() => useGame.setState({ selection: null }));
    const to = { q: own.pos.q + 1, r: own.pos.r }, a = hook().toScreen(own.pos), b = hook().toScreen(to);
    // Either side of the edge the two hexes share, as near as two clicks on one place may be.
    const p = { x: a.x * 0.8 + b.x * 0.2, y: a.y }, next = { x: a.x * 0.2 + b.x * 0.8, y: b.y };
    expect(Math.hypot(next.x - p.x, next.y - p.y)).toBeLessThan(24);
    tap(p); expect(chosen()).toEqual({ kind: 'unit', id: own.id });
    act(arm); pause(150); tap(next);
    for (let i = 0; i < 200; i++) frame();
    expect(share()).toBe(1);
    if (_ === 'a move') expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: own.id, to }]);
  });

  it.each(['mouse', 'touch'])('goes by when the clicks were made, however late a busy page handles the second (%s)', (pointerType) => {
    act(() => useGame.setState({ selection: null }));
    const p = hook().toScreen(town), made = now + 150;
    tap(p, { pointerType }); pause(900);
    for (const type of ['pointerdown', 'pointerup']) press(type, p.x, p.y, { pointerType }, made);
    downAt(town);
  });

  it('goes down to a city although its panel opened under the pointer, and presses nothing there', () => {
    act(() => useGame.setState({ selection: null }));
    const p = hook().toScreen(town), panel = document.body.appendChild(document.createElement('button')), pressed = vi.fn();
    for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click']) panel.addEventListener(type, pressed);
    const on = (gap: number) => {
      tap(p); pause(gap);
      act(() => { for (const type of ['pointerdown', 'mousedown', 'pointerup', 'mouseup', 'click'])
        panel.dispatchEvent(Object.defineProperty(new (type.startsWith('p') ? PointerEvent : MouseEvent)(type, { clientX: p.x, clientY: p.y, button: 0, bubbles: true, cancelable: true }), 'timeStamp', { value: now })); });
    };
    on(450);
    expect(pressed).toHaveBeenCalledTimes(5);
    pause(500); pressed.mockClear();
    on(150);
    expect(pressed).not.toHaveBeenCalled();
    downAt(town);
    act(() => panel.click());
    expect(pressed).toHaveBeenCalled();
  });

  it('two slow clicks, or two places, are two clicks', () => {
    const p = hook().toScreen({ q: 6, r: 10 });
    tap(p); pause(310); tap(p); pause(150);
    tap({ x: p.x + 60, y: p.y }); pause(400); rest();
    expect(share()).toBe(1);
  });

  it('a quick second tap never confirms the order a first one previews, and a slow one still does', () => {
    const p = hook().toScreen({ q: 7, r: 9 });
    twice(p, touch);
    downAt({ q: 7, r: 9 });
    wheel(at, 100); for (let i = 0; i < 200; i++) frame();
    wheel(at, 100); for (let i = 0; i < 200; i++) frame();
    expect(share()).toBe(1);
    act(() => useGame.setState({ selection: null })); act(() => useGame.setState({ selection: { kind: 'unit', id: own.id } }));
    const again = hook().toScreen({ q: 7, r: 9 });
    tap(again, touch); pause(400); tap(again, touch);
    expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: own.id, to: { q: 7, r: 9 } }]);
    expect(share()).toBe(1);
  });

  it('a double tap leaves no order waiting for one more tap', () => {
    act(() => useGame.getState().select({ kind: 'unit', id: own.id }));
    const hex = { q: 7, r: 9 }, p = hook().toScreen(hex);
    tap(p, touch);
    expect(useMapTouch.getState().tapPreview).not.toBeNull();
    pause(150); tap(p, touch);
    downAt(hex);
    expect(chosen()).toEqual({ kind: 'unit', id: own.id });
    expect(useMapTouch.getState()).toMatchObject({ touchInfo: null, tapPreview: null });
    pause(1000); tap(hook().toScreen(hex), touch);
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it('during the change it goes to the tile under the first click, either way', () => {
    wheel(at, -100);
    for (let i = 0; i < 12; i++) frame();
    expect(share()).toBeGreaterThan(0); expect(share()).toBeLessThan(1);
    const hex = hook().hexAt(500, 300);
    tap({ x: 500, y: 300 }); for (let i = 0; i < 8; i++) frame();
    tap({ x: 500, y: 300 });
    downAt(hex);
  });

  it('unknown land is gone to and stays unknown', () => {
    const view = useGame.getState().views![0], hex = { q: 7, r: 9 }, i = tileIndex(hex, view.width, view.height);
    act(() => useGame.setState({ selection: null, views: [{ ...view, tiles: view.tiles.map((t, k) => k === i ? { ...t, explored: false, visible: false } : t) }] }));
    rest();
    twice(hook().toScreen(hex));
    downAt(hex);
    expect(chosen()).toBeNull();
    expect(useGame.getState().views![0].tiles[i].explored).toBe(false);
  });
});

describe('the Empire map at rest', () => {
  const at = { x: 600, y: 400 }, share = () => hook().camera.table!.empire ?? 0;
  const go = (notch: number, count = 1) => { for (let i = 0; i < count; i++) wheel(at, notch); };
  /** Known land: what lies this near the middle, so that more can be found. */
  const know = (near: number) => {
    const view = useGame.getState().views![0]!;
    act(() => useGame.setState({ views: [{ ...view, tiles: view.tiles.map((t, i) => ({ ...t, explored: Math.abs(Math.floor(i / view.width) - 9) < near && Math.abs(i % view.width - 9) < near })) }] }));
  };
  const enter = () => {
    for (let i = 0; i < 40 && hook().camera.zoom > 0.75; i++) { wheel(at, 20); rest(); }
    for (let n = 0; n < 4 && share() < 1; n++) { go(100); for (let i = 0; i < 150; i++) frame(); }
    expect(share()).toBe(1);
  };
  beforeEach(() => { vi.mocked(empireZoomOn).mockReturnValue(true); });
  afterEach(() => { vi.mocked(empireSwitchOn).mockReturnValue(false); vi.mocked(empireZoomOn).mockReturnValue(false); });

  it('stays the Empire map when land is found that needs more room', () => {
    know(8); rest(); enter();
    const before = hook().camera.zoom;
    know(40);
    for (let i = 0; i < 60; i++) { frame(); expect(share()).toBe(1); }
    expect(hook().camera.zoom).toBeLessThan(before);
  });

  it('shows all the land again when a player who is out looks through other eyes, from God view to one empire and back', async () => {
    know(4); rest(); enter();
    const s = useGame.getState(), mine = s.views![0]!, spectator = (perspective: 'god' | number) => ({ unlocked: true, watching: true, perspective, seatPlayer: 0 });
    /** What `setSpectatorPerspective` changes, in one step. */
    // As with the real one, a board can't be asked anything once its renderer is gone.
    const freed = () => { throw new Error('null pointer passed to rust'); };
    const mortal = (at: MapSurface) => Object.assign(at, { dispose: () => { Object.assign(at.board, { look: freed, matrix: freed }); } });
    mortal(surface);
    vi.mocked(createMapSurface).mockImplementation(async () => mortal({ ...surface, board: new Board(tableStandIn(mine.width, mine.height, 0)) }));
    const shown = vi.spyOn(surface, 'draw'), look = async (more: Partial<ReturnType<typeof useGame.getState>>) => {
      act(() => useGame.setState(more));
      await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('3d'); });
      rest();
      const v = useGame.getState().views![0]!, { camera } = hook(), land = knownLand(v, camera.table!.turn), on = openMiddle({ w: W, h: H });
      expect(share()).toBe(1);
      expect(shown.mock.lastCall![0].view).toBe(v);
      const p = worldToScreen(camera, W, H, land.x, land.y);
      expect(p.x).toBeCloseTo(on.x, 0); expect(p.y).toBeCloseTo(on.y, 0);
      return camera.zoom;
    };
    const some = (from: number) => ({ ...mine, tiles: mine.tiles.map((t, i) => ({ ...t, explored: i % mine.width >= from && i % mine.width < from + 7 })) });
    const all = { ...mine, tiles: mine.tiles.map((t) => ({ ...t, explored: true })) };
    const near = hook().camera.zoom, far = await look({ spectator: spectator('god'), views: [all] });
    expect(far).toBeLessThan(near);
    expect(await look({ spectator: spectator(1), views: [some(1)], focus: { hex: { q: 2, r: 2 }, seq: 2 } })).toBeGreaterThan(far);
    expect(await look({ spectator: spectator('god'), views: [{ ...all }] })).toBeCloseTo(far);
    // A place the player asks for afterwards still leads there.
    act(() => useGame.setState({ focus: { hex: { q: 8, r: 11 }, seq: 3 } }));
    for (let i = 0; i < 200; i++) frame();
    expect(share()).toBe(0);
  });

  it('does not draw the 3D land again for a ring that breathes round a city under siege, or round the selected unit', () => {
    vi.mocked(empireSwitchOn).mockReturnValue(true);
    const view = useGame.getState().views![0]!;
    act(() => useGame.setState({ views: [{ ...view, world_age: EMPIRE_AGE, cities: view.cities.map((c) => ({ ...c, detail: c.detail && { ...c.detail, attacked_last_turn: true } })) }] }));
    const ctx = map.getContext('2d')!;
    vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) { return this.parentElement === map.parentElement ? ctx : null; } as never);
    enter(); rest();
    for (const selection of [null, { kind: 'unit', id: own.id }] as const) {
      act(() => useGame.setState({ selection })); rest();
      const present = vi.spyOn(surface, 'draw');
      present.mockClear(); vi.mocked(drawEmpire).mockClear();
      for (let i = 0; i < 60; i++) frame();
      expect(vi.mocked(drawEmpire).mock.calls.length).toBeGreaterThan(10);
      expect(present).not.toHaveBeenCalled();
    }
  });

  it('a press that stops the zoom of a wheel lets go to the nearer end, not to where the wheel was turned', () => {
    for (let i = 0; i < 40 && hook().camera.zoom > 0.75; i++) { wheel(at, 20); rest(); }
    go(100);
    for (let i = 0; i < 150 && share() < 0.1; i++) frame();
    expect(share()).toBeLessThan(0.45);
    press('pointerdown', at.x, at.y); frame(); press('pointermove', at.x + 30, at.y); frame();
    press('pointerup', at.x + 30, at.y);
    for (let i = 0; i < 200; i++) frame();
    expect(share()).toBe(0);
  });

  it('a hold after a deferred frame sets off from the view shown, with the lean it was shown with', () => {
    for (let i = 0; i < 40 && hook().camera.zoom > 0.75; i++) { wheel(at, 20); rest(); }
    go(100);
    for (let i = 0; i < 150 && share() < 0.3; i++) frame();
    const seen = { ...hook().camera, table: { ...hook().camera.table! } }, draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
    for (let i = 0; i < 8; i++) frame();
    expect(hook().camera.table!.empire).not.toBe(seen.table.empire);
    press('pointerdown', at.x, at.y);
    const { x, y, zoom, table } = hook().camera;
    expect({ x, y, zoom, empire: table!.empire, lean: table!.lean }).toEqual({ x: seen.x, y: seen.y, zoom: seen.zoom, empire: seen.table.empire, lean: seen.table.lean });
    draws.mockReturnValue(true);
    press('pointerup', at.x, at.y);
  });
});

it('with the Empire map off, two quick clicks are two clicks', () => {
  const s = useGame.getState(), from = { ...hook().camera }, p = hook().toScreen({ q: 6, r: 10 });
  expect(s.selection).not.toBeNull();
  click(p.x, p.y);
  expect(useGame.getState().selection).toBeNull();
  click(p.x, p.y); rest();
  expect(hook().camera).toMatchObject({ x: from.x, y: from.y, zoom: from.zoom });
});

it('a drag takes over from a zoom and a turn at once, and holds the ground', () => {
  wheel({ x: 300, y: 300 }, -120);
  act(() => setStance({ lean: 40, turn: 60 }));
  frame(); frame(); frame();
  const land = { q: 6, r: 10 }, a = hook().toScreen(land);
  press('pointerdown', a.x, a.y); press('pointermove', a.x + 40, a.y + 30);
  frame();
  const { zoom, table } = hook().camera, b = hook().toScreen(land);
  expect(table!.turn).toBeGreaterThan(0); expect(table!.turn).toBeLessThan(60);
  expect(b.x).toBeCloseTo(a.x + 40, 0); expect(b.y).toBeCloseTo(a.y + 30, 0);
  rest();
  expect(hook().camera.zoom).toBe(zoom);
  expect(hook().camera.table).toMatchObject({ lean: table!.lean, turn: table!.turn });
  expect(useStance.getState().stance).toEqual({ lean: table!.lean, turn: table!.turn });
});

it.each(['a zoom', 'a jump to a unit'])('an Option drag takes over from %s at once', (what) => {
  if (what === 'a zoom') wheel({ x: 300, y: 300 }, -120);
  else act(() => useGame.setState({ focus: { hex: { q: 14, r: 12 }, seq: 2 } }));
  frame(); frame(); frame();
  const land = hook().hexAt(600, 400), seen = hook().toScreen(land);
  press('pointerdown', 600, 400, { altKey: true });
  for (let i = 0; i < 3; i++) { frame(); expect(hook().toScreen(land)).toEqual(seen); }
  const { x, y, zoom } = hook().camera;
  press('pointermove', 700, 400, { altKey: true });
  rest();
  expect(hook().camera).toMatchObject({ x, y, zoom, table: { lean: NORMAL.lean, turn: -35 } });
  press('pointerup', 700, 400, { altKey: true });
});

it.each([[false, 0], [true, 0], [false, 4], [true, 4]])('a zoom (pinch: %s) that takes over from a jump holds the ground the player sees, %i frames behind', (pinch, late) => {
  const before = hook().camera.x;
  act(() => useGame.setState({ focus: { hex: { q: 14, r: 12 }, seq: 2 } }));
  frame(); frame(); frame(); frame();
  expect(hook().camera.x).toBeGreaterThan(before + 20);
  const draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  for (let i = 0; i < late; i++) frame();
  const at = { x: 600, y: 400 }, land = hook().hexAt(at.x, at.y), a = hook().toScreen(land);
  wheel(at, -10, pinch);
  draws.mockReturnValue(true);
  // The zoom itself is small: at 40 px from the pointer it moves the land by a pixel or two.
  for (let i = 0; i < 12; i++) { frame(); const b = hook().toScreen(land); expect(Math.hypot(b.x - a.x, b.y - a.y)).toBeLessThan(6); }
  rest();
  expect(hook().hexAt(at.x, at.y)).toEqual(land);
});

it('an Option drag stops the last few pixels a released key still ran', () => {
  key('keydown', 'd');
  for (let i = 0; i < 30; i++) frame();
  key('keyup', 'd');
  const land = hook().hexAt(600, 400), seen = hook().toScreen(land);
  press('pointerdown', 600, 400, { altKey: true });
  for (let i = 0; i < 6; i++) { frame(); expect(hook().toScreen(land)).toEqual(seen); }
  const { x, y } = hook().camera;
  press('pointermove', 700, 400, { altKey: true });
  rest();
  expect(hook().camera).toMatchObject({ x, y });
  press('pointerup', 700, 400, { altKey: true });
});

// 15 frames on, the jump is over and no frame has shown its end.
it.each(['the other key', 'a press', 'another jump'].flatMap((what) => [0, 4, 15].map((late) => [what, late] as const)))('%s takes over from a jump where the player sees the view, %i frames behind', (what, late) => {
  const { x, y } = hook().camera, land = hook().hexAt(600, 400);
  act(() => centerOnWorld(x + 600, y, true));
  frame(); frame(); frame();
  const draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  for (let i = 0; i < late; i++) frame();
  const seen = hook().toScreen(land).x;
  expect(seen).toBeLessThan(580);
  if (what === 'the other key') key('keydown', 'a');
  else if (what === 'a press') press('pointerdown', 600, 400);
  else act(() => centerOnWorld(x, y, true));
  draws.mockReturnValue(true);
  let last = seen;
  for (let i = 0; i < 4; i++) {
    frame();
    // The land never slips on to the left, where the jump took it.
    expect(hook().toScreen(land).x).toBeGreaterThanOrEqual(last - 0.01);
    last = hook().toScreen(land).x;
  }
  if (what === 'a press') expect(last).toBeCloseTo(seen, 6);
  else expect(last).toBeGreaterThan(seen + 5);
  key('keyup', 'a');
  press('pointerup', 600, 400);
});

it('a wheel step adds to a zoom that ended before a frame could show it', () => {
  const at = { x: 300, y: 300 }, from = hook().camera.zoom, draws = vi.spyOn(surface, 'draw');
  wheel(at, -60);
  frame();
  draws.mockReturnValue('defer');
  for (let i = 0; i < 40; i++) frame();
  const land = hook().hexAt(at.x, at.y);
  wheel(at, -60);
  draws.mockReturnValue(true);
  rest();
  expect(hook().camera.zoom).toBeCloseTo(from * Math.exp(120 * 0.0018), 9);
  expect(hook().hexAt(at.x, at.y)).toEqual(land);
});

it('a glide from the minimap ends in the first frame after animations go off', () => {
  const { x, y } = hook().camera;
  act(() => centerOnWorld(x + 300, y, true));
  frame(); frame(); frame();
  expect(hook().camera.x).toBeLessThan(x + 299);
  act(() => useCombatFx.setState({ enabled: false }));
  frame();
  expect(hook().camera).toMatchObject({ x: x + 300, y });
});

it.each([false, true])('a drag (with Option: %s) takes hold of the last frame shown, not of one still waiting to be drawn', (altKey) => {
  const land = { q: 6, r: 10 };
  wheel({ x: 200, y: 200 }, -240);
  act(() => setStance({ lean: 30, turn: 90 }));
  frame(); frame(); frame();
  const draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  const a = hook().toScreen(land), shown = { ...hook().camera, table: { ...hook().camera.table! } };
  for (let i = 0; i < 4; i++) frame();
  expect(hook().toScreen(land)).toEqual(a);
  expect(hook().camera.zoom).toBeGreaterThan(shown.zoom);
  press('pointerdown', a.x, a.y, { altKey }); press('pointermove', a.x + 40, a.y + 30, { altKey });
  draws.mockReturnValue(true);
  rest();
  const b = hook().toScreen(land);
  expect(hook().camera.zoom).toBe(shown.zoom);
  if (altKey) expect(hook().camera.table).toMatchObject(dragged(shown.table, { x: 0, y: 0 }, { x: 40, y: 30 }));
  else { expect(b.x).toBeCloseTo(a.x + 40, 1); expect(b.y).toBeCloseTo(a.y + 30, 1); }
  press('pointerup', a.x + 40, a.y + 30, { altKey });
});

it('stops easing in the first frame after animations go off, wherever the view was', () => {
  press('pointerdown', 600, 400); press('pointermove', 300, 200); press('pointerup', 300, 200);
  const from = hook().camera.zoom, at = { x: 300, y: 300 }, land = hook().hexAt(at.x, at.y);
  wheel(at, -120);
  frame(); frame();
  expect(hook().camera.zoom).toBeLessThan(from * 1.2);
  act(() => useCombatFx.setState({ enabled: false }));
  for (let i = 0; i < 3; i++) {
    frame();
    // The jump to the selected unit was over long ago: the view does not go back there.
    expect(hook().hexAt(at.x, at.y)).toEqual(land);
    expect(hook().camera.zoom).toBeCloseTo(from * Math.exp(120 * 0.0018), 9);
  }
  act(() => useCombatFx.setState({ enabled: true }));
  act(() => setStance({ lean: 40, turn: 90 }));
  frame(); frame(); frame();
  expect(hook().camera.table!.turn).toBeLessThan(90);
  act(() => useCombatFx.setState({ enabled: false }));
  for (let i = 0; i < 3; i++) { frame(); expect(hook().camera.table).toMatchObject({ lean: 40, turn: 90 }); }
});

it('a click on a turning table acts on what the player sees, and the turn goes on', () => {
  act(() => { useGame.setState({ selection: null }); setStance({ lean: 50, turn: 60 }); });
  frame(); frame(); frame();
  const p = hook().toScreen(other.pos);
  click(p.x, p.y);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: other.id });
  rest();
  expect(hook().camera.table).toMatchObject({ lean: 50, turn: 60 });
});

it('a held key starts and stops softly, at one speed on any screen', () => {
  const places = [hook().camera.x];
  key('keydown', 'd');
  for (let i = 0; i < 40; i++) { frame(); places.push(hook().camera.x); }
  const steps = places.slice(1).map((x, i) => (x - places[i]) * hook().camera.zoom);
  expect(steps[0]).toBeLessThan(steps[3]); expect(steps[3]).toBeLessThan(steps[20]);
  expect(steps[30]).toBeCloseTo(1200 * 0.016, 0);
  key('keyup', 'd');
  const end = hook().camera.x;
  rest();
  const over = (hook().camera.x - end) * hook().camera.zoom;
  expect(over).toBeGreaterThan(5); expect(over).toBeLessThan(60);
});

it.each([[0, 16], [1, 8], [0, 8]])('a short tap of a key moves the view the same little way: %i frames of it, at %i ms a frame', (drawn, ms) => {
  const x = hook().camera.x, tick = () => { now += ms - 16; frame(); };
  key('keydown', 'ArrowRight');
  for (let i = 0; i < drawn; i++) tick();
  key('keyup', 'ArrowRight');
  for (let i = 0; i < 60; i++) tick();
  const moved = (hook().camera.x - x) * hook().camera.zoom;
  expect(moved).toBeGreaterThan(8); expect(moved).toBeLessThan(20);
});

it.each([33, 100])('a short tap moves it no farther when the next frame takes %i ms', (ms) => {
  const x = hook().camera.x;
  key('keydown', 'ArrowRight');
  key('keyup', 'ArrowRight');
  now += ms - 16;
  for (let i = 0; i < 60; i++) frame();
  const moved = (hook().camera.x - x) * hook().camera.zoom;
  expect(moved).toBeGreaterThan(8); expect(moved).toBeLessThan(20);
});

it.each([0, 4, 15])('a key the other way turns the view round at once after another is let go, %i frames behind', (late) => {
  key('keydown', 'd');
  for (let i = 0; i < 40; i++) frame();
  key('keyup', 'd');
  const land = hook().hexAt(600, 400), draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  for (let i = 0; i < late; i++) frame();
  let last = hook().toScreen(land).x;
  key('keydown', 'a');
  draws.mockReturnValue(true);
  for (let i = 0; i < 6; i++) {
    frame();
    expect(hook().toScreen(land).x).toBeGreaterThanOrEqual(last - 0.01);
    last = hook().toScreen(land).x;
  }
  key('keyup', 'a');
});

/** Presses and releases keys at their times, with no frame between, then draws one. */
const between = (events: [at: number, type: 'keydown' | 'keyup', k: string][], next: number) => {
  const start = now;
  for (const [at, type, k] of events) { now = start + at; key(type, k); }
  now = start + next - 16;
  frame();
};
const run = (from: number) => (hook().camera.x - from) * hook().camera.zoom;

it.each([[200, false, 1], [200, false, 5], [30, true, 5], [30, true, 1]])('a zoom turned back while no frame is drawn goes back from what the player sees (a step of %i, a pinch: %s, %i frames late)', (step, pinch, late) => {
  const at = { x: 600, y: 400 }, from = hook().camera.zoom;
  wheel(at, -step, pinch); frame();
  const seen = hook().camera.zoom, draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  expect(seen).toBeGreaterThan(from);
  for (let i = 0; i < late; i++) frame();
  wheel(at, step, pinch);
  draws.mockReturnValue(true); frame();
  expect(hook().camera.zoom).toBeLessThanOrEqual(seen + 1e-9); expect(hook().camera.zoom).toBeGreaterThanOrEqual(from - 1e-9);
  rest();
  expect(hook().camera.zoom).toBeCloseTo(from, 6);
});

it.each([1, 5])('a turn taken back while no frame is drawn goes back from what the player sees (%i frames late)', (late) => {
  act(() => setStance({ lean: NORMAL.lean + 10, turn: 30 })); frame();
  const seen = { ...hook().camera.table! }, draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  expect(seen.turn).toBeGreaterThan(0);
  for (let i = 0; i < late; i++) frame();
  act(() => setStance(NORMAL));
  draws.mockReturnValue(true); frame();
  const { lean, turn } = hook().camera.table!;
  expect(turn).toBeLessThanOrEqual(seen.turn + 1e-9); expect(turn).toBeGreaterThanOrEqual(-1e-9);
  expect(lean).toBeLessThanOrEqual(seen.lean + 1e-9); expect(lean).toBeGreaterThanOrEqual(NORMAL.lean - 1e-9);
  rest();
  expect(hook().camera.table).toMatchObject(NORMAL);
});

/** Two fingers, 1 on the left and 2 on the right. */
const finger = (type: string, pointerId: 1 | 2, x: number) => press(type, x, 400, { pointerId, pointerType: 'touch' });
/** Each moves the view one way, first where a frame shows it (`go(false)`), then further where none does. */
const MOVERS: Record<string, { go(on: boolean): void; end(): void }> = {
  'a drag': { go: (on) => { if (!on) { press('pointerdown', 700, 400); press('pointermove', 650, 400); } else press('pointermove', 550, 400); }, end: () => press('pointerup', 550, 400) },
  'a pinch of two fingers': {
    go: (on) => { if (!on) { finger('pointerdown', 1, 400); finger('pointerdown', 2, 800); finger('pointermove', 1, 390); } else { finger('pointermove', 1, 300); finger('pointermove', 2, 900); } },
    end: () => { finger('pointerup', 1, 300); finger('pointerup', 2, 900); },
  },
  'a wheel': { go: (on) => { if (!on) wheel({ x: 600, y: 400 }, -200); }, end: () => {} },
  'a held key': { go: (on) => { if (!on) key('keydown', 'd'); }, end: () => key('keyup', 'd') },
  'a glide': { go: (on) => { if (!on) { const { x, y } = hook().camera; act(() => centerOnWorld(x + 600, y, true)); } }, end: () => {} },
};
/** Each takes the view over, none of them to the right or closer. */
const TAKERS: Record<string, { go(): void; end(): void }> = {
  'a key': { go: () => key('keydown', 'a'), end: () => key('keyup', 'a') },
  'a glide': { go: () => { const { x, y } = hook().camera; act(() => centerOnWorld(x - 1500, y, true)); }, end: () => {} },
  'a wheel': { go: () => wheel({ x: 600, y: 400 }, 300), end: () => {} },
  'a drag': { go: () => { press('pointerdown', 600, 400, { pointerId: 3 }); press('pointermove', 640, 400, { pointerId: 3 }); }, end: () => press('pointerup', 640, 400, { pointerId: 3 }) },
  'an Option press': { go: () => press('pointerdown', 600, 400, { pointerId: 3, altKey: true }), end: () => press('pointerup', 600, 400, { pointerId: 3, altKey: true }) },
};
const pairs = (movers: string[], and = (_: string, __: string) => true) => movers.flatMap((was) => Object.keys(TAKERS).filter((then) => and(was, then)).map((then) => [then, was] as const));

it.each(pairs(Object.keys(MOVERS)).flatMap((pair) => [false, true].map((over) => [...pair, over] as const)))('%s takes over from %s where the player sees the view, though frames are late (the first let go: %s)', (then, was, over) => {
  const mover = MOVERS[was], taker = TAKERS[then];
  mover.go(false); frame(); frame();
  // The camera itself runs ahead of the frame shown from here on.
  const { zoom } = hook().camera, land = hook().hexAt(600, 400), { x } = hook().toScreen(land);
  const draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  mover.go(true);
  for (let i = 0; i < 5; i++) frame();
  if (over) mover.end();
  // A second pointer beside the one that is down is part of its gesture, a held key runs on under Option, and one under a finger is let go first.
  if (!over && ((['a drag', 'a pinch of two fingers'].includes(was) && ['a drag', 'an Option press'].includes(then)) || (was === 'a held key' && ['a key', 'an Option press'].includes(then)))) { mover.end(); return; }
  taker.go();
  draws.mockReturnValue(true);
  for (let i = 0; i < 4; i++) {
    frame();
    expect(hook().toScreen(land).x).toBeGreaterThanOrEqual(x - 3);
    expect(hook().camera.zoom).toBeLessThanOrEqual(zoom + 1e-9);
  }
  taker.end();
  if (!over) mover.end();
});

it('a key held through an Option press runs on, and no frame leaps', () => {
  key('keydown', 'd');
  for (let i = 0; i < 20; i++) frame();
  const draws = vi.spyOn(surface, 'draw').mockReturnValue('defer');
  for (let i = 0; i < 3; i++) frame();
  const land = hook().hexAt(600, 400), { x } = hook().toScreen(land);
  press('pointerdown', 600, 400, { altKey: true });
  draws.mockReturnValue(true); frame();
  // Four frames of it, the late ones too.
  expect(x - hook().toScreen(land).x).toBeGreaterThan(3.5 * 1200 * 0.016); expect(x - hook().toScreen(land).x).toBeLessThan(4.5 * 1200 * 0.016);
  press('pointerup', 600, 400, { altKey: true }); key('keyup', 'd');
});

const JUMPS: Record<string, () => void> = {
  'a tap of a key': () => { key('keydown', 'd'); key('keyup', 'd'); },
  'a wheel step': () => wheel({ x: 600, y: 400 }, -200),
  'a jump on the minimap': () => { const { x, y } = hook().camera; act(() => centerOnWorld(x + 300, y)); },
  'a turn': () => act(() => setStance({ lean: 40, turn: 30 })),
};
it.each(pairs(Object.keys(JUMPS)))('with animations Off %s that comes before a frame leaves %s as it is', (then, was) => {
  act(() => useCombatFx.setState({ enabled: false })); rest();
  /** Where both leave the view, with a frame between them or without. */
  const both = (between: boolean) => {
    stand(NORMAL); act(() => centerOnWorld(900, 700)); wheel({ x: 600, y: 400 }, -9999); wheel({ x: 600, y: 400 }, 300); rest();
    JUMPS[was]();
    if (between) frame();
    TAKERS[then].go(); TAKERS[then].end(); rest();
    const { x, y, zoom, table } = hook().camera;
    return { x, y, zoom, lean: table!.lean, turn: table!.turn };
  };
  const apart = both(true), together = both(false);
  for (const k of ['x', 'y', 'zoom', 'lean', 'turn'] as const) expect(together[k]).toBeCloseTo(apart[k], 6);
});

it.each(Object.keys(TAKERS))('%s leaves a jump on the minimap that no frame has shown as it is', (then) => {
  const { x, y } = hook().camera;
  act(() => centerOnWorld(x + 300, y));
  TAKERS[then].go();
  frame();
  // Undone, it would be at x or further left.
  expect(hook().camera.x).toBeGreaterThan(x + 100);
  TAKERS[then].end();
});

// Long key holds measure speed. Give the camera explored land to the east so it never hits the pan stop.
function exploreEast() {
  const [view] = useGame.getState().views!;
  const tiles = view.tiles.slice();
  tiles[view.width - 1] = { ...tiles[view.width - 1], explored: true, terrain: 'Grassland' };
  act(() => useGame.setState({ views: [{ ...view, tiles }] }));
}

it('presses between two frames each count for as long as they were held', () => {
  exploreEast();
  const moved = (k: string) => { const { x } = hook().camera; between([[0, 'keydown', 'd'], [5, 'keyup', 'd'], [80, 'keydown', k], [100, 'keyup', k]], 116); rest(); return run(x); };
  const other = moved('ArrowRight');
  expect(other).toBeGreaterThan(15); expect(other).toBeLessThan(40);
  expect(moved('d')).toBeCloseTo(other, 6);
  // The second one held on: as far as if it alone had been held, and the first tap on top.
  const { x } = hook().camera;
  between([[0, 'keydown', 'd'], [5, 'keyup', 'd'], [80, 'keydown', 'd']], 96);
  expect(run(x)).toBeLessThan(20);
  for (let i = 0; i < 40; i++) frame();
  const at = hook().camera.x;
  frame();
  expect(run(at)).toBeCloseTo(1200 * 0.016, 0);
  key('keyup', 'd');
});

it('a key the other way wins over a tap that no frame has shown, and one across it does not', () => {
  const { x } = hook().camera;
  between([[0, 'keydown', 'd'], [5, 'keyup', 'd'], [80, 'keydown', 'a']], 96);
  expect(run(x)).toBeLessThan(0);
  let last = hook().camera.x;
  for (let i = 0; i < 5; i++) { frame(); expect(hook().camera.x).toBeLessThan(last); last = hook().camera.x; }
  key('keyup', 'a');
  rest();
  const from = { x: hook().camera.x, y: hook().camera.y };
  between([[0, 'keydown', 'd'], [5, 'keyup', 'd'], [40, 'keydown', 'w'], [45, 'keyup', 'w']], 60);
  rest();
  expect(run(from.x)).toBeGreaterThan(8); expect(hook().camera.y).toBeLessThan(from.y);
});

it('with animations Off a tap moves it one step, and switching them while a key is held never makes it leap', () => {
  exploreEast();
  const animations = (on: boolean) => act(() => { useCombatFx.setState({ enabled: on }); });
  const { x } = hook().camera;
  key('keydown', 'd');
  let last = hook().camera.x;
  const steady = (n: number) => { for (let i = 0; i < n; i++) { frame(); expect(run(last)).toBeGreaterThanOrEqual(0); expect(run(last)).toBeLessThan(21); last = hook().camera.x; } };
  steady(20); animations(false); steady(20); animations(true); steady(20); animations(false); steady(5);
  key('keyup', 'd');
  frame();
  last = hook().camera.x;
  key('keydown', 'd'); key('keyup', 'd'); key('keydown', 'd'); key('keyup', 'd');
  for (let i = 0; i < 4; i++) frame();
  expect(run(last)).toBeCloseTo(28, 4);
  last = hook().camera.x;
  key('keydown', 'd');
  steady(10); animations(true); steady(20);
  key('keyup', 'd');
  rest();
  expect(hook().camera.x).toBeGreaterThan(x);
});

it('letting go of a key that moves nothing, such as Shift, takes nothing from a tap', () => {
  const { x } = hook().camera;
  key('keydown', 'Shift');
  between([[1, 'keydown', 'D'], [6, 'keyup', 'D'], [8, 'keyup', 'Shift']], 16);
  rest();
  expect(run(x)).toBeGreaterThan(8); expect(run(x)).toBeLessThan(20);
});

it.each([0, 1, 15])('a tap across another adds to it, %i frames with nothing drawn in between', (late) => {
  const { x, y } = hook().camera, draws = vi.spyOn(surface, 'draw');
  between([[10, 'keydown', 'd'], [15, 'keyup', 'd']], 16);
  draws.mockReturnValue('defer');
  for (let i = 0; i < late; i++) frame();
  between([[1, 'keydown', 'w'], [6, 'keyup', 'w']], 32);
  draws.mockReturnValue(true);
  rest();
  expect(run(x)).toBeGreaterThan(8); expect(run(x)).toBeLessThan(20);
  expect(hook().camera.y).toBeLessThan(y - 4);
});

it.each([['w', 'd', 'a'], ['w', 'a', 'd'], ['d', 'w', 's'], ['a', 's', 'w']].flatMap((keys) => [[0, false], [4, false], [0, true]].map(([late, over]) => [...keys, late, over] as [string, string, string, number, boolean])))(
  'holding %s, a change from %s to %s turns only that way round at once, %i frames behind, the new key first: %s', (kept, was, will, late, over) => {
    // From further south, or W soon meets the north edge of the map.
    if (kept === 'w') { key('keydown', 's'); for (let i = 0; i < 25; i++) frame(); key('keyup', 's'); rest(); }
    key('keydown', kept); key('keydown', was);
    for (let i = 0; i < 20; i++) frame();
    const land = hook().hexAt(600, 400), draws = vi.spyOn(surface, 'draw').mockReturnValue(late ? 'defer' : true);
    for (let i = 0; i < late; i++) frame();
    const seen = () => hook().toScreen(land), across = 'ad'.includes(will) ? 'x' : 'y', along = across === 'x' ? 'y' : 'x', sign = 'aw'.includes(will) ? 1 : -1, keeps = 'aw'.includes(kept) ? 1 : -1;
    let last = seen();
    if (over) { key('keydown', will); key('keyup', was); } else { key('keyup', was); key('keydown', will); }
    draws.mockReturnValue(true);
    for (let i = 0; i < 5; i++) {
      frame();
      const at = seen();
      // A place on a leaning table drifts a little to the side as it comes nearer.
      expect(sign * (at[across] - last[across])).toBeGreaterThan(-3);
      expect(keeps * (at[along] - last[along])).toBeGreaterThan(5);
      last = at;
    }
    key('keyup', kept); key('keyup', will);
  });

it.each([['d', 'a', 16, 14], ['a', 'd', 16, 14], ['d', 'a', 100, 98], ['a', 'd', 100, 98]] as const)(
  'letting go of %s and then %s, held against each other, moves nothing for the time both were down (a frame of %i ms)', (first, second, next, at) => {
    key('keydown', 'd'); key('keydown', 'a');
    for (let i = 0; i < 20; i++) frame();
    const { x } = hook().camera;
    between([[at, 'keyup', first], [at + 1, 'keyup', second]], next);
    rest();
    expect(Math.abs(run(x))).toBeLessThan(3);
  });

it.each([['d', 'a'], ['a', 'd']])('letting go of %s leaves %s, still held, to move the view from then on and no earlier', (first, second) => {
  key('keydown', 'd'); key('keydown', 'a');
  for (let i = 0; i < 20; i++) frame();
  const { x } = hook().camera;
  between([[98, 'keyup', first]], 100);
  expect(Math.abs(run(x))).toBeLessThan(3);
  for (let i = 0; i < 10; i++) frame();
  expect((second === 'd' ? 1 : -1) * run(x)).toBeGreaterThan(60);
  key('keyup', second);
});

it('a tap against a held key within one frame takes only its own time from it', () => {
  const { x } = hook().camera;
  between([[0, 'keydown', 'd'], [50, 'keydown', 'a'], [60, 'keyup', 'a']], 100);
  expect(run(x)).toBeGreaterThan(20);
  key('keyup', 'd'); rest();
});

it('two keys held against each other bring the view to rest, and the one held longer moves it', () => {
  key('keydown', 'd');
  for (let i = 0; i < 20; i++) frame();
  key('keydown', 'a');
  for (let i = 0; i < 40; i++) frame();
  const { x } = hook().camera;
  for (let i = 0; i < 5; i++) frame();
  expect(run(x)).toBeCloseTo(0, 1);
  key('keyup', 'd');
  for (let i = 0; i < 5; i++) frame();
  expect(run(x)).toBeLessThan(-5);
  key('keyup', 'a');
});

it('a key pressed again while the view still runs keeps it going, and one held through another is not lost', () => {
  exploreEast();
  const speed = () => { const { x } = hook().camera; frame(); return (hook().camera.x - x) * hook().camera.zoom; };
  key('keydown', 'd');
  for (let i = 0; i < 40; i++) frame();
  key('keyup', 'd');
  frame();
  key('keydown', 'd');
  expect(speed()).toBeGreaterThan(9);
  key('keydown', 'a'); key('keyup', 'a');
  for (let i = 0; i < 40; i++) frame();
  expect(speed()).toBeCloseTo(1200 * 0.016, 0);
  key('keyup', 'd');
  rest();
});

it('a badge picks its own unit, whatever hex is behind it', () => {
  const p = hook().toScreen({ q: 6, r: 10 });
  vi.mocked(draw).mockReturnValue({ ...drawn, unitHits: [{ id: own.id, hex: own.pos, rect: { x: p.x - 30, y: p.y - 8, w: 16, h: 16 } }, { id: other.id, hex: other.pos, rect: { x: p.x - 8, y: p.y - 8, w: 16, h: 16 } }] } as never);
  act(() => { useGame.setState({ selection: null }); hook().redraw(); });
  frame();
  click(p.x, p.y);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: other.id });
  click(p.x - 22, p.y);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: own.id });
});

/** A city pin with `count` units on its tile: its click box, and its head and point as they are drawn. */
function pinAt(pinned: Hex, count: number) {
  const head = { x: 0, y: 0, r: 0 }, tip = { x: 0, y: 0 };
  const ctx = new Proxy({}, {
    get: (_, k) => k === 'getTransform' ? () => ({ a: 1 }) : k === 'arc' ? (x: number, y: number, r: number) => Object.assign(head, { x, y, r }) : k === 'lineTo' ? (x: number, y: number) => Object.assign(tip, { x, y }) : () => {},
    set: () => true,
  });
  const hits = drawCityPins(ctx as never, [{ hex: pinned, blocked: false }], () => count, hook().toScreen, HEX_SIZE * hook().camera.zoom, hook().camera.table!.lean);
  return { hits, head, tip };
}

it("while pinning, a click on a pin's picture means the pin's tile, whatever hex is behind it", () => {
  const pinned = { q: 11, r: 10 };
  stand({ lean: 20, turn: 0 });
  // On open ground, beside the unit on its tile, and in front of two.
  for (const count of [0, 1, 2]) {
    const { hits, head } = pinAt(pinned, count);
    vi.mocked(draw).mockReturnValue({ ...drawn, pinHits: hits } as never);
    act(() => {
      useGame.setState({ selection: null, pinMode: false });
      hook().redraw();
    });
    frame();
    // The edge of its head that hangs over the next tile.
    const edge = { x: head.x, y: head.y + (count > 1 ? 1 : -1) * (head.r - 1) };
    expect(hook().hexAt(edge.x, edge.y), `${count} units`).not.toEqual(pinned);
    act(() => useGame.setState({ pinMode: true }));
    expect(hook().hexAt(edge.x, edge.y)).toEqual(pinned);
  }
});

it('a pin with units on its tile points at that tile, at every zoom and in every stance', () => {
  const pinned = { q: 11, r: 10 };
  for (const lean of [LEAN_MIN, NORMAL.lean, LEAN_MAX]) for (const turn of [0, 30, 90]) for (const zoom of [MIN_ZOOM, 0.6, 1.25, MAX_ZOOM]) {
    stand({ lean, turn });
    act(() => {
      hook().camera.zoom = zoom;
      hook().redraw();
    });
    frame();
    for (const count of [1, 2]) {
      const { head, tip } = pinAt(pinned, count);
      for (const at of [tip, head]) expect(hook().hexAt(at.x, at.y), `lean ${lean}, turn ${turn}, zoom ${zoom}, ${count} units`).toEqual(pinned);
    }
  }
});

it('a pin in front of two units covers neither of their counters', () => {
  for (const zoom of [0.7, 1, 1.25, MAX_ZOOM]) {
    const hexPx = HEX_SIZE * zoom, half = tokenHalf(hexPx), head = { x: 0, y: 0, r: 0 };
    const ctx = new Proxy({}, { get: (_, k) => k === 'getTransform' ? () => ({ a: 1 }) : k === 'arc' ? (x: number, y: number, r: number) => Object.assign(head, { x, y, r }) : () => {}, set: () => true });
    drawCityPins(ctx as never, [{ hex: { q: 0, r: 0 }, blocked: false }], () => 2, () => ({ x: 0, y: 0 }), hexPx);
    for (const i of [0, 1]) {
      const c = stackOffset(i, hexPx, stackSpacing(hexPx));
      const dx = Math.max(0, Math.abs(head.x - c.x) - half), dy = Math.max(0, Math.abs(head.y - c.y) - half);
      // A rounded corner may touch; the picture on the counter stays clear.
      expect(Math.hypot(dx, dy), `zoom ${zoom}, unit ${i}`).toBeGreaterThan(head.r * 0.5);
    }
  }
});

const armed = { kind: 'Spearman' as const, military: true };
it.each([
  ['its own', () => own, armed, null, true], ["another own unit's", () => other, armed, null, true], ["a teammate's", () => enemy, armed, 'team', true], ["an ally's", () => enemy, armed, 'Alliance', true],
  ["a rival's at Peace", () => enemy, armed, 'Peace', false], ["an enemy's", () => enemy, armed, 'War', false], ["an enemy's, for a Settler,", () => enemy, { kind: 'Settler' as const, military: false }, 'War', true],
] as const)('hover and right-click through %s badge mean the same tile', (_, whose, kind, relation, through) => {
  const land = { q: 7, r: 9 }, p = hook().toScreen(land), unit = whose();
  vi.mocked(draw).mockReturnValue({ ...drawn, unitHits: [{ id: unit.id, hex: unit.pos, rect: { x: p.x - 8, y: p.y - 8, w: 16, h: 16 } }] } as never);
  const [view] = useGame.getState().views!, rival = view.players.find((x) => x.team !== view.team)!;
  const next = {
    ...view,
    units: view.units.map((u) => u.id === own.id ? { ...u, ...kind } : u.id === enemy.id ? { ...u, owner: rival.id } : u),
    // Who else is there does not matter: a town of one's own stands behind the badge, and another rival beside its unit.
    cities: view.cities.map((c) => ({ ...c, pos: land })),
    players: relation === 'team' ? view.players.map((x) => x.id === rival.id ? { ...x, team: view.team } : x) : view.players,
    diplomacy: { ...view.diplomacy!, legacy: false, relations: relation && relation !== 'team' ? [{ a: view.team, b: rival.team, state: relation, effective_turn: 0, guarantee_until: 0, version: 0, war_id: null, declarers: [] }] : [] } as never,
  };
  act(() => { useGame.setState({ views: [next], selection: null }); hook().redraw(); });
  frame();
  press('pointermove', p.x, p.y);
  frame();
  const hover = () => vi.mocked(draw).mock.lastCall![1].hover;
  // Nothing to order: it shows what a click would pick.
  expect(hover()).toEqual(unit.pos);
  // Selected with a key, under a mouse that lies still.
  act(() => useGame.setState({ selection: { kind: 'unit', id: own.id } }));
  frame();
  const to = through ? land : unit.pos;
  expect(hover()).toEqual(to);
  for (const shiftKey of [false, true]) {
    act(() => useGame.setState({ orders: [[]], warPrompt: null }));
    press('pointerdown', p.x, p.y, { button: 2, shiftKey }); press('pointerup', p.x, p.y, { button: 2, shiftKey });
    act(() => { map.dispatchEvent(new MouseEvent('contextmenu', { clientX: p.x, clientY: p.y, button: 2, shiftKey, bubbles: true, cancelable: true })); });
    const { orders, warPrompt } = useGame.getState();
    if (relation === 'Peace') expect([orders[0], warPrompt?.target]).toEqual([[], to]);
    else expect([orders[0]!.map((o) => 'unit' in o && 'to' in o && [o.unit, o.to]), warPrompt]).toEqual([[[own.id, to]], null]);
  }
});

it.each([['Turn left', 50, 30], ['Turn right', 50, -30], ['View from above', 60, 0], ['View from the side', 40, 0]])('its %s button leans it to %i and turns it to %i', (name, lean, turn) => {
  act(() => [...document.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === name)!.click());
  expect(useStance.getState().stance).toEqual({ lean, turn });
});

it('its buttons lean, turn and reset, and Reset shows only away from the normal view', () => {
  const button = (name: string) => [...document.querySelectorAll('button')].find((b) => (b.getAttribute('aria-label') ?? b.textContent) === name);
  const push = (name: string) => act(() => button(name)!.click());
  expect(button('Reset view')).toBeUndefined();
  push('Turn right'); push('View from the side');
  expect(useStance.getState().stance).toEqual({ lean: 40, turn: -30 });
  // The way a drag goes.
  expect(dragged(NORMAL, { x: 0, y: 0 }, { x: 80, y: -40 })).toEqual({ lean: 40, turn: -28 });
  push('Reset view');
  expect(useStance.getState().stance).toEqual(NORMAL);
  expect(button('Reset view')).toBeUndefined();
});

describe.each(['3d', '2d'])('the Whole map button on the %s map', (mode) => {
  beforeEach(() => {
    forgetWholeMap();
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas), createElement(MapControls))));
    map = document.querySelector('canvas.map-canvas')!;
    if (mode === '2d') act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '2d' })); });
    else act(() => setStance({ lean: 35, turn: 40 }));
    Object.assign(hook().camera, { x: 500, y: 600, zoom: 1.3 });
    act(() => hook().redraw());
    rest();
  });
  const button = () => document.querySelector<HTMLButtonElement>('.whole-map')!;
  const at = () => { const { x, y, zoom, table } = hook().camera; return { x, y, zoom, lean: table?.lean, turn: table?.turn }; };
  const push = () => { act(() => button().click()); rest(); };
  /** The game sends the player to a unit, as Return does. */
  const send = (hex: Hex) => { act(() => useGame.getState().jumpTo(hex)); rest(); };

  it('shows all explored land, keeps the selection and the way the map stands, and goes back exactly', () => {
    const left = at();
    push();
    expect(button().textContent).toContain('Go back');
    const view = useGame.getState().views![0];
    view.tiles.forEach((tile, i) => {
      if (!tile.explored) return;
      const r = Math.floor(i / view.width), p = hook().toScreen({ q: i % view.width - (r - (r & 1)) / 2, r });
      expect(p.x > 0 && p.x < W && p.y > 0 && p.y < H).toBe(true);
    });
    expect(useGame.getState().selection).toEqual({ kind: 'unit', id: own.id });
    expect(at()).toMatchObject({ lean: left.lean, turn: left.turn });
    push();
    expect(at()).toEqual(left);
    expect(button().textContent).toContain('Whole map');
  });
  it('fits again once the player has moved the map', () => {
    push();
    const whole = at();
    act(() => centerOnWorld(whole.x + 300, whole.y));
    rest();
    expect(button().textContent).toContain('Whole map');
    push();
    expect(at().x).toBeCloseTo(whole.x);
    expect(at().zoom).toBeCloseTo(whole.zoom);
  });
  it('comes back to the zoom the player was playing at when the game goes to a unit, also when two follow at once', () => {
    push();
    expect(at().zoom).not.toBeCloseTo(1.3);
    act(() => useGame.getState().jumpTo(other.pos));
    now += 100; frame();
    send(own.pos);
    expect(at().zoom).toBe(1.3);
    expect(button().textContent).toContain('Whole map');
    // The zoom the player picks next is theirs.
    wheel({ x: W / 2, y: H / 2 }, 200); rest();
    const { zoom } = at();
    send(other.pos);
    expect(at().zoom).toBe(zoom);
  });
  it('forgets the place when the view becomes another player’s or another game’s', () => {
    push();
    expect(button().textContent).toContain('Go back');
    const s = useGame.getState();
    act(() => useGame.setState({ seat: 1, views: [s.views![0], { ...s.views![0], me: 1 }], orders: [[], []], errors: [[], []], ready: [false, false] }));
    rest();
    expect(button().textContent).toContain('Whole map');
    expect(useWholeMap.getState()).toMatchObject({ home: null, zoom: null });
  });
  it('keeps the zoom of a wheel step that catches it on the way out', () => {
    act(() => button().click());
    now += 60; frame();
    wheel({ x: W / 2, y: H / 2 }, -120);
    rest();
    const { zoom } = at();
    send(other.pos);
    expect(at().zoom).toBeCloseTo(zoom);
  });
});

it('the whole map gives away nothing of unexplored land', () => {
  const view = useGame.getState().views![0];
  const far = { ...view, cities: [...view.cities], tiles: view.tiles.map((t) => ({ ...t })) };
  const more = { ...far, height: far.height + 20, tiles: [...far.tiles, ...Array.from({ length: far.width * 20 }, () => ({ ...far.tiles[0], explored: false, visible: false }))] };
  expect(exploredBounds(more, false)).toEqual(exploredBounds(far, false));
  toggleWholeMap(); rest();
  const { x, y } = hook().camera, b = exploredBounds(view, false);
  expect(x).toBeGreaterThan(b.minX); expect(x).toBeLessThan(b.maxX); expect(y).toBeGreaterThan(b.minY); expect(y).toBeLessThan(b.maxY);
});

it('goes back to the flat view with 2D, and stands as the player left it in 3D again', async () => {
  stand({ lean: 25, turn: 90 });
  act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '2d' })); });
  frame();
  expect(useStance.getState().stance).toBeNull();
  const { camera, toScreen } = hook(), p = toScreen(own.pos);
  expect(camera.table).toBeUndefined();
  expect(hexEq(hook().hexAt(p.x, p.y), own.pos)).toBe(true);
  act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '3d' })); });
  await vi.waitFor(() => { frame(); expect(map.dataset.mapMode).toBe('3d'); });
  expect(useStance.getState().stance).toEqual({ lean: 25, turn: 90 });
  expect(hook().camera.table).toMatchObject({ lean: 25, turn: 90 });
});

it('draws the board as far as the turn has played, and the new view from then on', () => {
  const after = useGame.getState().views![0]!, before = { ...after, turn: after.turn - 1 };
  const events = [{ type: 'BarbarianCampCleared', camp: 1, at: { q: 9, r: 9 }, by: 0, unit: null, gold: 1 }] as unknown as Event[];
  const board = playedBoard(events, { ...before, barbarian_camps: [{ pos: { q: 9, r: 9 }, visible: true }] }, after, 40, null, null)!;
  const seen: unknown[] = [];
  surface.draw = (input) => { seen.push([input.view.barbarian_camps?.length ?? 0, input.view === after, !!(window as unknown as { legatumMap: { playedFrom?: object } }).legatumMap.playedFrom]); return true; };
  const anim = { start: now + 16, duration: 0, rate: 1, paths: new Map(), plan: null, moments: null, board };
  act(() => useGame.setState({ anim }));
  while (now < anim.start + board.total + 32) frame();
  expect(seen[0]).toEqual([1, false, true]);
  expect(seen.at(-1)).toEqual([0, true, false]);
  // The same turn sent again keeps playing, whatever is ordered meanwhile (#4453). A playback of another turn changes nothing.
  for (const [view, drawn] of [[{ ...after }, [1, false, true]], [{ ...after, turn: after.turn + 1 }, [0, false, false]]] as const) {
    seen.length = 0;
    act(() => useGame.setState({ anim: { ...anim, start: now + 16 }, views: [view], orders: [[{ type: 'RenameUnit', unit: own.id, name: 'Old Guard' }]] }));
    frame();
    expect(seen[0]).toEqual(drawn);
  }
});

it.each([['the queue ends', true, false], ['a skip', true, true], ['a skip, with nothing but its moments left to show', false, true]])('holds what the turn built and claimed until %s, and then shows it at once (#4467)', (_, staged, skip) => {
  const now0 = useGame.getState().views![0]!, field = tileIndex({ q: 8, r: 13 }, now0.width, now0.height), taken = tileIndex({ q: 9, r: 13 }, now0.width, now0.height);
  const land = (made: boolean) => now0.tiles.map((t, i) => i === field ? { ...t, visible: true, explored: true, improvement: made ? { kind: 'Farm' } : null } : i === taken ? { ...t, visible: true, explored: true, owner: made ? now0.me : null } : t);
  const before = { ...now0, turn: now0.turn - 1, tiles: land(false) } as unknown as PlayerView, after = { ...now0, tiles: land(true) } as unknown as PlayerView;
  const foe = now0.units.find((u) => u.id === enemy.id)!;
  const events = [{ type: 'Battle', attacker: own.id, attacker_owner: now0.me, attacker_at: own.pos, defender: { kind: 'Unit', unit: foe.id, owner: foe.owner }, at: foe.pos, damage_to_attacker: 5, damage_to_defender: 20, attacker_hp_after: 95, defender_hp_after: 80, ranged: false }] as unknown as Event[];
  const plan = buildCombatPlan(events, before, after, { queue: true })!, end = plan.queue!.end, start = movesEnd(plan, 0);
  const moments = buildMomentPlan(events, before, after, start, undefined, end), board = staged ? playedBoard(events, before, after, start, plan, moments) : null;
  let seen: unknown[] = [];
  surface.draw = (input) => { seen = [input.view === after, !!input.moments?.hold.owner.size]; return true; };
  const began = now;
  act(() => useGame.setState({ views: [after], anim: { start: began, duration: 0, rate: 1, paths: new Map(), plan, moments, board } }));
  while (now < began + (skip ? plan.queue!.beats[0]!.start + 100 : end - 32)) { frame(); expect(seen).toEqual([!staged, true]); }
  if (skip) act(() => useGame.getState().skipFights());
  while (!skip && now < began + end) frame();
  frame();
  expect(now - began < end).toBe(skip);
  expect(seen).toEqual([true, false]);
});

it('plays the turn back with an unmet empire\'s landmarks left out (#2805)', () => {
  const start = useGame.getState().views![0]!;
  const colonia = [{ of: 9, holder: 9, city: 99, at: { q: 9, r: 9 }, name: 'Ostia' }];
  const after = { ...start, colonias: colonia, players: [...start.players, { ...start.players[0]!, id: 9, team: 9 }], diplomacy: { ...start.diplomacy, met: [], relations: [] } } as unknown as PlayerView;
  const events = [{ type: 'BarbarianCampCleared', camp: 1, at: { q: 9, r: 9 }, by: 0, unit: null, gold: 1 }] as unknown as Event[];
  const board = playedBoard(events, { ...after, turn: after.turn - 1, barbarian_camps: [{ pos: { q: 9, r: 9 }, visible: true }] }, after, 40, null, null)!;
  const seen: unknown[] = [];
  surface.draw = (input) => { seen.push([input.view.barbarian_camps?.length ?? 0, input.view.colonias?.length]); return true; };
  const anim = { start: now + 16, duration: 0, rate: 1, paths: new Map(), plan: null, moments: null, board };
  act(() => useGame.setState({ anim, views: [after] }));
  while (now < anim.start + board.total + 32) frame();
  expect(seen[0]).toEqual([1, 0]);
  expect(seen.at(-1)).toEqual([0, 0]);
});

it('draws the flat map in the same frame the renderer fails, and never asks it again', () => {
  stand({ lean: 25, turn: 90 });
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  vi.spyOn(surface, 'draw').mockImplementation(() => { throw new Error('The queue stopped'); });
  const asked = vi.spyOn(surface.board, 'place');
  vi.mocked(draw).mockClear();
  act(() => hook().redraw());
  asked.mockClear();
  frame();
  expect(map.dataset.mapMode).toBe('2d');
  expect(vi.mocked(draw)).toHaveBeenCalled();
  for (const [, input] of vi.mocked(draw).mock.calls) expect(input.cam.table).toBeUndefined();
  expect(asked).not.toHaveBeenCalled();
});

it('falls back to the last shown pan when the device is lost before the final drag frame', () => {
  const drag = MOVERS['a drag'];
  drag.go(false);
  frame();
  const { x, y, zoom } = hook().camera;
  vi.spyOn(surface, 'draw').mockReturnValue('defer');
  drag.go(true);
  drag.end();
  rest();
  expect(hook().camera.x).not.toBe(x);
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  act(() => { vi.mocked(createMapSurface).mock.lastCall![1]('lost'); });
  expect(map.dataset.mapMode).toBe('2d');
  expect(hook().camera).toMatchObject({ x, y, zoom });
});

it.each(['toggle', 'device loss'] as const)('repaints 2D banners and clears 3D hit targets immediately on %s without waiting for rAF', (reason) => {
  const city = useGame.getState().views![0]!.cities[0]!;
  const rect3d = { x: 655, y: 375, w: 129, h: 25 };
  const rect2d = { x: 656, y: 358, w: 129, h: 25 };
  const unitBox = { x: 100, y: 100, w: 20, h: 20 };
  vi.mocked(draw).mockImplementation((_ctx, input) => ({
    ...drawn,
    bannerHits: [{ city, rect: input.cam.table ? rect3d : rect2d, cover: input.cam.table ? rect3d : rect2d, parts: [input.cam.table ? rect3d : rect2d], far: false }],
    unitHits: input.cam.table ? [{ id: other.id, hex: other.pos, rect: unitBox }] : [],
  }) as never);
  stand({ lean: 35, turn: 40 });
  const mapHook = hook() as Hook & { banners: { city: number; rect: typeof rect2d }[]; unitBadges: unknown[] };
  expect(mapHook.banners[0]!.rect).toEqual(rect3d);
  expect(mapHook.unitBadges).toHaveLength(1);
  vi.spyOn(console, 'warn').mockImplementation(() => {});
  vi.mocked(draw).mockClear();
  if (reason === 'toggle') act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '2d' })); });
  else act(() => { vi.mocked(createMapSurface).mock.lastCall![1]('lost'); });
  // No requestAnimationFrame has fired yet — 2D must already be painted with 2D banners and no stale 3D badges.
  expect(map.dataset.mapMode).toBe('2d');
  expect(vi.mocked(draw)).toHaveBeenCalledTimes(1);
  expect(vi.mocked(draw).mock.lastCall![1].cam.table).toBeUndefined();
  expect(mapHook.camera.table).toBeUndefined();
  expect(mapHook.banners[0]!.rect).toEqual(rect2d);
  expect(mapHook.unitBadges).toEqual([]);
});

it('advances the 3D surface on the slow idle clock when water is in view, without 2D glint clip repaints', () => {
  const stepMs = Math.ceil(1000 / IDLE_FPS) + 50;
  vi.mocked(draw).mockReturnValue({ ...drawn, idle: true } as never);
  const present = vi.spyOn(surface, 'draw');
  const clip = vi.spyOn(map.getContext('2d')!, 'clip');
  act(() => useGame.setState({ selection: null }));
  // Prime idleInView and lastIdle so the next step starts cleanly at the interval boundary.
  frame();
  now += stepMs;
  frame();

  present.mockClear();
  vi.mocked(draw).mockClear();
  clip.mockClear();

  // Between slow ticks (one 16 ms rAF step), neither the 3D surface nor 2D overlay redraws.
  frame();
  expect(present).not.toHaveBeenCalled();
  expect(vi.mocked(draw)).not.toHaveBeenCalled();

  // Each IDLE_FPS tick in 3D advances the WebGPU surface as a full frame (no 2D glint clip) with rising time.
  const times: number[] = [];
  for (let i = 0; i < 3; i++) {
    now += stepMs;
    frame();
    times.push(present.mock.lastCall![0].time);
  }
  expect(present).toHaveBeenCalledTimes(3);
  expect(times[1]).toBeGreaterThan(times[0]);
  expect(times[2]).toBeGreaterThan(times[1]);
  expect(clip).not.toHaveBeenCalled();
  expect(vi.mocked(draw).mock.lastCall![1].idle).toBe(true);

  // Returning to 2D switches idle ticks back to clipped 2D glint repaints (without calling the 3D surface).
  act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '2d' })); });
  present.mockClear();
  vi.mocked(draw).mockClear();
  clip.mockClear();
  now = Math.max(now, performance.now()) + stepMs;
  frame();
  expect(present).not.toHaveBeenCalled();
  expect(vi.mocked(draw)).toHaveBeenCalledTimes(1);
  expect(clip).toHaveBeenCalled();
});

it('sleeps in 3D on dry scenes, with animations off, and while the view is hidden', () => {
  const stepMs = Math.ceil(1000 / IDLE_FPS) + 50;
  const present = vi.spyOn(surface, 'draw');
  act(() => useGame.setState({ selection: null }));

  // Dry 3D scene (no visible water/rivers, no ambient work): sleeps across idle intervals.
  vi.mocked(draw).mockReturnValue({ ...drawn, idle: false } as never);
  frame();
  present.mockClear();
  vi.mocked(draw).mockClear();
  for (let i = 0; i < 4; i++) {
    now += stepMs;
    frame();
  }
  expect(present).not.toHaveBeenCalled();
  expect(vi.mocked(draw)).not.toHaveBeenCalled();

  // Visible 3D water with animations off: reports idle=false and sleeps.
  vi.mocked(draw).mockReturnValue({ ...drawn, idle: true } as never);
  act(() => hook().redraw());
  frame();
  act(() => useCombatFx.setState({ enabled: false }));
  frame();
  expect(vi.mocked(draw).mock.lastCall![1]).toMatchObject({ idle: false, reducedMotion: true });
  present.mockClear();
  vi.mocked(draw).mockClear();
  for (let i = 0; i < 4; i++) {
    now += stepMs;
    frame();
  }
  expect(present).not.toHaveBeenCalled();
  expect(vi.mocked(draw)).not.toHaveBeenCalled();

  // Re-enable animations, then hide the document: 3D sleeps while hidden and resumes when shown.
  act(() => useCombatFx.setState({ enabled: true }));
  frame();
  const prevHidden = Object.getOwnPropertyDescriptor(document, 'hidden');
  let hidden = true;
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden });
  try {
    present.mockClear();
    vi.mocked(draw).mockClear();
    for (let i = 0; i < 4; i++) {
      now += stepMs;
      frame();
    }
    expect(present).not.toHaveBeenCalled();
    expect(vi.mocked(draw)).not.toHaveBeenCalled();

    hidden = false;
    now += stepMs;
    frame();
    expect(present).toHaveBeenCalledTimes(1);
  } finally {
    if (prevHidden) Object.defineProperty(document, 'hidden', prevHidden);
    else delete (document as unknown as { hidden?: boolean }).hidden;
  }
});

it('lifts the painted veil off new land in 2D only', () => {
  const find = () => {
    const view = useGame.getState().views![0], hidden = view.tiles.findIndex((t) => !t.explored);
    act(() => useGame.setState({ views: [{ ...view, tiles: view.tiles.map((t, i) => i === hidden ? view.tiles.find((o) => o.explored)! : t) }] }));
    vi.mocked(draw).mockClear();
    frame(); frame();
    return vi.mocked(draw).mock.calls.some(([, input]) => !!input.fogReveals?.length);
  };
  expect(find()).toBe(false);
  act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '2d' })); });
  // What was found in 3D has aged by then.
  now += 1000; frame(); frame();
  expect(find()).toBe(true);
});

it('repaints the 2D overlay unclipped on plain 3D hover and order-confirm ripples without submitting a 3D frame', () => {
  const units = new Map([[own.id, { x: 0, y: 0 }]]);
  const wonders = new Set([42]);
  const flyers = new Map([[99, { solid: true, share: 0.5 }]]);
  const present = vi.spyOn(surface, 'draw').mockImplementation((input) => {
    input.modeledUnits = units;
    input.modeledWonders = wonders;
    input.flyers = flyers;
    return true;
  });
  rest();
  perf.reset();
  present.mockClear();
  vi.mocked(draw).mockClear();
  const clip = vi.spyOn(map.getContext('2d')!, 'clip');

  // Hover across two non-Settler tiles on a leaned table, then leave the canvas.
  const a = hook().toScreen({ q: 7, r: 9 }), b = hook().toScreen({ q: 7, r: 10 });
  press('pointermove', a.x, a.y);
  frame();
  press('pointermove', b.x, b.y);
  frame();
  act(() => { map.dispatchEvent(new MouseEvent('mouseout', { bubbles: true })); });
  frame();

  expect(present).not.toHaveBeenCalled();
  expect(clip).not.toHaveBeenCalled();
  expect(vi.mocked(draw)).toHaveBeenCalledTimes(3);
  expect(vi.mocked(draw).mock.lastCall![1]).toMatchObject({ hover: null, modeledUnits: units, modeledWonders: wonders, flyers });
  expect(perf.surfaceFrames).toBe(0);
  expect(perf.surfaceReasons.hover).toBe(0);
  expect(perf.overlayOnlyFrames).toBe(3);

  // Queue a move order: the initial order change draws 3D once, then the expanding and clearing confirm ripple stays on the 2D overlay.
  const dest = { q: 7, r: 9 };
  act(() => {
    const s = useGame.getState();
    useGame.setState({ orders: [[{ type: 'MoveUnit', unit: own.id, to: dest }], ...s.orders.slice(1)] });
  });
  frame();
  expect(present).toHaveBeenCalledTimes(1);
  present.mockClear();
  vi.mocked(draw).mockClear();
  const beforeOverlay = perf.overlayOnlyFrames;
  // Advance through the confirm ripple and its clear frame.
  for (let i = 0; i < 6; i++) { now += 90; frame(); }
  expect(present).not.toHaveBeenCalled();
  expect(clip).not.toHaveBeenCalled();
  expect(vi.mocked(draw).mock.calls.length).toBeGreaterThan(0);
  expect(perf.overlayOnlyFrames).toBeGreaterThan(beforeOverlay);
});

it('a hover keeps everything the 3D board said about its picture, so no mark moves until the next full frame', () => {
  const said = Object.fromEntries(Object.keys(standsOf({})).map((name) => [name, new Map()]));
  vi.spyOn(surface, 'draw').mockImplementation((input) => { Object.assign(input, said); return true; });
  rest();
  act(() => hook().redraw());
  frame();
  const full = vi.mocked(draw).mock.lastCall![1];
  perf.reset();
  const at = hook().toScreen({ q: 7, r: 9 });
  press('pointermove', at.x, at.y);
  frame();
  expect(perf.overlayOnlyFrames).toBe(1);
  const quick = vi.mocked(draw).mock.lastCall![1];
  expect(quick.hover).toEqual({ q: 7, r: 9 });
  expect(quick.workSides).toBe(said.workSides);
  const facts = standsOf(quick);
  for (const [name, value] of Object.entries(standsOf(full))) expect(facts[name as keyof typeof facts], name).toBe(value);
});

it('still submits a 3D frame when a selected Settler hover changes its TablePage founding ring, or during recording / deferred retry', () => {
  const present = vi.spyOn(surface, 'draw');
  const [view] = useGame.getState().views!;
  const settlerView: PlayerView = {
    ...view,
    units: view.units.map((u) => u.id === own.id ? { ...u, kind: 'Settler', military: false } : u),
  };
  act(() => useGame.setState({ views: [settlerView] }));
  rest();
  perf.reset();
  present.mockClear();

  // Moving the pointer over a reachable tile moves the Settler founding ring on TablePage -> must draw 3D.
  const a = hook().toScreen({ q: 7, r: 9 }), b = hook().toScreen({ q: 7, r: 10 });
  press('pointermove', a.x, a.y);
  frame();
  expect(present).toHaveBeenCalledTimes(1);
  expect(perf.surfaceReasons.hover).toBe(1);

  press('pointermove', b.x, b.y);
  frame();
  expect(present).toHaveBeenCalledTimes(2);
  expect(perf.surfaceReasons.hover).toBe(2);

  // Leaving the canvas clears the founding ring -> must draw 3D.
  act(() => { map.dispatchEvent(new MouseEvent('mouseout', { bubbles: true })); });
  frame();
  expect(present).toHaveBeenCalledTimes(3);
  expect(perf.surfaceReasons.hover).toBe(3);

  // With FoundCity already queued, the founding ring stays fixed on the Settler's tile -> hover stays overlay-only.
  act(() => {
    const s = useGame.getState();
    useGame.setState({ orders: [[{ type: 'FoundCity', unit: own.id }], ...s.orders.slice(1)] });
  });
  frame();
  present.mockClear();
  press('pointermove', a.x, a.y);
  frame();
  expect(present).not.toHaveBeenCalled();

  // Recording mode always submits 3D even on overlay-only hover.
  map.setAttribute('data-map-recording', '');
  press('pointermove', b.x, b.y);
  frame();
  expect(present).toHaveBeenCalledTimes(1);
  map.removeAttribute('data-map-recording');

  // A hover must never swallow a deferred 3D frame retry.
  present.mockReturnValueOnce('defer');
  act(() => hook().redraw());
  frame();
  expect(perf.surfaceDeferred).toBe(1);
  present.mockReturnValue(true);
  present.mockClear();
  press('pointermove', a.x, a.y);
  frame();
  expect(present).toHaveBeenCalledTimes(1);
});

it('keeps 2D Settler hover repaints clipped to hoverClipBoxes instead of forcing full flat-map paints', () => {
  act(() => {
    useCombatFx.setState({ enabled: false });
    window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail: '2d' }));
  });
  const [view] = useGame.getState().views!;
  const settlerView: PlayerView = {
    ...view,
    units: view.units.map((u) => u.id === own.id ? { ...u, kind: 'Settler', military: false } : u),
  };
  act(() => useGame.setState({ views: [settlerView] }));
  rest();
  const clip = vi.spyOn(map.getContext('2d')!, 'clip');
  vi.mocked(draw).mockClear();

  const a = hook().toScreen({ q: 7, r: 9 }), b = hook().toScreen({ q: 7, r: 10 });
  press('pointermove', a.x, a.y);
  frame();
  expect(clip).toHaveBeenCalledTimes(1);
  press('pointermove', b.x, b.y);
  frame();
  expect(clip).toHaveBeenCalledTimes(2);
  act(() => { map.dispatchEvent(new MouseEvent('mouseout', { bubbles: true })); });
  frame();
  expect(clip).toHaveBeenCalledTimes(3);
  expect(vi.mocked(draw)).toHaveBeenCalledTimes(3);
});

it('attributes 3D surface frame reasons across load, camera, turn, idle, and hover', () => {
  expect(classifySurfaceReason({ load: true, turn: true, camera: true, anim: true, hover: true, idle: true })).toBe('load');
  expect(classifySurfaceReason({ load: false, turn: true, camera: true, anim: false, hover: false, idle: false })).toBe('turn');
  expect(classifySurfaceReason({ load: false, turn: false, camera: true, anim: false, hover: true, idle: false })).toBe('camera');
  expect(classifySurfaceReason({ load: false, turn: false, camera: false, anim: true, hover: false, idle: true })).toBe('anim');
  expect(classifySurfaceReason({ load: false, turn: false, camera: false, anim: false, hover: true, idle: true })).toBe('hover');
  expect(classifySurfaceReason({ load: false, turn: false, camera: false, anim: false, hover: false, idle: true })).toBe('idle');
  expect(classifySurfaceReason({ load: false, turn: false, camera: false, anim: false, hover: false, idle: false })).toBe('other');

  const [view] = useGame.getState().views!;
  const settler = { ...view.units.find((u) => u.id === own.id)!, kind: 'Settler' as const };
  expect(settlerFoundTile(view, settler, new Map(), [{ hex: { q: 7, r: 9 } }])).toBe(tileIndex({ q: 7, r: 9 }, view.width, view.height));
  expect(settlerFoundTile(view, settler, new Map([[settler.id, 'found']]), [{ hex: { q: 7, r: 9 } }])).toBe(tileIndex(settler.pos, view.width, view.height));
  expect(settlerFoundTile(view, settler, new Map(), null)).toBe(-1);

  rest();
  perf.reset();
  // Camera pan -> camera
  key('keydown', 'd');
  frame();
  key('keyup', 'd');
  rest();
  expect(perf.surfaceReasons.camera).toBeGreaterThan(0);

  // Idle ambient tick -> idle
  perf.reset();
  surface.board.ambient = 8;
  now += 200;
  frame();
  surface.board.ambient = 0;
  expect(perf.surfaceReasons.idle).toBe(1);
  expect(perf.surfaceFrames).toBe(1);

  // New view -> turn
  perf.reset();
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] }));
  frame();
  expect(perf.surfaceReasons.turn).toBe(1);
  expect(perf.surfaceFrames).toBe(1);

  // City shimmer focus: after the focus glide rests, hover during shimmer and the settle frame stay full-frame under `anim`, then hover returns to overlay-only.
  rest();
  const present = vi.spyOn(surface, 'draw');
  act(() => useGame.setState({ focus: { hex: town, seq: 99, shimmer: true } }));
  frame();
  // Let the focus glide finish and VIEW_RESTS_MS elapse while shimmer (2600 ms) is still live.
  now += 400; frame();
  now += 250; frame();
  now += 250; frame();
  perf.reset();
  present.mockClear();
  const a = hook().toScreen({ q: 7, r: 9 }), b = hook().toScreen({ q: 7, r: 10 });
  press('pointermove', a.x, a.y);
  now += 100;
  frame();
  expect(present).toHaveBeenCalledTimes(1);
  expect(perf.surfaceReasons.anim).toBe(1);
  // Settle frame after shimmer expires still runs full-frame (`motionEnding`) and clears shimmer.
  now += CITY_SHIMMER_MS;
  frame();
  expect(present).toHaveBeenCalledTimes(2);
  expect(perf.surfaceReasons.anim).toBe(2);
  // Once settled, plain hover returns to overlay-only with zero 3D submissions.
  present.mockClear();
  press('pointermove', b.x, b.y);
  frame();
  expect(present).not.toHaveBeenCalled();
});

it('redraws a still 3D view at the chosen quality without replacing the board or moving the camera', () => {
  act(() => useCombatFx.setState({ enabled: false }));
  stand({ lean: 35, turn: 40 });
  const camera = { ...hook().camera }, layer = document.querySelector('[data-map-surface="3d"]');
  const draw = vi.spyOn(surface, 'draw');
  for (const quality of ['low', 'high'] as const) {
    draw.mockClear();
    act(() => useMapDisplay.setState({ quality }));
    frame();
    expect(draw).toHaveBeenCalledWith(expect.anything(), quality);
    expect(hook().camera).toEqual(camera);
    expect(layer?.isConnected).toBe(true);
  }
  expect(createMapSurface).toHaveBeenCalledOnce();
});
