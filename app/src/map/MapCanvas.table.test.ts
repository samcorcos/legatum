// @vitest-environment happy-dom
// The 3D table as the player handles it: the map component over the tests' own renderer view (tableStandIn.ts).
import { act, createElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useCombatFx } from '../feel';
import { hexEq, tileIndex } from '../hex';
import { useMapDisplay } from '../platform/mapDisplay';
import { useGame } from '../store';
import { FixtureClient, keepAliveCity, refreshVision } from '../test/fixtureEngine';
import type { Event, Hex } from '../types';
import { IDLE_FPS } from './idleLife';
import { MapCanvas } from './MapCanvas';
import { createMapSurface, type MapSurface } from './mapSurface';
import { playedBoard } from './playedBoard';
import { draw } from './render';
import { dragged, NORMAL, setStance, useStance } from './stance';
import { TableControls } from './TableControls';
import { tableStandIn } from './tableStandIn';
import { Board, type Camera } from './view';

vi.hoisted(() => { vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1'); Object.defineProperty(navigator, 'gpu', { value: {} }); });
vi.mock('./mapSurface', () => ({ createMapSurface: vi.fn() }));
vi.mock('./render', async (original) => ({ ...await original<typeof import('./render')>(), draw: vi.fn() }));

const W = 1200, H = 800;
type Hook = { toScreen(h: Hex): { x: number; y: number }; hexAt(x: number, y: number): Hex; camera: Camera; redraw(): void };
const hook = () => (window as unknown as { legatumMap: Hook }).legatumMap;
let root: Root, map: HTMLCanvasElement, frames: Map<number, FrameRequestCallback>, now: number;
let surface: MapSurface;
let own: { id: number; pos: Hex }, other: { id: number; pos: Hex }, enemy: { id: number; pos: Hex }, town: Hex;
const drawn = { pending: false, labelRects: [], bannerRects: [], bannerHits: [], liftedHits: [], unitHits: [] as unknown[], idle: false, spriteIdle: false, ring: null, ambient: [], ribbonIds: [] };
const frame = () => act(() => { const due = [...frames.values()]; frames.clear(); due.forEach((f) => f(now += 16)); });
const press = (type: string, x: number, y: number, more: PointerEventInit = {}) =>
  act(() => { map.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true, cancelable: true, ...more })); });
const click = (x: number, y: number) => { press('pointerdown', x, y); press('pointerup', x, y); };

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useMapDisplay.setState(useMapDisplay.getInitialState(), true);
  useCombatFx.setState({ enabled: true });
  vi.mocked(draw).mockReturnValue(drawn as never);
  frames = new Map(); now = performance.now();
  let id = 0;
  vi.stubGlobal('requestAnimationFrame', (f: FrameRequestCallback) => { frames.set(++id, f); return id; });
  vi.stubGlobal('cancelAnimationFrame', (i: number) => frames.delete(i));
  vi.spyOn(window, 'matchMedia').mockReturnValue(Object.assign(new EventTarget(), { matches: false }) as MediaQueryList);
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return this.matches('.map-wrap, .map-canvas') ? new DOMRect(0, 0, W, H) : new DOMRect(0, 0, 0, 0);
  });
  const noop = () => {};
  const ctx = { save: noop, restore: noop, setTransform: noop, resetTransform: noop, clearRect: noop, beginPath: noop, rect: noop, clip: noop, fillRect: noop };
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) { return this.classList.contains('map-canvas') ? ctx : null; } as never);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const s = client.debugState();
  s.terrain.fill('Grassland');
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
const stand = (s: typeof NORMAL) => { act(() => setStance(s)); frame(); };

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

it('keeps the solid pieces of the last frame for a partial repaint of the marks over them', () => {
  const units = new Map([[own.id, { x: 0, y: 0 }]]);
  const present = vi.spyOn(surface, 'draw').mockImplementation((input) => { input.modeledCities = new Set([3]); input.modeledUnits = units; return true; });
  // A damaged town's smoke repaints a few boxes. The renderer does not draw for it.
  vi.mocked(draw).mockReturnValue({ ...drawn, ambient: [{ x: 200, y: 200, w: 40, h: 40 }] } as never);
  const view = useGame.getState().views![0];
  act(() => useGame.setState({ views: [{ ...view, cities: view.cities.map((c) => ({ ...c, hp: 20 })) }] }));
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

it('the wheel holds the ground under the pointer on a leaned table', () => {
  stand({ lean: 30, turn: 75 });
  const hex = { q: 9, r: 8 }, a = hook().toScreen(hex), zoom = hook().camera.zoom;
  act(() => { // happy-dom's wheel event carries no pointer.
    map.dispatchEvent(Object.assign(new WheelEvent('wheel', { deltaY: -40, bubbles: true, cancelable: true }), { clientX: a.x, clientY: a.y, ctrlKey: true })); });
  frame();
  const b = hook().toScreen(hex);
  expect(hook().camera.zoom).toBeGreaterThan(zoom);
  expect(b.x).toBeCloseTo(a.x, 1); expect(b.y).toBeCloseTo(a.y, 1);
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
  // A turn that belongs to another view changes nothing.
  seen.length = 0;
  act(() => useGame.setState({ anim: { ...anim, start: now + 16 }, views: [{ ...after }] }));
  frame();
  expect(seen[0]).toEqual([0, false, false]);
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
