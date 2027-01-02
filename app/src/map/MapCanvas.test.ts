// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { centerOnWorld, mapPressed, mapTaken, slideMap } from './camera';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { useEmpire } from './empire';
import { createMapSurface, type MapSurface } from './mapSurface';
import { MapCanvas } from './MapCanvas';
import { tableStandIn } from './tableStandIn';
import { Board } from './view';
import { tileOnScreen } from './screenPos';
import { repaintLand, draw, HEX_SIZE, type Camera } from './render';
import { hexEq, hexToPixel, neighbors, pixelToHex, tileIndex } from '../hex';
import { useGame } from '../store';
import { getPerfSummary } from '../perfTelemetry';
import { useMapDisplay } from '../platform/mapDisplay';
import { DisplaySettings } from '../ui/DisplaySettings';
import * as cityFire from '../cityFire';
import { FixtureClient, spawnUnit, blankMap, keepAliveCity, refreshVision } from '../test/fixtureEngine';
import { clearTouch } from './mapTouch';
import { useAdvisor } from '../ui/advisorModel';
import { CelebrationProvider, MomentLane } from '../celebrate/MomentLane';
import { celebrationFixture } from '../test/celebrationFixture';
import { cancelFeedback, useCombatFx } from '../feel';
import { knownLegalSite, settlementSite } from '../settlement';
import { hexAt } from '../hex';
import { setOverlay } from './overlays';
import { buildCombatPlan, captureTime } from './combatFx';
import { playedBoard } from './playedBoard';
import { buildMomentPlan } from './momentFx';
import { MAP_STYLES } from './style';
import { TableLand } from './terrain';
import { Game } from '../wasm-pkg/legatum.js';
import type { Event, Hex, PlayerView } from '../types';

// Settings offers 3D only in a build that asks for it (LEGATUM_WEB_MAP=1), in a browser with a GPU.
vi.hoisted(() => {
  vi.stubEnv('VITE_LEGATUM_MAP_PREVIEW', '1');
  Object.defineProperty(navigator, 'gpu', { value: {} });
});
vi.mock('./mapSurface', () => ({ createMapSurface: vi.fn() }));
// Measuring a banner draws text, which this DOM cannot: a fixed reach stands in for it.
const BANNER = { left: 106, top: 90, right: 106, bottom: 20 };
vi.mock('./terrainVariant', async (original) => ({ ...await original<typeof import('./terrainVariant')>(), terrainSpritesReady: async () => {} }));
vi.mock('./render', async (original) => ({ ...await original<typeof import('./render')>(), bannerReach: vi.fn(() => BANNER), repaintLand: vi.fn(), draw: vi.fn(() => ({ labelRects: [], bannerRects: [], ambient: [] })) }));

const gpuBoard = () => { const { width, height } = useGame.getState().views![0]; return new Board(tableStandIn(width, height, 0)); };

let root: Root;
let map: HTMLCanvasElement;
let preference: MediaQueryList;
let frames: Map<number, FrameRequestCallback>;
let frameId: number;
const camera = () => (window as unknown as { legatumMap: { camera: Camera } }).legatumMap.camera;
const frame = (time: number) => act(() => {
  const callbacks = [...frames.values()];
  frames.clear();
  callbacks.forEach((callback) => callback(time));
});
const key = (target: HTMLElement, key: string) => {
  const e = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true });
  act(() => { target.focus(); target.dispatchEvent(e); });
  return e;
};

beforeEach(async () => {
  useCombatFx.getState().update({ enabled: true });
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.clearAllMocks();
  // Display preference outlives a canvas. Each test starts with a fresh session and surface queue.
  // Each test mounts the 2D map and asks for 3D itself.
  useMapDisplay.setState({ ...useMapDisplay.getInitialState(), enabled: false }, true);
  vi.mocked(createMapSurface).mockReset();
  document.body.innerHTML = '';
  frames = new Map();
  frameId = 0;
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => { frames.set(++frameId, cb); return frameId; });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id));
  preference = Object.assign(new EventTarget(), { matches: false }) as MediaQueryList;
  vi.spyOn(window, 'matchMedia').mockReturnValue(preference);
  // A frame for the hover alone clips the map canvas before it draws (the draw itself is mocked): give that canvas a context to clip.
  const clip = { save() {}, restore() {}, setTransform() {}, resetTransform() {}, clearRect() {}, beginPath() {}, rect() {}, clip() {}, fillRect() {} } as unknown as CanvasRenderingContext2D;
  // Cast: three's types add a WebGPU overload of getContext that a 2D mock cannot match.
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) { return this.classList.contains('map-canvas') ? clip : null; } as never);
  const client = new FixtureClient();
  const setup = await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.rule_experiments = { ...setup.rule_experiments, start_settlers: 1 };
  await client.newGame(setup);
  const view = client.view(0);
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view], orders: [[]], seat: 0, selection: { kind: 'unit', id: view.units[0].id }, focus: { hex: { q: 10, r: 10 }, seq: 1 } });
  const host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  act(() => root.render(createElement(MapCanvas)));
  map = host.querySelector('canvas')!;
  frame(performance.now());
});
afterEach(() => {
  act(() => root.unmount());
  useCombatFx.getState().update({ enabled: true });
  cancelFeedback();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

function mapMode(detail: '2d' | '3d') {
  act(() => { window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail })); });
}

it('presents only ready frames and returns to the same game on device loss', async () => {
  const gpu = { board: gpuBoard(), draw: vi.fn().mockReturnValueOnce(false).mockReturnValue(true), complete: vi.fn(() => true), dispose: vi.fn() };
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  const before = useGame.getState();
  expect(open).not.toHaveBeenCalled();
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(1));
  frame(performance.now());
  expect(map.dataset.mapMode).toBe('2d');
  frame(performance.now());
  expect(map.dataset.mapMode).toBe('3d');
  expect(getPerfSummary().env.renderer).toBe('3d');
  expect(gpu.draw.mock.lastCall![0]).toBe(vi.mocked(draw).mock.lastCall![1]);
  expect(document.querySelector('[data-map-surface]')).toBe(open.mock.calls[0][0]);
  act(() => { open.mock.calls[0][1]('lost'); });
  expect(useMapDisplay.getState()).toMatchObject({ enabled: false, failed: 'running' });
  expect(getPerfSummary().env.renderer).toBe('2d');
  frame(performance.now());
  expect(gpu.dispose).toHaveBeenCalledTimes(1);
  expect(document.querySelector('[data-map-surface]')).toBeNull();
  expect(map.dataset.mapMode).toBe('2d');
  expect(vi.mocked(draw).mock.lastCall![1].cam.table).toBeUndefined();
  expect(useGame.getState().client).toBe(before.client);
  expect(useGame.getState().selection).toEqual(before.selection);
  expect(useGame.getState().orders).toEqual(before.orders);
  open.mockResolvedValueOnce(gpu);
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledTimes(2));
  expect(useMapDisplay.getState()).toMatchObject({ enabled: true, failed: undefined });
  frame(performance.now());
  expect(map.dataset.mapMode).toBe('3d');
  expect(open.mock.calls[1][0]).not.toBe(open.mock.calls[0][0]);
});

it('a saved choice of 3D opens it', async () => {
  const open = vi.mocked(createMapSurface).mockResolvedValue({ board: gpuBoard(), draw: vi.fn().mockReturnValue(true), complete: vi.fn(() => true), dispose: vi.fn() });
  useMapDisplay.setState({ enabled: true });
  act(() => root.render(createElement(MapCanvas, { key: 'fresh' })));
  await act(() => vi.dynamicImportSettled());
  expect(open).toHaveBeenCalledTimes(1);
});

describe('starting the 3D map', () => {
  const gpu = { draw: vi.fn(() => true), complete: vi.fn(() => true), dispose: vi.fn() };
  const show = (hidden: boolean) => {
    vi.spyOn(document, 'hidden', 'get').mockReturnValue(hidden);
    document.dispatchEvent(new Event('visibilitychange'));
  };
  const saved = () => localStorage.getItem('legatum.map-view.v1');
  const pass = (seconds: number) => act(() => vi.advanceTimersByTimeAsync(seconds * 1000));
  /** 3D is asked for, and its renderer is ready or fails when the test says so. */
  async function start() {
    gpu.draw.mockReset().mockReturnValue(true);
    vi.useFakeTimers();
    localStorage.setItem('legatum.map-view.v1', '3d');
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    let ready!: () => Promise<void>, fail!: (error: Error) => Promise<void>;
    vi.mocked(createMapSurface).mockImplementationOnce(() => new Promise((resolve, reject) => {
      ready = async () => { resolve({ board: gpuBoard(), ...gpu }); await pass(0); frame(performance.now()); };
      fail = async (error) => { reject(error); await pass(0); };
    }));
    mapMode('3d');
    await vi.dynamicImportSettled();
    expect(createMapSurface).toHaveBeenCalledOnce();
    expect(map.dataset.mapStatus).toBe('loading');
    return { warn, ready, fail };
  }

  it('shows 3D however slowly it starts, up to a minute', async () => {
    const { warn, ready } = await start();
    await pass(59);
    await ready();
    expect(map.dataset.mapStatus).toBe('active');
    await pass(120);
    expect(map.dataset.mapStatus).toBe('active');
    expect(warn).not.toHaveBeenCalled();
  });

  it('says so on the map until the first whole picture is up, and stops saying it when 3D fails', async () => {
    const sign = () => document.querySelector('.map-starting:not(.map-stopped)')?.textContent;
    const { ready } = await start();
    expect(sign()).toBe('Starting the 3D map');
    act(() => vi.mocked(createMapSurface).mock.lastCall![3]!.slow!());
    expect(sign()).toBe('Starting the 3D mapThis takes longer the first time and after an update.');
    gpu.complete.mockReturnValue(false);
    await ready();
    await pass(5);
    expect([map.dataset.mapStatus, sign()]).toEqual(['active', expect.stringContaining('Starting the 3D map')]);
    gpu.complete.mockReturnValue(true);
    await pass(0.2);
    expect(sign()).toBeUndefined();
    vi.mocked(createMapSurface).mockRejectedValueOnce(new Error('no device'));
    act(() => mapMode('2d'));
    act(() => mapMode('3d'));
    expect(sign()).toBe('Starting the 3D map');
    await pass(0);
    expect([map.dataset.mapStatus, sign()]).toEqual(['failed', undefined]);
  });

  it('does not say so over the Empire map, which is whole without the land', async () => {
    const sign = () => document.querySelector('.map-starting:not(.map-stopped)')?.textContent;
    await start();
    act(() => useEmpire.setState({ empire: true }));
    expect(sign()).toBeUndefined();
    act(() => useEmpire.setState({ empire: false }));
    expect(sign()).toBe('Starting the 3D map');
  });

  it('does not count the time the tab is hidden', async () => {
    const { warn, ready } = await start();
    await pass(10);
    show(true);
    await pass(600);
    show(false);
    await pass(49);
    expect(map.dataset.mapStatus).toBe('loading');
    await ready();
    expect(map.dataset.mapStatus).toBe('active');
    expect(warn).not.toHaveBeenCalled();
  });

  it('gives up after a visible minute, says why once, and starts again from Settings', async () => {
    const { warn } = await start();
    await pass(30);
    show(true);
    show(false);
    await pass(29);
    expect(map.dataset.mapStatus).toBe('loading');
    await pass(1);
    expect(map.dataset.mapStatus).toBe('failed');
    expect(warn).toHaveBeenCalledExactlyOnceWith('3D map: back to 2D.', 'No picture after 60 seconds');
    expect(saved()).toBe('3d');
    const settings = createRoot(document.body.appendChild(document.createElement('div')));
    act(() => settings.render(createElement(DisplaySettings)));
    const note = () => document.querySelector('[role="status"]:not(.map-starting)')?.textContent;
    expect(note()).toBe("The 3D map couldn't start. Choose 3D to try again.");
    vi.mocked(createMapSurface).mockResolvedValueOnce({ board: gpuBoard(), ...gpu });
    act(() => [...document.querySelectorAll('button')].find((b) => b.textContent === '3D')!.click());
    await vi.dynamicImportSettled();
    await pass(0);
    frame(performance.now());
    expect(map.dataset.mapStatus).toBe('active');
    expect(note()).toBeUndefined();
    act(() => { vi.mocked(createMapSurface).mock.lastCall![1]('lost'); });
    expect(note()).toBe('The 3D map stopped. Choose 3D to try again.');
    act(() => settings.unmount());
  });

  it('gives a map that stops showing its own minute', async () => {
    const { ready } = await start();
    await pass(50);
    await ready();
    gpu.draw.mockReturnValue(false);
    (window as unknown as { legatumMap: { redraw(): void } }).legatumMap.redraw();
    await pass(0.1);
    frame(performance.now());
    expect(map.dataset.mapStatus).toBe('loading');
    await pass(59);
    expect(map.dataset.mapStatus).toBe('loading');
    await pass(1);
    expect(map.dataset.mapStatus).toBe('failed');
    expect(useMapDisplay.getState().failed).toBe('running');
  });

  it.each(['start', 'draw'])('goes back to 2D at once when it cannot %s', async (when) => {
    const { warn, ready, fail } = await start();
    const error = new Error('bad shader');
    if (when === 'start') await fail(error);
    else { gpu.draw.mockImplementation(() => { throw error; }); await ready(); }
    expect(map.dataset.mapStatus).toBe('failed');
    expect(warn).toHaveBeenCalledExactlyOnceWith('3D map: back to 2D.', error);
    expect(saved()).toBe('3d');
  });
});

it('keeps both visible layers together until the GPU can draw the latest camera', async () => {
  const gpu = { board: gpuBoard(), draw: vi.fn().mockReturnValue(true), complete: vi.fn(() => true), dispose: vi.fn() };
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  frame(performance.now());
  const layer = document.querySelector('[data-map-surface]');
  expect(layer).not.toBeNull();
  const redraw = () => (window as unknown as { legatumMap: { redraw(): void } }).legatumMap.redraw();
  vi.mocked(draw).mockClear();
  gpu.draw.mockReturnValueOnce('defer');
  capture();
  const unit = useGame.getState().views![0].units[0];
  const shown = tileOnScreen(unit.pos)!;
  act(() => useGame.getState().select(null));
  camera().x += HEX_SIZE * Math.sqrt(3);
  redraw();
  frame(performance.now());
  expect(draw).not.toHaveBeenCalled();
  expect(map.dataset.mapMode).toBe('3d');
  expect(document.querySelector('[data-map-surface]')).toBe(layer);
  expect(tileOnScreen(unit.pos)).toEqual(shown);
  mouse('pointerdown', unit.pos);
  mouse('pointerup', unit.pos);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: unit.id });
  camera().x += 1;
  frame(performance.now());
  expect(tileOnScreen(unit.pos)!.x).not.toBe(shown.x);
  expect(draw).toHaveBeenCalledOnce();
  expect(vi.mocked(draw).mock.lastCall![1].cam.table).toBeDefined();
  expect(vi.mocked(draw).mock.lastCall![1]).toBe(gpu.draw.mock.lastCall![0]);
});

it('never stands a new turn\'s marks over the last turn\'s board', async () => {
  const gpu = { board: gpuBoard(), draw: vi.fn().mockReturnValue(true), complete: vi.fn(() => true), dispose: vi.fn() };
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  frame(performance.now());
  const old = vi.mocked(draw).mock.lastCall![1].view;
  vi.mocked(draw).mockClear();
  gpu.draw.mockReturnValue('defer');
  const { views } = useGame.getState(), next = { ...views![0], turn: views![0].turn + 1 };
  act(() => useGame.setState({ views: [next, ...views!.slice(1)] }));
  for (let i = 1; i <= 8; i++) frame(performance.now() + i * 100);
  // Smoke and pulses may go on meanwhile, over the turn that is still up.
  for (const [, input] of vi.mocked(draw).mock.calls) expect(input.view).toBe(old);
  vi.mocked(draw).mockClear();
  gpu.draw.mockReturnValue(true);
  frame(performance.now() + 900);
  expect(vi.mocked(draw).mock.lastCall![1].view.turn).toBe(next.turn);
  expect(vi.mocked(draw).mock.lastCall![1]).toBe(gpu.draw.mock.lastCall![0]);
});

it('repaints the land before recording a fogged seat with the same player id', () => {
  const state = useGame.getState();
  expect(state.views![0].me).toBe(0);
  act(() => useGame.setState({ observer: { ...state.observer, active: true, perspective: 'god' } }));
  frame(performance.now());
  const clear = vi.mocked(repaintLand);
  clear.mockClear();
  vi.mocked(draw).mockClear();
  map.toggleAttribute('data-map-recording', true);
  const filtered = { ...state.views![0] };
  act(() => useGame.setState({ observer: { ...state.observer, active: true, perspective: 0 }, views: [filtered] }));
  expect(clear).toHaveBeenCalledOnce();
  expect(draw).toHaveBeenCalled();
  expect(clear.mock.invocationCallOrder[0]).toBeLessThan(vi.mocked(draw).mock.invocationCallOrder[0]);
  expect(vi.mocked(draw).mock.calls[0][1].view).toBe(filtered);
});

it('records the current ground behind the marks only during capture and after successful presentation', async () => {
  const gpu = { board: gpuBoard(), draw: vi.fn().mockReturnValue(true), complete: vi.fn(() => true), dispose: vi.fn() };
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  const ctx = map.getContext('2d')!;
  const copy = vi.fn<(source: CanvasImageSource, x: number, y: number) => void>(() => {
    expect(ctx.globalCompositeOperation).toBe('destination-over');
  });
  ctx.drawImage = copy;
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  frame(performance.now());
  expect(copy).not.toHaveBeenCalled();
  map.toggleAttribute('data-map-recording', true);
  map.dispatchEvent(new Event('legatum-map-recording'));
  expect(copy).not.toHaveBeenCalled();
  frame(performance.now());
  expect(copy).toHaveBeenCalledWith(open.mock.calls[0][0], 0, 0);
  expect(copy).toHaveBeenCalledOnce();
  gpu.draw.mockReturnValueOnce(false);
  map.dispatchEvent(new Event('legatum-map-recording'));
  copy.mockClear();
  frame(performance.now());
  expect(copy).not.toHaveBeenCalled();
  frame(performance.now());
  expect(copy).toHaveBeenCalledOnce();
  map.toggleAttribute('data-map-recording', false);
  map.dispatchEvent(new Event('legatum-map-recording'));
  frame(performance.now());
  expect(copy).toHaveBeenCalledOnce();
});

it('disposes a late surface without drawing it after opt-out', async () => {
  let resolve!: (gpu: MapSurface) => void;
  const open = vi.mocked(createMapSurface).mockReturnValueOnce(new Promise<MapSurface>((done) => { resolve = done; }));
  const gpu = { board: gpuBoard(), draw: vi.fn(), complete: vi.fn(() => true), dispose: vi.fn() };
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  mapMode('2d');
  resolve(gpu);
  await vi.waitFor(() => expect(gpu.dispose).toHaveBeenCalledOnce());
  frame(performance.now());
  expect(gpu.draw).not.toHaveBeenCalled();
  expect(map.dataset.mapMode).toBe('2d');
});

it.each([
  ['legendary', false], ['legendary', true], ['major', false],
] as const)('%s camera reveal respects reduced motion (%s) and leaves other tiers stationary', async (tier, reduced) => {
  Object.assign(preference, { matches: reduced });
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.matches('.map-canvas, .map-wrap, .game')) return new DOMRect(0, 0, 1440, 900);
    if (this.matches('.moment-lane')) return new DOMRect(384, 72, 704, 414);
    return new DOMRect();
  });
  await act(async () => {
    await celebrationFixture(tier);
    root.render(createElement(CelebrationProvider, null, createElement('div', { className: 'game' },
      createElement(MapCanvas), createElement(MomentLane))));
  });
  const at = useGame.getState().report!.moments![0][0].at!;
  const world = hexToPixel(at, HEX_SIZE);
  const start = { ...camera() };
  frame(performance.now());
  if (tier === 'legendary' && reduced) expect(camera().y).toBeLessThan(start.y);
  else expect(camera()).toEqual(start);
  frame(performance.now() + 400);
  if (tier === 'major') expect(camera()).toEqual(start);
  else {
    // The 1440px banner ends at y=486. The full tile plus its label clears that edge.
    const y = (world.y - camera().y) * camera().zoom + 450;
    expect(y - HEX_SIZE * camera().zoom).toBeGreaterThan(486);
    expect(y - BANNER.top, 'the city\'s banner clears it too').toBeGreaterThan(486);
    expect(camera().x).toBeCloseTo(start.x);
  }
});

it.each(['normal', 'ranged', 'move'] as const)('forecasts the Archer attack that right-click submits in %s mode', (mode) => {
  vi.useFakeTimers();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  for (const r of state.diplomacy?.relations ?? []) r.state = 'War';
  const archer = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const defender = state.units.find((u) => u.owner === 2 && u.kind === 'Spearman')!;
  state.units = [archer, defender];
  blankMap(state, 'Grassland');
  Object.assign(archer, { kind: 'Archer', hp: 20, pos: { q: 5, r: 5 } });
  defender.pos = { q: 6, r: 5 };
  const forecast = vi.spyOn(client, 'forecast');
  act(() => useGame.setState({ views: [client.view(0)], mode, selection: { kind: 'unit', id: archer.id } }));
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } }).legatumMap.toScreen(defender.pos);
  act(() => map.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, bubbles: true })));
  expect(forecast).toHaveBeenLastCalledWith(0, archer.id, defender.pos, 'Ranged');
  const shown = forecast.mock.results.at(-1)!.value;
  expect(shown.expected_damage_to_attacker).toBe(0);
  expect(shown.loss_chance).toBe(0);
  expect(document.querySelector('.forecast-kind')?.textContent).toBe('Ranged strike');
  act(() => map.dispatchEvent(new MouseEvent('contextmenu', { clientX: x, clientY: y, bubbles: true, cancelable: true })));
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RangedAttack', unit: archer.id, target: defender.pos }]);
});

it('arrow panning leaves text entry alone, pans from plain buttons, and stops a held key when focus or an overlay changes', () => {
  const input = document.body.appendChild(document.createElement('input'));
  const start = { ...camera() };
  expect(key(input, 'ArrowRight').defaultPrevented).toBe(false);
  frame(performance.now());
  expect(camera()).toEqual(start);
  // A clicked button keeps focus in most browsers: arrows still pan from it (the user's report).
  const button = document.body.appendChild(document.createElement('button'));
  expect(key(button, 'ArrowRight').defaultPrevented).toBe(true);
  expect(key(map, 'ArrowRight').defaultPrevented).toBe(true);
  frame(performance.now());
  expect(camera().x).toBeGreaterThan(start.x);
  act(() => input.focus());
  const stopped = { ...camera() };
  frame(performance.now());
  expect(camera()).toEqual(stopped);
  key(map, 'ArrowRight');
  const menu = document.body.appendChild(document.createElement('div'));
  menu.dataset.gameOverlay = '';
  frame(performance.now());
  expect(camera()).toEqual(stopped);
  expect(key(map, 'ArrowDown').defaultPrevented).toBe(false);
});

it('a pan key pressed and released between two frames still moves the map one step, and a stepped one adds nothing', () => {
  const release = (name: string) => act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: name, bubbles: true })); });
  const start = { ...camera() };
  key(map, 'ArrowRight');
  frame(performance.now());
  const step = camera().x - start.x;
  expect(step).toBeGreaterThan(0);
  release('ArrowRight');
  expect(camera().x).toBe(start.x + step);
  // No frame at all while the key is down.
  key(map, 'ArrowRight');
  release('ArrowRight');
  expect(camera().x).toBeCloseTo(start.x + 2 * step);
  frame(performance.now());
  expect(camera().x).toBeCloseTo(start.x + 2 * step);
  // An overlay that opened meanwhile keeps the key from the map.
  key(map, 'ArrowRight');
  const menu = document.body.appendChild(document.createElement('div'));
  menu.dataset.gameOverlay = '';
  release('ArrowRight');
  expect(camera().x).toBeCloseTo(start.x + 2 * step);
});

it('reacts to reduced motion by snapping camera travel, using final unit positions and a stationary ring', () => {
  const target = { q: 15, r: 12 };
  const view = useGame.getState().views![0];
  const unit = view.units[0];
  const time = performance.now();
  act(() => useGame.setState({
    focus: { hex: target, seq: 2 },
    anim: { start: time, duration: 1000, paths: new Map([[unit.id, [{ q: 0, r: 0 }, unit.pos]]]) },
  }));
  frame(time + 100);
  expect(vi.mocked(draw).mock.lastCall![1].unitPos.size).toBeGreaterThan(0);
  act(() => {
    Object.assign(preference, { matches: true });
    preference.dispatchEvent(new Event('change'));
  });
  frame(time + 150);
  const input = vi.mocked(draw).mock.lastCall![1];
  expect(camera()).toMatchObject(hexToPixel(target, HEX_SIZE));
  expect(input.unitPos.size).toBe(0); // Renderer falls back to the new view's final unit positions.
  expect(input.time).toBe(0);
  const draws = vi.mocked(draw).mock.calls.length;
  frame(time + 300);
  expect(vi.mocked(draw).mock.calls.length).toBe(draws); // No selection pulse while idle.
});

it('snaps a running camera focus and map playback when Map animations is switched Off', () => {
  const target = { q: 15, r: 12 };
  const view = useGame.getState().views![0];
  const unit = view.units[0];
  const time = performance.now();
  act(() => useGame.setState({
    focus: { hex: target, seq: 2 },
    anim: { start: time, duration: 1000, paths: new Map([[unit.id, [{ q: 0, r: 0 }, unit.pos]]]) },
  }));
  frame(time + 100);
  expect(vi.mocked(draw).mock.lastCall![1].unitPos.size).toBeGreaterThan(0);
  act(() => useCombatFx.getState().update({ enabled: false }));
  frame(time + 150);
  expect(camera()).toMatchObject(hexToPixel(target, HEX_SIZE));
  expect(vi.mocked(draw).mock.lastCall![1].unitPos.size).toBe(0);
});

it.each(['normal', 'ranged'] as const)('disables right-click commands after the game ends in %s mode', (mode) => {
  const edit = vi.fn();
  act(() => useGame.setState({ mode, editOrders: edit, views: useGame.getState().views!.map((v) => ({ ...v, finished: true })) }));
  act(() => map.dispatchEvent(new MouseEvent('contextmenu', { clientX: 450, clientY: 300, bubbles: true, cancelable: true })));
  expect(edit).not.toHaveBeenCalled();
  expect(useGame.getState().orders).toEqual([[]]);
});

it.each([false, true])('disables path dragging when the game ends before or during the drag (%s)', (duringDrag) => {
  const view = useGame.getState().views![0];
  const unit = view.units.find((u) => u.owner === view.me)!;
  const edit = vi.fn();
  const finished = () => useGame.setState({ views: [{ ...view, finished: true }] });
  act(() => {
    useGame.setState({ editOrders: edit, selection: { kind: 'unit', id: unit.id } });
    if (!duringDrag) finished();
  });
  Object.defineProperty(map, 'setPointerCapture', { value: vi.fn() });
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } }).legatumMap.toScreen(unit.pos);
  act(() => map.dispatchEvent(new PointerEvent('pointerdown', { clientX: x, clientY: y, button: 0, pointerId: 1, bubbles: true })));
  act(() => map.dispatchEvent(new PointerEvent('pointermove', { clientX: x + 80, clientY: y, pointerId: 1, bubbles: true })));
  if (duringDrag) act(finished);
  act(() => map.dispatchEvent(new PointerEvent('pointerup', { clientX: x + 80, clientY: y, pointerId: 1, bubbles: true })));
  expect(edit).not.toHaveBeenCalled();
  expect(useGame.getState().orders).toEqual([[]]);
});

function touch(type: string, hex: { q: number; r: number }, id = 1, offset = { x: 0, y: 0 }) {
  const point = (window as unknown as { legatumMap: { toScreen(h: typeof hex): { x: number; y: number } } }).legatumMap.toScreen(hex);
  act(() => map.dispatchEvent(new PointerEvent(type, { clientX: point.x + offset.x, clientY: point.y + offset.y, pointerId: id, pointerType: 'touch', button: 0, bubbles: true, cancelable: true })));
}
function tap(hex: { q: number; r: number }) { touch('pointerdown', hex); touch('pointerup', hex); }
/** A tile beside the unit with none of the player's own units or cities: tapping it previews a move. */
function emptyBeside(unit: { pos: { q: number; r: number } }, step = 1) {
  const v = useGame.getState().views![0];
  for (const [dq, dr] of [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]]) {
    const h = { q: unit.pos.q + dq * step, r: unit.pos.r + dr * step };
    if (!v.units.some((u) => u.pos.q === h.q && u.pos.r === h.r) && !v.cities.some((c) => c.pos.q === h.q && c.pos.r === h.r)) return h;
  }
  throw new Error('no empty tile beside the unit');
}
function capture() { Object.defineProperty(map, 'setPointerCapture', { value: vi.fn(), configurable: true }); }

it('keeps hover clear throughout a mouse pan and restores it on the next free move', () => {
  capture();
  const tile = emptyBeside(useGame.getState().views![0].units[0]);
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: typeof tile): { x: number; y: number } } }).legatumMap.toScreen(tile);
  const send = (type: string, dx: number) => {
    act(() => map.dispatchEvent(new PointerEvent(type, { clientX: x + dx, clientY: y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true })));
    frame(performance.now());
    return vi.mocked(draw).mock.lastCall![1].hover;
  };
  expect(send('pointermove', 0)).toEqual(tile);
  send('pointerdown', 0);
  expect(send('pointermove', 40)).toBeNull();
  expect(send('pointermove', 80)).toBeNull();
  send('pointerup', 80);
  expect(send('pointermove', 81)).toEqual(tile);
});

function settlerAtLegalSite() {
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  blankMap(state, 'Grassland');
  state.players.forEach((player) => player.explored.fill(1));
  const start = client.view(0);
  const site = start.tiles.map((_, i) => hexAt(i, start.width)).find((hex) => knownLegalSite(start, hex))!;
  state.units.find((u) => u.owner === 0 && u.kind === 'Settler')!.pos = site;
  const view = client.view(0);
  act(() => useGame.setState({ views: [view] }));
  return { view, settler: view.units.find((u) => u.owner === view.me && u.kind === 'Settler')! };
}

function selectSpearmanByCity() {
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  blankMap(state, 'Grassland');
  client.endTurn({});
  const founded = client.debugState();
  const city = founded.cities.find((c) => c.owner === 0)!;
  const unit = founded.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  unit.pos = neighbors(city.pos).find((h) => tileIndex(h, founded.width, founded.height) >= 0 && !founded.units.some((u) => hexEq(u.pos, h)))!;
  act(() => useGame.setState({ views: [client.view(0)], selection: { kind: 'unit', id: unit.id } }));
  return { client, unit, city };
}

it.each(['unit', 'city'] as const)('taps select a %s; holding or Inspect opens its actions without orders', (kind) => {
  vi.useFakeTimers(); capture();
  const { unit, city } = selectSpearmanByCity();
  act(() => {
    Object.assign(preference, { matches: true });
    preference.dispatchEvent(new Event('change'));
    useGame.getState().select(null);
  });
  act(() => root.render(createElement(MapCanvas)));
  const target = kind === 'unit' ? unit : city;
  tap(target.pos);
  expect(useGame.getState().selection).toEqual({ kind, id: target.id });
  expect(document.querySelector('[aria-label="Tile actions"]')).toBeNull();
  touch('pointerdown', target.pos);
  act(() => vi.advanceTimersByTime(600));
  touch('pointerup', target.pos);
  expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => (document.querySelector('[aria-label="Close tile actions"]') as HTMLButtonElement).click());
  expect(document.querySelector('.map-touch-card')).toBeNull();
  act(() => root.render(createElement(MapCanvas, { inspectRequest: { ...target.pos } })));
  expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('reveals a selected unit on panel resize until the player pans, and again on viewport resize', () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
  let notify!: ResizeObserverCallback;
  vi.stubGlobal('ResizeObserver', class {
    constructor(private callback: ResizeObserverCallback) {}
    observe(el: Element) { if (el.matches('.left-dock')) notify = this.callback; }
    disconnect() {}
  });
  let covered = false;
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    if (this.matches('.map-canvas, .map-wrap, .game')) return new DOMRect(0, 0, 1000, 600);
    if (covered && this.matches('.minimap')) return new DOMRect(0, 0, 540, 600);
    return new DOMRect();
  });
  const { unit } = selectSpearmanByCity();
  act(() => useGame.setState({ focus: { hex: unit.pos, seq: 1 } }));
  act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas),
    createElement('div', { className: 'left-dock' }), createElement('div', { className: 'minimap' }))));
  const resize = (selector: string) => {
    const entries = Array.from(document.querySelectorAll(selector), target => ({ target } as ResizeObserverEntry));
    act(() => notify(entries, {} as ResizeObserver));
    act(() => vi.advanceTimersByTime(800));
    frame(performance.now());
  };
  const at = hexToPixel(unit.pos, HEX_SIZE);
  resize('.map-canvas');
  expect(camera()).toMatchObject(at);
  covered = true;
  resize('.minimap, .left-dock');
  expect(camera().x).toBeLessThan(at.x);
  act(() => centerOnWorld(at.x, at.y));
  resize('.minimap, .left-dock');
  resize('.left-dock');
  expect(camera()).toMatchObject(at);
  resize('.map-canvas');
  expect(camera().x).toBeLessThan(at.x);
});

it('defers map resize writes until the next frame and ignores unchanged canvas dimensions', () => {
  const notifies: ResizeObserverCallback[] = [];
  vi.stubGlobal('ResizeObserver', class {
    constructor(private callback: ResizeObserverCallback) {}
    observe(el: Element) { if (el.matches('.map-wrap')) notifies.push(this.callback); }
    disconnect() {}
  });
  const notifyAll = () => { for (const notify of notifies) notify([], {} as ResizeObserver); };
  let height = 600;
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
    return this.matches('.map-wrap') ? new DOMRect(0, 0, 800, height) : new DOMRect();
  });
  act(() => root.render(createElement(MapCanvas, { key: 'resize-regression' })));
  const canvas = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
  const before = canvas.height;
  const writes = vi.spyOn(canvas, 'height', 'set');
  height = 420;
  act(() => { notifyAll(); notifyAll(); });
  expect(canvas.height).toBe(before); // No writes inside observer delivery.
  frame(performance.now());
  expect(canvas.style.height).toBe('420px');
  expect(writes).toHaveBeenCalledTimes(1);
  act(() => notifyAll());
  frame(performance.now());
  expect(writes).toHaveBeenCalledTimes(1);
});

it('touch previews the path without orders, then tap-tap or Confirm uses the desktop command', () => {
  vi.useFakeTimers(); capture();
  // Open ground, so the generated start's terrain cannot block the second target.
  const client = useGame.getState().client as FixtureClient;
  blankMap(client.debugState(), 'Grassland');
  act(() => useGame.setState({ views: [client.view(0)] }));
  const unit = useGame.getState().views![0].units[0];
  const target = emptyBeside(unit);
  tap(target);
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(document.querySelector('.confirm-order')?.textContent).toBe('Confirm move');
  frame(performance.now());
  expect(vi.mocked(draw).mock.lastCall![1].path?.length).toBeGreaterThan(0);
  tap(target);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: target }]);
  expect(document.querySelector('.confirm-order')).toBeNull();
  const other = emptyBeside(unit, 2);
  tap(other);
  act(() => vi.advanceTimersByTime(20));
  frame(performance.now() + 100);
  const confirmedPath = vi.mocked(draw).mock.lastCall![1].path!.map((step) => step.hex);
  act(() => (document.querySelector('.confirm-order') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnitPath', unit: unit.id, to: other, path: confirmedPath }]);
});

it.each(['city', 'territory'] as const)('touch previews and confirms a Spearman move into empty owned %s', (destination) => {
  vi.useFakeTimers(); capture();
  const { unit, city } = selectSpearmanByCity();
  const view = useGame.getState().views![0];
  const target = destination === 'city' ? city.pos : neighbors(city.pos).find((h) =>
    view.tiles[tileIndex(h, view.width, view.height)]?.owner === view.me && !view.units.some((u) => hexEq(u.pos, h)))!;
  expect(view.tiles[tileIndex(target, view.width, view.height)].owner).toBe(view.me);
  expect(view.units.some((u) => hexEq(u.pos, target))).toBe(false);
  tap(target);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: unit.id });
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(document.querySelector('.confirm-order')?.textContent).toBe('Confirm move');
  frame(performance.now());
  expect(vi.mocked(draw).mock.lastCall![1].path?.at(-1)?.hex).toEqual(target);
  tap(target);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: target }]);
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(document.querySelector('.confirm-order')).toBeNull();
});

it.each([false, true])('long-press on an empty owned city offers a garrison move without committing (preview already open: %s)', (previewOpen) => {
  vi.useFakeTimers(); capture();
  const { unit, city } = selectSpearmanByCity();
  if (previewOpen) tap(city.pos);
  touch('pointerdown', city.pos);
  act(() => vi.advanceTimersByTime(600));
  expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
  expect(document.querySelector('.confirm-order')?.textContent).toBe('Confirm move');
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: unit.id });
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => map.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })));
  touch('pointerup', city.pos);
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => (document.querySelector('.confirm-order') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: city.pos }]);
  expect(useGame.getState().errors[0]).toEqual([]);
});

it.each([false, true])('touch still selects another own unit instead of previewing a move (in city: %s)', (inCity) => {
  vi.useFakeTimers(); capture();
  const { client, city } = selectSpearmanByCity();
  const other = client.debugState().units.find((u) => u.owner === 0 && u.kind === 'Scout')!;
  if (inCity) other.pos = city.pos;
  act(() => useGame.setState({ views: [client.view(0)] }));
  tap(other.pos);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: other.id });
  expect(document.querySelector('.confirm-order')).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('touch still selects an empty owned city when no unit is selected', () => {
  vi.useFakeTimers(); capture();
  const { city } = selectSpearmanByCity();
  act(() => useGame.getState().select(null));
  tap(city.pos);
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  expect(document.querySelector('.confirm-order')).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
});

describe('selecting a city under a panel', () => {
  // The city stands mid-map, 500 px along, with a panel of this width down the left.
  function selectCovered(reduced = false, panel = 540) {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] }); capture();
    Object.assign(preference, { matches: reduced });
    const { city } = selectSpearmanByCity();
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('.map-canvas, .map-wrap, .game')) return new DOMRect(0, 0, 1000, 600);
      if (this.matches('.report')) return new DOMRect(0, 0, panel, 600);
      return new DOMRect();
    });
    act(() => useGame.setState({ selection: null, focus: { hex: city.pos, seq: 1 } }));
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas, { key: `covered-${reduced}-${panel}` }), createElement('div', { className: 'report' }))));
    map = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
    capture();
    frame(performance.now());
    const start = { ...camera() };
    act(() => useGame.getState().select({ kind: 'city', id: city.id }));
    act(() => vi.advanceTimersByTime(420));
    return { start, city };
  }

  it('glides the map until the banner is clear', () => {
    const { start, city } = selectCovered();
    expect(camera(), 'it sets off from where it was').toEqual(start);
    frame(performance.now() + 100);
    const midway = camera().x;
    expect(midway).toBeLessThan(start.x);
    frame(performance.now() + 400);
    expect(camera().x).toBeLessThan(midway);
    const x = (hexToPixel(city.pos, HEX_SIZE).x - camera().x) * camera().zoom + 500;
    expect(x - BANNER.left, 'the banner clears the panel').toBeGreaterThanOrEqual(550);
    const end = { ...camera() };
    frame(performance.now() + 800);
    expect(camera()).toEqual(end);
  });

  it('does not move for a wide banner that is clear by 12 px', () => {
    // 12 px between the panel and the banner.
    const { start } = selectCovered(false, 500 - BANNER.left - 12);
    frame(performance.now() + 400);
    expect(camera()).toEqual(start);
  });

  it.each(['[data-game-map]', '.report'])('stops where it is when the mouse starts to aim over %s', (selector) => {
    selectCovered();
    frame(performance.now() + 100);
    const midway = { ...camera() };
    act(() => { for (const clientX of [600, 620]) document.querySelector(selector)!.dispatchEvent(new PointerEvent('pointermove', { clientX, clientY: 300, pointerType: 'mouse', bubbles: true })); });
    frame(performance.now() + 400);
    expect(camera()).toEqual(midway);
  });

  it('gives way to a minimap click, which lands where it was asked', () => {
    selectCovered();
    frame(performance.now() + 100);
    act(() => centerOnWorld(900, 700, false));
    frame(performance.now() + 400);
    expect(camera()).toMatchObject({ x: 900, y: 700 });
  });

  it('is dropped when the player has already sent the map elsewhere', () => {
    const { start, city } = selectCovered();
    act(() => useGame.getState().select(null));
    act(() => useGame.getState().select({ kind: 'city', id: city.id }));
    // The place asked for leaves the city under the panel, so a postponed glide would still have somewhere to go.
    const asked = { x: start.x + 10, y: start.y };
    act(() => centerOnWorld(asked.x, asked.y, true));
    act(() => vi.advanceTimersByTime(420));
    frame(performance.now() + 250);
    const later = performance.now() + 1000;
    vi.spyOn(performance, 'now').mockReturnValue(later);
    act(() => vi.advanceTimersByTime(1000));
    frame(later + 400);
    expect(camera().x).toBeCloseTo(asked.x);
    expect(camera().y).toBeCloseTo(asked.y);
  });

  it('leaves the hover on what is under a still mouse once it has stopped', () => {
    selectCovered();
    const send = (type: string) => act(() => { map.dispatchEvent(new PointerEvent(type, { clientX: 700, clientY: 300, pointerType: 'mouse', bubbles: true })); });
    const hovered = () => vi.mocked(draw).mock.lastCall![1].hover;
    const under = () => pixelToHex(camera().x + 200 / camera().zoom, camera().y, HEX_SIZE);
    const before = under();
    send('pointermove');
    frame(performance.now() + 10);
    // The mouse starts in fog. Only the glide brings explored land under it.
    const v = useGame.getState().views![0];
    expect(v.tiles[tileIndex(before, v.width, v.height)].explored).toBe(false);
    expect(hovered()).toBeNull();
    frame(performance.now() + 400);
    act(() => vi.advanceTimersByTime(120));
    frame(performance.now() + 450);
    expect(hovered()).toEqual(under());
    expect(hovered()).not.toEqual(before);
    // A mouse that has left the map gets no hover back.
    send('pointerout');
    act(() => centerOnWorld(900, 700, false));
    frame(performance.now() + 500);
    act(() => vi.advanceTimersByTime(120));
    frame(performance.now() + 550);
    expect(hovered()).toBeNull();
  });

  it('is there at once with reduced motion', () => {
    const { start } = selectCovered(true);
    const now = { ...camera() };
    expect(now.x).toBeLessThan(start.x);
    frame(performance.now() + 400);
    expect(camera()).toEqual(now);
  });
});

it('clicking an occupation-locked garrison never enters unit selection and shows the toast notice', () => {
  vi.useFakeTimers(); capture();
  const { unit, city } = selectSpearmanByCity();
  const view = structuredClone(useGame.getState().views![0]);
  const locked = view.units.find((u) => u.id === unit.id)!;
  locked.pos = city.pos;
  locked.occupation_lock = 1;
  act(() => {
    useGame.setState({ views: [view], selection: null, error: null });
  });
  tap(city.pos);
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  expect(useGame.getState().error).toMatch(/ is garrisoning .+: it cannot leave or shoot until Peace with .+\.$/);
});

it('desktop hover keeps the city selection affordance and right-click still orders a garrison move', () => {
  vi.useFakeTimers();
  const { unit, city } = selectSpearmanByCity();
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: typeof city.pos): { x: number; y: number } } }).legatumMap.toScreen(city.pos);
  act(() => map.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, pointerType: 'mouse', bubbles: true })));
  frame(performance.now());
  expect(vi.mocked(draw).mock.lastCall![1].hoverSelect).toBe(true);
  expect(vi.mocked(draw).mock.lastCall![1].path).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => map.dispatchEvent(new MouseEvent('contextmenu', { clientX: x, clientY: y, bubbles: true, cancelable: true })));
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: city.pos }]);
  expect(useGame.getState().errors[0]).toEqual([]);
});

it('shows a tile card from mousemove when no pointermove arrives', () => {
  vi.useFakeTimers();
  act(() => useGame.getState().select(null));
  const unit = useGame.getState().views![0].units[0];
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: typeof unit.pos): { x: number; y: number } } }).legatumMap.toScreen(unit.pos);
  act(() => map.dispatchEvent(new MouseEvent('mousemove', { clientX: x, clientY: y, bubbles: true })));
  act(() => vi.advanceTimersByTime(700));
  expect(document.querySelector('.tilecard')).not.toBeNull();
});

it.each(['normal', 'ranged', 'move'] as const)('touch previews the same combat forecast as right-click in %s mode', (mode) => {
  vi.useFakeTimers(); capture();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  for (const r of state.diplomacy?.relations ?? []) r.state = 'War';
  const archer = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const defender = state.units.find((u) => u.owner === 2 && u.kind === 'Spearman')!;
  state.units = [archer, defender]; blankMap(state, 'Grassland');
  Object.assign(archer, { kind: 'Archer', pos: { q: 5, r: 5 } }); defender.pos = { q: 7, r: 5 };
  const forecast = vi.spyOn(client, 'forecast');
  act(() => useGame.setState({ views: [client.view(0)], mode, selection: { kind: 'unit', id: archer.id } }));
  tap(defender.pos);
  expect(forecast).toHaveBeenLastCalledWith(0, archer.id, defender.pos, 'Ranged');
  expect(document.querySelector('.forecast-kind')?.textContent).toBe('Ranged strike');
  expect(useGame.getState().orders[0]).toEqual([]);
  tap(defender.pos);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RangedAttack', unit: archer.id, target: defender.pos }]);
});

it.each([[1, 'Confirm attack'], [4, 'Confirm order']] as const)('a melee attack %i tiles away confirms with "%s" (no attack this turn when it lands later)', (gap, label) => {
  vi.useFakeTimers(); capture();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  for (const r of state.diplomacy?.relations ?? []) r.state = 'War';
  const spear = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const defender = state.units.find((u) => u.owner === 2 && u.kind === 'Spearman')!;
  state.units = [spear, defender]; blankMap(state, 'Grassland');
  spear.pos = { q: 5, r: 5 }; defender.pos = { q: 5 + gap, r: 5 };
  act(() => useGame.setState({ views: [client.view(0)], mode: 'normal', selection: { kind: 'unit', id: spear.id } }));
  tap(defender.pos);
  expect(document.querySelector('.forecast-kind')?.textContent).toBe('Attack');
  expect(document.querySelector('.confirm-order')?.textContent).toBe(label);
});

it('a tap that selects what the advisor asks for opens no tile card; any other tap does', () => {
  vi.useFakeTimers(); capture();
  const client = useGame.getState().client as FixtureClient, state = client.debugState();
  const scout = state.units.find((u) => u.owner === 0)!, city = state.cities.find((c) => c.owner === 0)!;
  state.units = [scout]; blankMap(state, 'Grassland');
  scout.pos = { q: 5, r: 5 }; city.pos = { q: 8, r: 5 };
  const other = spawnUnit(state, 0, 'Archer', { q: 5, r: 7 }, false), guard = spawnUnit(state, 0, 'Archer', { q: 8, r: 5 }, false);
  refreshVision(state);
  const card = () => document.querySelector('.map-touch-card');
  const tapAsked = (asked: { q: number; r: number } | null, at: { q: number; r: number }) => {
    act(() => { clearTouch(); useAdvisor.setState({ tileTarget: asked }); });
    vi.advanceTimersByTime(1000);
    tap(at);
    return { selected: useGame.getState().selection, card: !!card() };
  };
  act(() => useGame.setState({ views: [client.view(0)], mode: 'normal', selection: null }));
  expect(tapAsked(scout.pos, scout.pos)).toEqual({ selected: { kind: 'unit', id: scout.id }, card: false });
  // The same Scout again, to read its tile: he now asks for somewhere else, or still for this tile.
  expect(tapAsked({ q: 6, r: 5 }, scout.pos)).toEqual({ selected: { kind: 'unit', id: scout.id }, card: true });
  expect(tapAsked(scout.pos, scout.pos).card).toBe(true);
  // Another waiting unit than the one he asked for.
  act(() => useGame.setState({ selection: null }));
  expect(tapAsked(scout.pos, other.pos)).toEqual({ selected: { kind: 'unit', id: other.id }, card: true });
  // A city tapped several times to reach a unit in it.
  act(() => useGame.setState({ selection: null }));
  const reached = [tapAsked(city.pos, city.pos), tapAsked(city.pos, city.pos)];
  expect(reached.map((r) => r.card)).toEqual([false, false]);
  expect(reached.map((r) => r.selected!.id).sort()).toEqual([city.id, guard.id].sort());
  act(() => { clearTouch(); useAdvisor.setState({ tileTarget: null }); });
});

/** Our Spearman 2 tiles from an enemy Spearman at Peace, our Archer between them; `relation` is our standing with them. */
function warSetup(relation: 'Peace' | 'Alliance') {
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  const spear = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const defender = state.units.find((u) => u.owner === 2 && u.kind === 'Spearman')!;
  state.units = [spear, defender]; blankMap(state, 'Grassland');
  spawnUnit(state, 0, 'Archer', { q: 6, r: 5 }, false);
  spear.pos = { q: 5, r: 5 }; defender.pos = { q: 7, r: 5 };
  const team = state.players[defender.owner].team;
  for (const r of state.diplomacy?.relations ?? []) {
    if ((r.a === 0 && r.b === team) || (r.b === 0 && r.a === team)) Object.assign(r, { state: relation, guarantee_until: 0 });
  }
  return { client, spear, defender, team };
}

it('a War declared this turn plans the route too: a target 2 turns away says "No attack this turn" (#2099)', () => {
  vi.useFakeTimers(); capture();
  const { client, spear, defender, team } = warSetup('Peace');
  act(() => useGame.setState({ views: [client.view(0)], orders: [[{ type: 'DeclareWar', against: team, breach: false }]], mode: 'normal', selection: { kind: 'unit', id: spear.id } }));
  tap(defender.pos);
  const card = document.querySelector('.map-touch-card')!;
  expect(card.querySelector('.map-touch-head b')?.textContent).toMatch(/^Move toward /);
  expect(card.textContent).toContain('No attack this turn');
  expect(card.textContent).not.toContain('No known path');
  act(() => (card.querySelector('[aria-label="Close tile actions"]') as HTMLButtonElement).click());
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } }).legatumMap.toScreen(defender.pos);
  act(() => map.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, pointerType: 'mouse', bubbles: true })));
  expect(document.querySelector('[data-testid="forecast-headline"]')?.textContent).toBe('No attack this turn');
});

it('a War on an ally that starts next turn: the touch card names the unit and a second attack never asks to declare again (#2099)', () => {
  vi.useFakeTimers(); capture();
  const { client, spear, defender, team } = warSetup('Alliance');
  act(() => useGame.setState({ views: [client.view(0)], orders: [[{ type: 'DeclareWar', against: team, breach: false }]], mode: 'normal', selection: { kind: 'unit', id: spear.id } }));
  tap(defender.pos);
  const title = document.querySelector('.map-touch-card .map-touch-head b')?.textContent ?? '';
  expect(title).not.toMatch(/^Attack/);
  expect(title).toMatch(/’s? Spearman$/);
  expect(document.querySelector('.map-touch-card')?.textContent).toContain('starts next turn');
  expect(document.querySelector('.map-touch-card .confirm-order')).toBeNull();
  tap(defender.pos);
  expect(useGame.getState().warPrompt).toBeNull();
  expect(useGame.getState().error).toContain('starts next turn');
});

it('a refused War on an ally starts nothing: the map still offers to declare it (#4798)', () => {
  vi.useFakeTimers(); capture();
  const { client, spear, defender, team } = warSetup('Alliance');
  act(() => useGame.setState({ views: [client.view(0)], orders: [[{ type: 'DeclareWar', against: team, breach: false }]], errors: [[{ index: 0, message: 'Not enough Gold.' }]], mode: 'normal', selection: { kind: 'unit', id: spear.id } }));
  tap(defender.pos);
  expect(document.querySelector('.map-touch-card')?.textContent).not.toContain('starts next turn');
  tap(defender.pos);
  expect(useGame.getState().error ?? '').not.toContain('starts next turn');
  expect(useGame.getState().warPrompt?.team).toBe(team);
});

it('drops Confirm order on a doomed unit preview while keeping Close and Tile details (#1632 item 19)', () => {
  vi.useFakeTimers(); capture();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  const spear = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  blankMap(state, 'Grassland');
  spear.pos = { q: 5, r: 5 };
  spear.hp = 5;
  state.units = [spear];
  const spy = vi.spyOn(cityFire, 'cityFireIsLethal').mockImplementation((_v, u) => u.id === spear.id);
  try {
    const dest = { q: 6, r: 5 };
    act(() => useGame.setState({ views: [client.view(0)], mode: 'normal', selection: { kind: 'unit', id: spear.id } }));
    tap(dest);
    expect(document.querySelector('.map-touch-card')).not.toBeNull();
    expect(document.querySelector('.confirm-order')).toBeNull();
    expect(document.querySelector('[aria-label="Close tile actions"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="touch-tile-details"]')).not.toBeNull();
  } finally {
    spy.mockRestore();
  }
});

it('keeps the doomed map cue when a queued saving upgrade is rejected in orderErrors (#1632 item 15)', () => {
  const client = useGame.getState().client as FixtureClient;
  const view = client.view(0);
  const spear = view.units.find((u) => u.owner === 0 && u.military)!;
  const lethalSpy = vi.spyOn(cityFire, 'cityFireIsLethal').mockImplementation((_v, u) => u.id === spear.id);
  const savesSpy = vi.spyOn(cityFire, 'upgradeSaves').mockImplementation((_v, u) => u.id === spear.id);
  try {
    const orders = [[{ type: 'UpgradeUnit' as const, unit: spear.id }]];
    act(() => useGame.setState({ views: [view], orders, errors: [[]] }));
    frame(100);
    expect(vi.mocked(draw).mock.calls.at(-1)?.[1].doomedUnits?.has(spear.id)).toBe(false);

    // Reject the queued upgrade via orderErrors without changing orders: the doomed map cue returns.
    act(() => useGame.setState({ errors: [[{ index: 0, message: 'Not enough Gold to upgrade.' }]] }));
    frame(200);
    expect(vi.mocked(draw).mock.calls.at(-1)?.[1].doomedUnits?.has(spear.id)).toBe(true);
  } finally {
    lethalSpy.mockRestore();
    savesSpy.mockRestore();
  }
});

it('long-press opens actions without an order, including the native contextmenu and release', () => {
  vi.useFakeTimers(); capture();
  const unit = useGame.getState().views![0].units[0];
  const target = emptyBeside(unit);
  touch('pointerdown', target);
  act(() => vi.advanceTimersByTime(600));
  expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
  act(() => map.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })));
  touch('pointerup', target);
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => (document.querySelector('.confirm-order') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: target }]);
});

it('a press takes the map at once and holds it until release; the advisor making room does not (#4834)', () => {
  capture();
  const target = emptyBeside(useGame.getState().views![0].units[0]), before = mapTaken();
  act(() => slideMap({ x: 100, y: 100 }, { x: 140, y: 100 }));
  expect([mapTaken(), mapPressed()]).toEqual([before, false]);
  touch('pointerdown', target);
  expect([mapTaken() > before, mapPressed()]).toEqual([true, true]);
  touch('pointercancel', target);
  expect(mapPressed()).toBe(false);
});

it('canceled touch and lost capture never select or order, and selection changes discard previews', () => {
  vi.useFakeTimers(); capture();
  const before = useGame.getState().selection;
  const unit = useGame.getState().views![0].units[0];
  const target = emptyBeside(unit);
  touch('pointerdown', target); touch('pointercancel', target); touch('pointerup', target);
  act(() => vi.advanceTimersByTime(600));
  expect(useGame.getState().selection).toEqual(before);
  expect(useGame.getState().orders[0]).toEqual([]);
  touch('pointerdown', target); touch('lostpointercapture', target); touch('pointerup', target);
  expect(document.querySelector('.confirm-order')).toBeNull();
  tap(target);
  act(() => useGame.getState().select(null));
  expect(document.querySelector('.confirm-order')).toBeNull();
});

it('double-tap zooms on a selected unit without ordering, and a subsequent touch drag only pans', () => {
  vi.useFakeTimers(); capture();
  const unit = useGame.getState().views![0].units[0];
  const zoom = camera().zoom;
  tap(unit.pos); tap(unit.pos);
  expect(camera().zoom).toBeCloseTo(zoom * 1.5);
  expect(useGame.getState().orders[0]).toEqual([]);
  const start = { ...camera() };
  touch('pointerdown', unit.pos);
  touch('pointermove', unit.pos, 1, { x: 100, y: 0 });
  touch('pointerup', unit.pos);
  expect(camera().x).not.toBe(start.x);
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('a moving pinch captures both fingers and never commits when either is lifted', () => {
  vi.useFakeTimers(); capture();
  const unit = useGame.getState().views![0].units[0];
  touch('pointerdown', unit.pos, 1, { x: -50, y: 0 });
  touch('pointerdown', unit.pos, 2, { x: 50, y: 0 });
  expect(map.setPointerCapture).toHaveBeenCalledTimes(2);
  touch('pointermove', unit.pos, 2, { x: 100, y: 0 });
  act(() => vi.advanceTimersByTime(600));
  touch('pointerup', unit.pos, 1); touch('pointerup', unit.pos, 2);
  expect(document.querySelector('.map-touch-card')).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
});

function chooseLens(name: string) {
  const button = [...document.querySelectorAll<HTMLButtonElement>('[role="radio"]')].find((b) => b.textContent === name)!;
  act(() => button.click());
}
const chosenLens = () => document.querySelector('[role="radio"][aria-checked="true"]')?.textContent;

it('auto-enables Settle temporarily, remembers explicit choices, and restores them after leaving a Settler', () => {
  const v = useGame.getState().views![0];
  const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Settler')!;
  const spearman = v.units.find((u) => u.owner === v.me && u.kind === 'Spearman')!;
  act(() => useGame.setState({ selection: { kind: 'unit', id: spearman.id } }));
  chooseLens('Default');
  // An overlay the player turned on rides through every automatic switch.
  act(() => setOverlay('yields', true));
  act(() => useGame.setState({ selection: { kind: 'unit', id: settler.id } }));
  expect(chosenLens()).toBe('Settle');
  frame(performance.now());
  expect(vi.mocked(draw).mock.lastCall![1].lensTiles!.filter((t) => t.rank)).toHaveLength(3);
  expect(vi.mocked(draw).mock.lastCall![1].overlays).toMatchObject({ yields: true });
  expect(vi.mocked(draw).mock.lastCall![1].yieldTiles!.length).toBeGreaterThan(0);
  act(() => useGame.setState({ selection: { kind: 'unit', id: spearman.id } }));
  expect(chosenLens()).toBe('Default');
  expect(document.querySelector('[role="checkbox"][data-overlay="yields"]')?.getAttribute('aria-checked')).toBe('true');
  act(() => useGame.setState({ selection: { kind: 'unit', id: settler.id } }));
  chooseLens('Default');
  expect(chosenLens()).toBe('Default');
  act(() => useGame.setState({ selection: null }));
  expect(chosenLens()).toBe('Default');
  act(() => setOverlay('yields', false));
});

it('lens arrow keys select and focus the next radio without panning or ending the turn', () => {
  chooseLens('Default');
  const selected = document.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]')!;
  const before = { ...camera() };
  expect(key(selected, 'ArrowRight').defaultPrevented).toBe(true);
  expect(chosenLens()).toBe('Settle');
  expect(document.activeElement?.textContent).toBe('Settle');
  frame(performance.now());
  expect(camera()).toEqual(before);
  expect(useGame.getState().views![0].turn).toBe(1);
});

it('A4 draws selection without even a queued route when hovering another own unit', () => {
  const v = useGame.getState().views![0];
  const spearman = v.units.find((u) => u.owner === v.me && u.kind === 'Spearman')!;
  const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Settler')!;
  const order = { type: 'MoveUnit' as const, unit: spearman.id, to: emptyBeside(spearman, 2) };
  act(() => useGame.setState({ selection: { kind: 'unit', id: spearman.id }, orders: [[order]] }));
  const { x, y } = (window as unknown as { legatumMap: { toScreen(h: typeof settler.pos): { x: number; y: number } } }).legatumMap.toScreen(settler.pos);
  act(() => map.dispatchEvent(new PointerEvent('pointermove', { clientX: x, clientY: y, bubbles: true })));
  frame(performance.now());
  const rendered = vi.mocked(draw).mock.lastCall![1];
  expect(rendered.hoverSelect).toBe(true);
  expect(rendered.path).toBeNull();
  expect(rendered.pathUnreachable).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([order]);
});

function mouse(type: string, hex: { q: number; r: number }) {
  const point = (window as unknown as { legatumMap: { toScreen(h: typeof hex): { x: number; y: number } } }).legatumMap.toScreen(hex);
  act(() => map.dispatchEvent(new PointerEvent(type, { clientX: point.x, clientY: point.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true, cancelable: true })));
}

it('keeps a mouse drag route when an escort targets a friendly Settler tile', () => {
  capture();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  blankMap(state, 'Grassland');
  const settler = state.units.find((u) => u.owner === 0 && u.kind === 'Settler')!;
  const spearman = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  spearman.pos = neighbors(settler.pos).find((h) => tileIndex(h, state.width, state.height) >= 0)!;
  act(() => useGame.setState({ views: [client.view(0)], selection: { kind: 'unit', id: spearman.id } }));
  mouse('pointerdown', spearman.pos);
  mouse('pointermove', settler.pos);
  frame(performance.now());
  expect(vi.mocked(draw).mock.lastCall![1].path?.at(-1)?.hex).toEqual(settler.pos);
  mouse('pointerup', settler.pos);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: spearman.id, to: settler.pos }]);
});

it('keeps the settlement card route over friendly units and gives mouse-specific confirmation copy', () => {
  capture();
  const v = useGame.getState().views![0];
  const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Settler')!;
  const spearman = v.units.find((u) => u.owner === v.me && u.kind === 'Spearman')!;
  act(() => useGame.setState({ selection: { kind: 'unit', id: settler.id } }));
  const recommendations = [...document.querySelectorAll<HTMLButtonElement>('[data-settle-rank]')];
  for (const button of recommendations) {
    act(() => button.click());
    if ([...document.querySelectorAll('button')].some((b) => b.textContent === 'Preview move to this site')) break;
  }
  const preview = [...document.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Preview move to this site')!;
  expect(preview).toBeTruthy();
  act(() => preview.click());
  frame(performance.now());
  const path = vi.mocked(draw).mock.lastCall![1].path;
  expect(path?.length).toBeGreaterThan(0);
  expect(document.querySelector('.map-touch-card')?.textContent).toContain('right-click to move here');
  mouse('pointermove', spearman.pos);
  frame(performance.now());
  expect(vi.mocked(draw).mock.lastCall![1].path).toEqual(path);
});

it('fetches a breakdown only for an inspected site, caches it across hover movement, and keeps hover compact', () => {
  vi.useFakeTimers();
  const { view: v, settler } = settlerAtLegalSite();
  const site = { ...settlementSite({ ...v }, settler, settler.pos, [])!, score: 100, breakdown: [{ label: 'Food', value: 120 }, { label: 'Travel', value: -20 }, { label: 'No effect', value: 0 }] };
  const detail = vi.spyOn(Game, 'settlement_site').mockReturnValue(JSON.stringify(site));
  act(() => useGame.setState({ selection: { kind: 'unit', id: settler.id } }));
  expect(detail).not.toHaveBeenCalled();
  mouse('pointermove', settler.pos);
  act(() => vi.advanceTimersByTime(700));
  expect(detail).toHaveBeenCalledTimes(1);
  expect(document.querySelector('.settlement-card')?.textContent).toContain('Food');
  expect(document.querySelector('.settlement-card')?.textContent).not.toContain('No effect');
  // The hover leads with the absolute band and its number, and never the full calculation.
  expect(document.querySelector('.settlement-card')?.textContent).toMatch(/^(Poor|Fair|Good|Great|Exceptional) spot for a city: /);
  expect(document.querySelector('.settlement-math')).toBeNull();
  mouse('pointermove', settler.pos);
  expect(detail).toHaveBeenCalledTimes(1);
});

it('Settle tints exactly the tiles a city could be founded on, and a tile it leaves plain says why', () => {
  vi.useFakeTimers();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  const settler = state.units.find((u) => u.owner === 0 && u.kind === 'Settler')!;
  // Foreign land, a wonder and the sea next to the Settler, all explored.
  const foreign = neighbors(neighbors(settler.pos)[0]).find((h) => !hexEq(h, settler.pos) && tileIndex(h, state.width, state.height) >= 0)!;
  const fi = tileIndex(foreign, state.width, state.height);
  state.owner[fi] = 1; state.terrain[fi] = 'Grassland';
  act(() => useGame.setState({ views: [client.view(0)], selection: { kind: 'unit', id: settler.id } }));
  const view = useGame.getState().views![0];
  frame(performance.now());
  const tiles = vi.mocked(draw).mock.lastCall![1].lensTiles!;
  const legal = view.tiles.map((_, i) => i).filter((i) => knownLegalSite(view, hexAt(i, view.width)));
  expect(legal.length).toBeGreaterThan(20);
  expect(tiles.filter((t) => t.band).map((t) => t.index).sort((a, b) => a - b)).toEqual(legal);
  expect(tiles.some((t) => t.index === tileIndex(foreign, view.width, view.height))).toBe(false);
  // Hovering the plain foreign tile says why, in the tile card.
  mouse('pointermove', foreign);
  act(() => vi.advanceTimersByTime(700));
  expect(document.querySelector('[data-testid="tile-note"]')?.textContent).toMatch(/^Cannot settle here: Foreign territory \(/);
});

it.each(['mouse', 'touch'] as const)('inspects an occupied scored tile by %s without changing selection or issuing orders', (pointer) => {
  capture();
  const { settler } = settlerAtLegalSite();
  act(() => useGame.setState({ selection: { kind: 'unit', id: settler.id } }));
  if (pointer === 'touch') tap(settler.pos);
  else { mouse('pointerdown', settler.pos); mouse('pointerup', settler.pos); }
  const card = document.querySelector('.map-touch-card')!;
  expect(card.querySelector('[data-settle-band]')?.textContent).toMatch(/^(?:Poor|Fair|Good|Great|Exceptional) spot for a city: /);
  expect(card.querySelector('.settlement-reasons li')?.textContent).toMatch(/^Nearby land: /);
  expect(card.querySelector('.settlement-route')?.textContent).toMatch(/turn|settle here now/i);
  const breakdown = card.querySelector<HTMLDetailsElement>('.settlement-breakdown')!;
  // The arithmetic is behind a Details toggle, closed for mouse and touch alike.
  expect(breakdown.open).toBe(false);
  expect(breakdown.querySelector('summary')?.textContent).toBe('Details');
  act(() => breakdown.querySelector('summary')!.click());
  expect(breakdown.open).toBe(true);
  expect(breakdown.textContent).toContain('Site quality:');
  expect(breakdown.textContent).toContain('fixed scale');
  expect(breakdown.querySelector('[aria-label="Site quality calculation"]')).not.toBeNull();
  expect(breakdown.querySelector('[aria-label="Suitability calculation"]')).not.toBeNull();
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: settler.id });
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('a ranged click on an enemy fires even when the Settle lens marks that tile as a site', () => {
  capture();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  blankMap(state, 'Grassland');
  const settler = state.units.find((u) => u.owner === 0 && u.kind === 'Settler')!;
  const archer = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const defender = state.units.find((u) => u.owner === 2 && u.kind === 'Spearman')!;
  state.units = [settler, archer, defender];
  Object.assign(archer, { kind: 'Archer', pos: { q: 12, r: 10 } }); defender.pos = { q: 13, r: 10 };
  settler.pos = { q: 10, r: 10 };
  for (const r of state.diplomacy?.relations ?? []) r.state = 'War';
  // The enemy stands on a tile the Settle lens scores as a site (as on neutral land it can).
  (client as unknown as { settlementSites: () => { pos: typeof defender.pos; score: number; rank: number }[] })
    .settlementSites = () => [{ pos: defender.pos, score: 30, rank: 1 }];
  act(() => useGame.setState({ views: [client.view(0)], selection: { kind: 'unit', id: archer.id } }));
  chooseLens('Settle');
  act(() => useGame.setState({ mode: 'ranged' }));
  mouse('pointerdown', defender.pos);
  mouse('pointerup', defender.pos);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RangedAttack', unit: archer.id, target: defender.pos }]);
  expect(useGame.getState().errors[0]).toEqual([]);
});

it('a ranged click on a unit of a team at Peace asks to declare War instead of queueing an order that fails', () => {
  capture();
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  blankMap(state, 'Grassland');
  const archer = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const defender = state.units.find((u) => u.owner === 2 && u.kind === 'Spearman')!;
  state.units = [archer, defender];
  Object.assign(archer, { kind: 'Archer', pos: { q: 12, r: 10 } }); defender.pos = { q: 13, r: 10 };
  act(() => useGame.setState({ views: [client.view(0)], selection: { kind: 'unit', id: archer.id }, mode: 'ranged' }));
  mouse('pointerdown', defender.pos);
  mouse('pointerup', defender.pos);
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().warPrompt).toMatchObject({ unit: archer.id, target: defender.pos, ranged: true });
});


it('the unit card movement picker accepts a left-click through the existing validated move command', () => {
  const v = useGame.getState().views![0];
  const spearman = v.units.find((u) => u.owner === v.me && u.kind === 'Spearman')!;
  const destination = emptyBeside(spearman, 2);
  act(() => useGame.setState({ selection: { kind: 'unit', id: spearman.id }, mode: 'move' }));
  mouse('pointermove', destination);
  mouse('pointerdown', destination);
  mouse('pointerup', destination);
  expect(useGame.getState().orders[0]).toContainEqual(expect.objectContaining({ unit: spearman.id, to: destination }));
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(useGame.getState().mode).toBe('normal');
});

it('draws one full unclipped settle frame when a unit glide finishes before resuming pulseOnly clipping', () => {
  const v = useGame.getState().views![0];
  const unit = v.units.find((u) => u.owner === v.me)!;
  const ctx = map.getContext('2d')!;
  const clipSpy = vi.spyOn(ctx, 'clip');
  const drawMock = vi.mocked(draw);
  drawMock.mockReturnValue({ pending: false, labelRects: [], ambient: [], ring: { x: 200, y: 200, r: 40 } } as never);
  const start = performance.now() + 1000;
  act(() => useGame.setState({
    selection: { kind: 'unit', id: unit.id },
    anim: { paths: new Map([[unit.id, [unit.pos, { q: unit.pos.q + 1, r: unit.pos.r }]]]), start, duration: 200 },
  }));
  // Mid-glide: full unclipped frame with unitPos populated (movement reach is suppressed).
  clipSpy.mockClear();
  drawMock.mockClear();
  frame(start + 100);
  expect(drawMock).toHaveBeenCalledTimes(1);
  expect(drawMock.mock.calls[0][1].unitPos.size).toBe(1);
  expect(clipSpy).not.toHaveBeenCalled();

  // First frame after glide ends: must draw one full unclipped settle frame with unitPos empty
  // so movement reach paints across the entire map instead of clipping to a pulseOnly rectangle.
  clipSpy.mockClear();
  drawMock.mockClear();
  frame(start + 300);
  expect(drawMock).toHaveBeenCalledTimes(1);
  expect(drawMock.mock.calls[0][1].unitPos.size).toBe(0);
  expect(clipSpy).not.toHaveBeenCalled();

  // Subsequent pulse frame after settling: resumes clipped pulseOnly rendering normally.
  clipSpy.mockClear();
  drawMock.mockClear();
  frame(start + 350);
  expect(drawMock).toHaveBeenCalledTimes(1);
  expect(clipSpy).toHaveBeenCalledTimes(1);
});

it('fades the compass while city banners leave it no clear place', () => {
  const compass = document.querySelector('.map-compass')!, drawn = { pending: false, labelRects: [], ambient: [], idle: false, spriteIdle: false };
  const start = performance.now() + 2500;
  vi.mocked(draw).mockReturnValue({ ...drawn, bannerRects: [{ x: 0, y: 0, w: 4000, h: 4000 }] } as never);
  act(() => useGame.setState({ selection: null }));
  frame(start);
  expect(compass.classList).toContain('covered');
  vi.mocked(draw).mockReturnValue({ ...drawn, bannerRects: [] } as never);
  act(() => useGame.setState({ selection: { kind: 'unit', id: 1 } }));
  frame(start + 100);
  expect(compass.classList).not.toContain('covered');
});

it('keeps an empty settled viewport asleep instead of scheduling periodic sprite idle paints', () => {
  const drawMock = vi.mocked(draw);
  drawMock.mockReturnValue({ pending: false, labelRects: [], bannerRects: [], ambient: [], idle: false, spriteIdle: false } as never);
  const start = performance.now() + 2000;
  // Trigger one dirty paint so MapCanvas records idleInView=false and spriteIdleInView=false.
  act(() => useGame.setState({ selection: null }));
  frame(start);
  drawMock.mockClear();

  // Advancing past several idle intervals with no visible sprites, glints, hover, or selection does zero paints.
  frame(start + 250);
  frame(start + 500);
  frame(start + 750);
  expect(drawMock).not.toHaveBeenCalled();
});

it('city title banners are full pass-through: overhanging banners never capture clicks, right-clicks, or hover, while the city hex still selects the city', () => {
  const client = useGame.getState().client as FixtureClient;
  const state = client.debugState();
  blankMap(state, 'Grassland');
  state.players.forEach((player) => player.explored.fill(1));
  const cityPos = { q: 8, r: 8 };
  const behindPos = { q: 8, r: 7 };
  const mover = state.units.find((u) => u.owner === 0 && u.kind === 'Spearman')!;
  const behindUnit = state.units.find((u) => u.owner === 0 && u.kind === 'Settler')!;
  state.units = [mover, behindUnit];
  mover.pos = { q: 7, r: 8 };
  behindUnit.pos = behindPos;
  const city = {
    id: 99,
    owner: 0,
    name: 'Testopolis',
    pos: cityPos,
    population: 3,
    hp: 20,
    max_hp: 20,
    strength: 10,
    visible: true,
    is_capital: true,
    original_capital: true,
    original_capital_of: 0,
    walls: false,
    walls_level: 0,
    walls_hp: 0,
    walls_max_hp: 0,
    production: null,
    production_progress: 0,
    production_cost: 0,
    food: 0,
    food_needed: 10,
    tiles: [cityPos],
    worked: [cityPos],
    buildings: [],
    yields: { food: 2, prod: 2, gold: 2, science: 2 },
  };
  const view = { ...client.view(0), cities: [city] } as never;
  const toScreen = (h: { q: number; r: number }) =>
    (window as unknown as { legatumMap: { toScreen(hex: { q: number; r: number }): { x: number; y: number } } }).legatumMap.toScreen(h);
  const t0 = performance.now();
  act(() => useGame.setState({ views: [view], selection: { kind: 'unit', id: mover.id }, focus: { hex: cityPos, seq: 99 } }));
  frame(t0);
  frame(t0 + 500);

  // Mock a city banner whose rect/parts directly overhang `behindPos`.
  const behindPt = toScreen(behindPos);
  const overhangBox = { x: behindPt.x - 50, y: behindPt.y - 16, w: 100, h: 32 };
  vi.mocked(draw).mockReturnValue({
    pending: false,
    labelRects: [],
    bannerRects: [overhangBox],
    bannerHits: [{ city, rect: overhangBox, cover: overhangBox, parts: [overhangBox], far: false }],
    liftedHits: [],
    ambient: [],
  } as never);
  frame(t0 + 550);

  // 1. Hovering over the overhanging banner targets `behindPos` and never shows a banner tooltip.
  act(() => map.dispatchEvent(new PointerEvent('pointermove', { clientX: behindPt.x, clientY: behindPt.y, pointerType: 'mouse', bubbles: true })));
  expect(document.querySelector('[data-testid="banner-tooltip"]')).toBeNull();
  frame(t0 + 600);
  expect(vi.mocked(draw).mock.lastCall![1].hover).toEqual(behindPos);

  // 2. Right-clicking on the overhanging banner issues a move order to `behindPos`, NOT `cityPos`.
  act(() => map.dispatchEvent(new MouseEvent('contextmenu', { clientX: behindPt.x, clientY: behindPt.y, bubbles: true, cancelable: true })));
  expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: mover.id, to: behindPos }]);

  // 3. Left-clicking on the overhanging banner selects `behindUnit`, NOT the city.
  capture();
  act(() => map.dispatchEvent(new PointerEvent('pointerdown', { clientX: behindPt.x, clientY: behindPt.y, button: 0, pointerId: 1, pointerType: 'mouse', bubbles: true })));
  act(() => map.dispatchEvent(new PointerEvent('pointerup', { clientX: behindPt.x, clientY: behindPt.y, button: 0, pointerId: 1, pointerType: 'mouse', bubbles: true })));
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: behindUnit.id });

  // 4. Left-clicking the city's own hex still selects the city cleanly.
  act(() => useGame.setState({ selection: null }));
  const cityPt = toScreen(cityPos);
  act(() => map.dispatchEvent(new PointerEvent('pointerdown', { clientX: cityPt.x, clientY: cityPt.y, button: 0, pointerId: 2, pointerType: 'mouse', bubbles: true })));
  act(() => map.dispatchEvent(new PointerEvent('pointerup', { clientX: cityPt.x, clientY: cityPt.y, button: 0, pointerId: 2, pointerType: 'mouse', bubbles: true })));
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
});

it('pixel-mode trackpad two-finger wheel zoom updates camera synchronously without rAF starvation (#1322)', () => {
  const before = camera().zoom;
  const deltaY = -40;
  act(() => map.dispatchEvent(new WheelEvent('wheel', { clientX: 500, clientY: 300, deltaY, deltaMode: 0, ctrlKey: false, bubbles: true, cancelable: true })));
  const afterFirst = camera().zoom;
  expect(afterFirst).toBeCloseTo(before * Math.exp(-deltaY * 0.0018), 5);
  act(() => map.dispatchEvent(new WheelEvent('wheel', { clientX: 500, clientY: 300, deltaY, deltaMode: 0, ctrlKey: false, bubbles: true, cancelable: true })));
  expect(camera().zoom).toBeCloseTo(afterFirst * Math.exp(-deltaY * 0.0018), 5);
});



/** Long enough for the 3D table to end its zoom. */
const settle = () => frame(performance.now() + 1000);

function zoomIn(deltaMode = 0) {
  // happy-dom's WheelEvent does not pass client coordinates to MouseEvent.
  const event = new WheelEvent('wheel', {deltaY:-2000, deltaMode, bubbles:true, cancelable:true});
  Object.defineProperties(event, {clientX:{value:400}, clientY:{value:300}});
  act(() => map.dispatchEvent(event));
}

it.each(['toggle','device loss','fallback'] as const)('keeps the last visible inspection centre through %s', async reason => {
  const gpu = {board: gpuBoard(), draw:vi.fn().mockReturnValueOnce(false).mockReturnValue(true),complete:vi.fn(() => true),dispose:vi.fn()};
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  const before = useGame.getState();
  zoomIn();
  expect(camera().zoom).toBe(2.4);
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  frame(performance.now());
  zoomIn();
  expect(camera().zoom).toBe(2.4);
  frame(performance.now());
  expect(map.dataset.mapMode).toBe('3d');
  zoomIn();
  settle();
  expect(camera().zoom).toBe(4.8);
  expect(Number.isFinite(camera().x) && Number.isFinite(camera().y)).toBe(true);
  expect(map.hasAttribute('data-inspection')).toBe(true);
  const {table: _, ...shown} = camera();
  gpu.draw.mockReturnValueOnce('defer');
  camera().x += 30;
  zoomIn();
  frame(performance.now());
  if (reason === 'device loss') act(() => open.mock.calls[0][1]('lost'));
  else if (reason === 'toggle') mapMode('2d');
  else gpu.draw.mockReturnValueOnce(false);
  frame(performance.now());
  expect(map.dataset.mapMode).toBe('2d');
  expect(map.hasAttribute('data-inspection')).toBe(false);
  expect(camera()).toEqual({...shown,zoom:2.4});
  expect(vi.mocked(draw).mock.lastCall![1].cam.zoom).toBe(2.4);
  expect(useGame.getState().selection).toEqual(before.selection);
  expect(useGame.getState().orders).toEqual(before.orders);
  expect(useGame.getState().client).toBe(before.client);
});

it('picks on the presented deep frame and cancels an inspection wheel ease on exit', async () => {
  capture();
  const gpu = {board: gpuBoard(), draw:vi.fn().mockReturnValue(true),complete:vi.fn(() => true),dispose:vi.fn()};
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  const unit = useGame.getState().views![0].units[0];
  act(() => useGame.getState().select(null));
  Object.assign(camera(),hexToPixel(unit.pos,HEX_SIZE));
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  frame(performance.now());
  zoomIn();
  settle();
  expect(camera().zoom).toBe(4.8);
  mouse('pointerdown',unit.pos);
  mouse('pointerup',unit.pos);
  expect(useGame.getState().selection).toEqual({kind:'unit',id:unit.id});
  zoomIn(1);
  mapMode('2d');
  frame(performance.now()+200);
  expect(camera().zoom).toBe(2.4);
  expect(useGame.getState().orders).toEqual([[]]);
});


it('keeps the saved turn intact and never retargets an unfinished press across a zoom reset', async () => {
  capture();
  const gpu = {board: gpuBoard(), draw:vi.fn().mockReturnValue(true),complete:vi.fn(() => true),dispose:vi.fn()};
  const open = vi.mocked(createMapSurface).mockResolvedValueOnce(gpu);
  const {client,views} = useGame.getState();
  const unit = views![0].units[0];
  const original = Game.load(client!.save());
  act(() => useGame.getState().select(null));
  Object.assign(camera(),hexToPixel(unit.pos,HEX_SIZE));
  mapMode('3d');
  await vi.waitFor(() => expect(open).toHaveBeenCalledOnce());
  frame(performance.now());
  zoomIn();
  settle();
  const saved = Game.load(client!.save());
  try {
    expect(camera().zoom).toBe(4.8);
    mouse('pointerdown',unit.pos);
    mapMode('2d');
    frame(performance.now());
    mouse('pointerup',unit.pos);
    expect(camera().zoom).toBe(2.4);
    expect(useGame.getState().selection).toBeNull();
    expect(saved.hash()).toBe(original.hash());
    expect(saved.view(0)).toBe(original.view(0));
  } finally {
    saved.free();
    original.free();
  }
});

describe('MapCanvas camera driver & gesture hardening (#3254)', () => {
  it('cancels a pending 420ms selection nudge on immediate centerOnWorld snap or keyboard pan', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] }); capture();
    const { city } = selectSpearmanByCity();
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('.map-canvas, .map-wrap, .game')) return new DOMRect(0, 0, 1000, 600);
      if (this.matches('.report')) return new DOMRect(0, 0, 540, 600);
      return new DOMRect();
    });
    act(() => useGame.setState({ selection: null, focus: { hex: city.pos, seq: 1 } }));
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas, { key: 'nudge-snap' }), createElement('div', { className: 'report' }))));
    map = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
    capture();
    frame(performance.now());
    const start = { ...camera() };

    // Selecting the covered city arms the 420ms selection nudge timer.
    act(() => useGame.getState().select({ kind: 'city', id: city.id }));
    // An immediate (non-smooth) minimap snap before 420ms must cancel the pending 420ms nudge.
    const target = { x: start.x + 12, y: start.y };
    act(() => centerOnWorld(target.x, target.y, false));
    act(() => vi.advanceTimersByTime(500));
    frame(performance.now() + 400);
    expect(camera().x).toBeCloseTo(target.x);
    expect(camera().y).toBeCloseTo(target.y);

    // Same for keyboard panning starting before 420ms elapses.
    act(() => useGame.getState().select(null));
    act(() => useGame.getState().select({ kind: 'city', id: city.id }));
    key(map, 'ArrowRight');
    frame(performance.now() + 50);
    const panned = { ...camera() };
    act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: 'ArrowRight', bubbles: true })); });
    act(() => vi.advanceTimersByTime(500));
    frame(performance.now() + 400);
    expect(camera()).toEqual(panned);
  });

  it('keyboard panning cancels a running glide and a new glide cancels held keyboard panning', () => {
    const start = { ...camera() };
    act(() => centerOnWorld(start.x + 300, start.y, true));
    frame(performance.now() + 50);
    const afterGlideStep = camera().x;
    expect(afterGlideStep).toBeGreaterThan(start.x);

    // Pressing ArrowLeft immediately cancels the rightward glide and pans left instead.
    key(map, 'ArrowLeft');
    frame(performance.now() + 60);
    const afterKeyLeft = camera().x;
    expect(afterKeyLeft).toBeLessThan(afterGlideStep);

    // A new centerOnWorld snap cancels the held keyboard pan so later frames stay put.
    act(() => centerOnWorld(start.x, start.y, false));
    frame(performance.now() + 80);
    expect(camera().x).toBeCloseTo(start.x);
    frame(performance.now() + 120);
    expect(camera().x).toBeCloseTo(start.x);
  });

  it('clears dragTarget when a mouse path drag is interrupted by a second pointer or turn/busy change', () => {
    capture();
    const view = useGame.getState().views![0];
    const unit = view.units[0];
    const dest = neighbors(unit.pos).find((h) => {
      const i = tileIndex(h, view.width, view.height);
      return i >= 0 && view.tiles[i].terrain !== 'Ocean' && view.tiles[i].terrain !== 'Mountains';
    })!;
    Object.assign(camera(), hexToPixel(unit.pos, HEX_SIZE));
    frame(performance.now());
    const toPt = (h: typeof unit.pos) => (window as unknown as { legatumMap: { toScreen(x: typeof unit.pos): { x: number; y: number } } }).legatumMap.toScreen(h);
    const fromPt = toPt(unit.pos);
    const destPt = toPt(dest);

    // Start a mouse path drag from the selected unit to `dest`.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: fromPt.x, clientY: fromPt.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointermove', { clientX: destPt.x, clientY: destPt.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true }));
    });
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).not.toBeNull();

    // A second pointer enters pinch (leaving 'path' phase) -> dragTarget must clear immediately.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: destPt.x + 80, clientY: destPt.y, pointerId: 2, pointerType: 'touch', button: 0, bubbles: true }));
    });
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).toBeNull();

    // Clean up contacts and test busy change clearing an active dragTarget.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointercancel', { pointerId: 1, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointercancel', { pointerId: 2, bubbles: true }));
    });
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: fromPt.x, clientY: fromPt.y, pointerId: 3, pointerType: 'mouse', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointermove', { clientX: destPt.x, clientY: destPt.y, pointerId: 3, pointerType: 'mouse', button: 0, bubbles: true }));
    });
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).not.toBeNull();
    act(() => useGame.setState({ busy: 'resolving' }));
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).toBeNull();
  });

  it('invalidates a displaced mouse path drag on arrow-key takeover so releasing issues no stale order', () => {
    capture();
    const client = useGame.getState().client as FixtureClient;
    blankMap(client.debugState(), 'Grassland');
    const view = client.view(0);
    const unit = view.units.find((u) => u.owner === view.me)!;
    const dest = neighbors(unit.pos).find((h) => tileIndex(h, view.width, view.height) >= 0)!;
    act(() => useGame.setState({ views: [view], selection: { kind: 'unit', id: unit.id }, orders: [[]] }));
    Object.assign(camera(), hexToPixel(unit.pos, HEX_SIZE));
    frame(performance.now());
    const toPt = (h: typeof unit.pos) => (window as unknown as { legatumMap: { toScreen(x: typeof unit.pos): { x: number; y: number } } }).legatumMap.toScreen(h);
    const fromPt = toPt(unit.pos);
    const destPt = toPt(dest);

    // Start a mouse path drag from the unit to `dest`.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: fromPt.x, clientY: fromPt.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointermove', { clientX: destPt.x, clientY: destPt.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true }));
    });
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).not.toBeNull();

    // Pressing ArrowRight takes over camera ownership, cancels the path drag, and pans the map.
    const camBeforeKey = { ...camera() };
    key(map, 'ArrowRight');
    frame(performance.now() + 16);
    const camAfterKey = { ...camera() };
    expect(camAfterKey.x).toBeGreaterThan(camBeforeKey.x);
    expect(vi.mocked(draw).mock.lastCall![1].path).toBeNull();

    // Moving and releasing the displaced pointer over the moving map must not issue a move or jump the camera.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointermove', { clientX: destPt.x + 20, clientY: destPt.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: destPt.x + 20, clientY: destPt.y, pointerId: 1, pointerType: 'mouse', button: 0, bubbles: true }));
    });
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(camera()).toEqual(camAfterKey);
    act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: 'ArrowRight', bubbles: true })); });
  });

  it('invalidates an active pinch and hold timer on camera snap so stale fingers never overwrite the camera', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] }); capture();
    const start = { ...camera() };

    // Begin a two-finger pinch gesture.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: 200, clientY: 200, pointerId: 1, pointerType: 'touch', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: 300, clientY: 200, pointerId: 2, pointerType: 'touch', button: 0, bubbles: true }));
    });
    // Snap the camera elsewhere while both fingers remain down.
    const snapped = { x: start.x + 600, y: start.y + 400 };
    act(() => centerOnWorld(snapped.x, snapped.y, false));
    expect(camera()).toMatchObject(snapped);

    // Moving and releasing the displaced pinch fingers must NOT restore the pre-snap camera or zoom.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointermove', { clientX: 360, clientY: 200, pointerId: 2, pointerType: 'touch', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: 360, clientY: 200, pointerId: 2, pointerType: 'touch', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: 200, clientY: 200, pointerId: 1, pointerType: 'touch', button: 0, bubbles: true }));
    });
    expect(camera()).toMatchObject({ x: snapped.x, y: snapped.y, zoom: start.zoom });

    // Single-finger touch hold timer must also be cancelled when a snap takes over.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: 250, clientY: 250, pointerId: 3, pointerType: 'touch', button: 0, bubbles: true }));
    });
    act(() => centerOnWorld(snapped.x + 50, snapped.y + 50, false));
    act(() => vi.advanceTimersByTime(700));
    expect(document.querySelector('[aria-label="Tile actions"]')).toBeNull();
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: 250, clientY: 250, pointerId: 3, pointerType: 'touch', button: 0, bubbles: true }));
    });
  });

  it('guards the celebration measurement frame against a newer camera snap', async () => {
    capture();
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('.map-canvas, .map-wrap, .game')) return new DOMRect(0, 0, 1440, 900);
      if (this.matches('.moment-lane')) return new DOMRect(384, 72, 704, 414);
      return new DOMRect();
    });
    await act(async () => {
      await celebrationFixture('legendary');
      root.render(createElement(CelebrationProvider, null, createElement('div', { className: 'game' },
        createElement(MapCanvas, { key: 'snap-before-celebration' }), createElement(MomentLane))));
    });
    const snappedCelebration = { x: camera().x + 30, y: camera().y + 30 };
    act(() => centerOnWorld(snappedCelebration.x, snappedCelebration.y, false));
    frame(performance.now());
    frame(performance.now() + 400);
    expect(camera()).toMatchObject(snappedCelebration);
  });

  it('ignores auto-repeat keydown after a snap clears held keys until a fresh press', () => {
    const start = { ...camera() };
    key(map, 'ArrowRight');
    frame(performance.now() + 16);
    expect(camera().x).toBeGreaterThan(start.x);

    // Snap cancels keyboard panning and clears held keys.
    const snapped = { x: start.x - 200, y: start.y };
    act(() => centerOnWorld(snapped.x, snapped.y, false));
    expect(camera()).toMatchObject(snapped);

    // OS auto-repeat from the still-held ArrowRight must NOT reclaim the camera.
    act(() => {
      map.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', repeat: true, bubbles: true, cancelable: true }));
    });
    frame(performance.now() + 32);
    frame(performance.now() + 64);
    expect(camera()).toMatchObject(snapped);

    // A fresh non-repeat press works again.
    key(map, 'ArrowRight');
    frame(performance.now() + 96);
    expect(camera().x).toBeGreaterThan(snapped.x);
    act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: 'ArrowRight', bubbles: true })); });
  });

  /** A fight 15 tiles east of `home`, so followQueue glides the camera there. */
  function farFight(view: import('../types').PlayerView, home: import('../types').Hex) {
    const fightHex = { q: Math.min(view.width - 1, home.q + 15), r: home.r };
    const attackerHex = { q: Math.max(0, fightHex.q - 1), r: fightHex.r };
    const unitA = { ...view.units[0], id: 901, owner: 0, pos: fightHex, hp: 100 };
    const unitB = { ...view.units[0], id: 902, owner: 2, pos: attackerHex, hp: 100 };
    const beforeView = { ...view, units: [...view.units, unitA, unitB] };
    const afterView = { ...view, units: [...view.units, unitB] };
    const fightEvents = [
      { type: 'Battle', attacker: 902, attacker_owner: 2, defender: { kind: 'Unit', unit: 901, owner: 0, unit_kind: 'Spearman' }, at: fightHex, attacker_at: attackerHex,
        damage_to_attacker: 0, damage_to_defender: 100, attacker_hp_after: 100, defender_hp_after: 0, ranged: false, meeting: false },
      { type: 'UnitDestroyed', unit: 901, owner: 0, unit_kind: 'Spearman', at: fightHex },
    ] as unknown as import('../types').Event[];
    const plan = buildCombatPlan(fightEvents, beforeView, afterView, { queue: true })!;
    return { plan, afterView };
  }

  it.each([['the advisor makes room', true], ['the player clicks the minimap', false]])('after the last fight, when %s, goes back to the selected unit: %s (#4452)', (_, back) => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] }); capture();
    const { client, city } = selectSpearmanByCity();
    const view = client.view(0), home = hexToPixel(city.pos, HEX_SIZE), { plan, afterView } = farFight(view, city.pos);
    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      return this.matches('.map-canvas, .map-wrap, .game') ? new DOMRect(0, 0, 1000, 600) : new DOMRect();
    });
    const mine = { ...view.units[0], id: 903, owner: 0, pos: city.pos, hp: 100 };
    const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    act(() => useGame.setState({ views: [{ ...afterView, units: [...afterView.units, mine] }], selection: { kind: 'unit', id: 903 }, focus: { hex: city.pos, seq: 1 }, anim }));
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas, { key: `back-${back}` }))));
    map = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
    capture();
    const run = (ms: number) => { for (let t = 0; t < ms; t += 50) { act(() => vi.advanceTimersByTime(50)); frame(performance.now()); } };
    run(plan.queue!.end + 20);
    const there = camera().x;
    expect(there).toBeGreaterThan(home.x + 300);
    act(() => back ? slideMap({ x: 500, y: 300 }, { x: 520, y: 300 }) : centerOnWorld(there + 20, camera().y, true));
    run(1500);
    if (back) expect(Math.abs(camera().x - home.x)).toBeLessThan(HEX_SIZE * 3);
    else expect(Math.abs(camera().x - there)).toBeLessThan(HEX_SIZE * 2);
  });

  it('allows selection reveal during a fight with the combat animation still mounted', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] }); capture();
    const { client, city } = selectSpearmanByCity();
    const view = client.view(0);
    const { plan, afterView } = farFight(view, city.pos);
    const beatStart = plan.queue!.beats[0].start;
    const t0 = performance.now();
    const anim = { start: t0, duration: 0, rate: 1, paths: new Map(), plan, moments: null };

    vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(function (this: HTMLElement) {
      if (this.matches('.map-canvas, .map-wrap, .game')) return new DOMRect(0, 0, 1000, 600);
      if (this.matches('.report')) return new DOMRect(0, 0, 540, 600);
      return new DOMRect();
    });
    act(() => useGame.setState({ views: [afterView], selection: null, focus: { hex: city.pos, seq: 1 }, anim }));
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas, { key: 'fight-reveal' }), createElement('div', { className: 'report' }))));
    map = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
    capture();
    // Advance fake clock to the beat start so followQueue launches its fight glide, then step mid-glide.
    act(() => vi.advanceTimersByTime(beatStart + 10));
    frame(performance.now());
    act(() => vi.advanceTimersByTime(100));
    frame(performance.now());
    // Confirm the fight glide actually moved the camera toward the fight.
    expect(camera().x).toBeGreaterThan(hexToPixel(city.pos, HEX_SIZE).x);

    // Move camera back over the covered city (still mid-fight, with anim mounted) and select the covered city.
    Object.assign(camera(), hexToPixel(city.pos, HEX_SIZE));
    const start = { ...camera() };
    act(() => useGame.getState().select({ kind: 'city', id: city.id }));
    expect(useGame.getState().anim).toBe(anim);
    // Selection immediately releases the fight glide token so the 420ms reveal fires cleanly.
    act(() => vi.advanceTimersByTime(420));
    act(() => vi.advanceTimersByTime(150));
    frame(performance.now());
    act(() => vi.advanceTimersByTime(300));
    frame(performance.now());
    expect(camera().x).toBeLessThan(start.x);
    const screenX = (hexToPixel(city.pos, HEX_SIZE).x - camera().x) * camera().zoom + 500;
    expect(screenX - BANNER.left, 'selection reveal cleared the report panel while anim stayed mounted').toBeGreaterThanOrEqual(550);

    // Also test post-landing selection: mount a fresh fight queue, let its glide finish completely (leaving
    // anim2 mounted), then select the covered city — the landed fight glide must have released its token.
    const t1 = performance.now();
    const anim2 = { start: t1, duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    act(() => useGame.setState({ views: [afterView], selection: null, focus: { hex: city.pos, seq: 1 }, anim: anim2 }));
    act(() => root.render(createElement('div', { className: 'game' }, createElement(MapCanvas, { key: 'fight-reveal-landed' }), createElement('div', { className: 'report' }))));
    map = document.querySelector<HTMLCanvasElement>('[data-game-map]')!;
    capture();
    act(() => vi.advanceTimersByTime(beatStart + 10));
    frame(performance.now()); // Launches queue glide at t = t1 + beatStart + 10.
    act(() => vi.advanceTimersByTime(100));
    frame(performance.now()); // Mid-glide.
    expect(camera().x).toBeGreaterThan(hexToPixel(city.pos, HEX_SIZE).x);
    act(() => vi.advanceTimersByTime(400));
    frame(performance.now()); // Fight glide lands (>= 380ms elapsed) while anim2 remains mounted.
    Object.assign(camera(), hexToPixel(city.pos, HEX_SIZE));
    const startAfterLand = { ...camera() };
    act(() => useGame.getState().select({ kind: 'city', id: city.id }));
    expect(useGame.getState().anim).toBe(anim2);
    act(() => vi.advanceTimersByTime(420));
    act(() => vi.advanceTimersByTime(150));
    frame(performance.now());
    act(() => vi.advanceTimersByTime(300));
    frame(performance.now());
    expect(camera().x).toBeLessThan(startAfterLand.x);
    const screenX2 = (hexToPixel(city.pos, HEX_SIZE).x - camera().x) * camera().zoom + 500;
    expect(screenX2 - BANNER.left, 'selection reveal cleared the report panel after fight glide landed').toBeGreaterThanOrEqual(550);
  });

  it('suppresses a late contextmenu after camera takeover without breaking fresh right-clicks', () => {
    capture();
    const client = useGame.getState().client as FixtureClient;
    blankMap(client.debugState(), 'Grassland');
    const view = client.view(0);
    const unit = view.units.find((u) => u.owner === view.me)!;
    const legalNeighbors = neighbors(unit.pos).filter((h) => tileIndex(h, view.width, view.height) >= 0);
    const dest1 = legalNeighbors[0];
    const dest2 = legalNeighbors[1];
    act(() => useGame.setState({ views: [view], selection: { kind: 'unit', id: unit.id }, orders: [[]] }));
    Object.assign(camera(), hexToPixel(unit.pos, HEX_SIZE));
    frame(performance.now());
    const toPt = (h: typeof unit.pos) => (window as unknown as { legatumMap: { toScreen(x: typeof unit.pos): { x: number; y: number } } }).legatumMap.toScreen(h);

    // 1. Secondary mouse press -> ArrowRight pan takeover -> pointerup + contextmenu over a legal tile issues no order.
    const startPt = toPt(unit.pos);
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: startPt.x, clientY: startPt.y, pointerId: 1, pointerType: 'mouse', button: 2, bubbles: true }));
    });
    key(map, 'ArrowRight');
    frame(performance.now() + 16);
    act(() => { window.dispatchEvent(new KeyboardEvent('keyup', { key: 'ArrowRight', bubbles: true })); });
    const dest1Pt = toPt(dest1);
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: dest1Pt.x, clientY: dest1Pt.y, pointerId: 1, pointerType: 'mouse', button: 2, bubbles: true }));
      map.dispatchEvent(new MouseEvent('contextmenu', { clientX: dest1Pt.x, clientY: dest1Pt.y, button: 2, bubbles: true, cancelable: true }));
    });
    expect(useGame.getState().orders[0]).toEqual([]);

    // 2. Fresh normal right-click (pointerup before contextmenu) still commits a move order.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: dest1Pt.x, clientY: dest1Pt.y, pointerId: 2, pointerType: 'mouse', button: 2, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: dest1Pt.x, clientY: dest1Pt.y, pointerId: 2, pointerType: 'mouse', button: 2, bubbles: true }));
      map.dispatchEvent(new MouseEvent('contextmenu', { clientX: dest1Pt.x, clientY: dest1Pt.y, button: 2, bubbles: true, cancelable: true }));
    });
    expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: dest1 }]);

    // 3. Secondary press -> camera snap takeover -> pointerup + Shift+contextmenu adds no waypoint.
    const ordersBeforeSnap = [...useGame.getState().orders[0]];
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: dest1Pt.x, clientY: dest1Pt.y, pointerId: 3, pointerType: 'mouse', button: 2, bubbles: true }));
    });
    act(() => centerOnWorld(camera().x + 12, camera().y, false));
    const dest2Pt = toPt(dest2);
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: dest2Pt.x, clientY: dest2Pt.y, pointerId: 3, pointerType: 'mouse', button: 2, bubbles: true }));
      map.dispatchEvent(new MouseEvent('contextmenu', { clientX: dest2Pt.x, clientY: dest2Pt.y, button: 2, shiftKey: true, bubbles: true, cancelable: true }));
    });
    expect(useGame.getState().orders[0]).toEqual(ordersBeforeSnap);

    // 4. Fresh right-click where contextmenu arrives BEFORE pointerup (macOS ordering) also works,
    //    even after an earlier interrupted secondary press whose contextmenu never arrived.
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: dest1Pt.x, clientY: dest1Pt.y, pointerId: 4, pointerType: 'mouse', button: 2, bubbles: true }));
    });
    act(() => centerOnWorld(camera().x - 12, camera().y, false));
    const freshDest2Pt = toPt(dest2);
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: freshDest2Pt.x, clientY: freshDest2Pt.y, pointerId: 5, pointerType: 'mouse', button: 2, bubbles: true }));
      map.dispatchEvent(new MouseEvent('contextmenu', { clientX: freshDest2Pt.x, clientY: freshDest2Pt.y, button: 2, bubbles: true, cancelable: true }));
      map.dispatchEvent(new PointerEvent('pointerup', { clientX: freshDest2Pt.x, clientY: freshDest2Pt.y, pointerId: 5, pointerType: 'mouse', button: 2, bubbles: true }));
    });
    expect(useGame.getState().orders[0]).toEqual([{ type: 'MoveUnit', unit: unit.id, to: dest2 }]);
  });

  it('ignores stale touch pointerup and pointercancel so a newer long press, touch preview, and drag target survive', () => {
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] }); capture();
    const client = useGame.getState().client as FixtureClient;
    blankMap(client.debugState(), 'Grassland');
    const view = client.view(0);
    const unit = view.units.find((u) => u.owner === view.me)!;
    const tileA = emptyBeside(unit);
    const tileB = emptyBeside(unit, 2);
    act(() => useGame.setState({ views: [view], selection: { kind: 'unit', id: unit.id }, orders: [[]] }));
    Object.assign(camera(), hexToPixel(unit.pos, HEX_SIZE));
    frame(performance.now());
    const toPt = (h: typeof unit.pos) => (window as unknown as { legatumMap: { toScreen(x: typeof unit.pos): { x: number; y: number } } }).legatumMap.toScreen(h);

    // 1. Stale touch A pointerup after snap must NOT cancel newer touch B's hold timer.
    touch('pointerdown', tileA, 1);
    act(() => centerOnWorld(camera().x + 8, camera().y, false));
    touch('pointerdown', tileB, 2);
    act(() => vi.advanceTimersByTime(200));
    touch('pointerup', tileA, 1);
    act(() => vi.advanceTimersByTime(400));
    expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
    touch('pointerup', tileB, 2);
    act(() => (document.querySelector('[aria-label="Close tile actions"]') as HTMLButtonElement).click());
    expect(document.querySelector('[aria-label="Tile actions"]')).toBeNull();

    // 2. Stale touch A pointercancel after snap must NOT cancel newer touch B's hold timer or clear active touch preview.
    touch('pointerdown', tileA, 3);
    act(() => centerOnWorld(camera().x - 8, camera().y, false));
    // Open a touch preview on tileA, then hold touch B on tileB while stale touch A cancels.
    touch('pointerdown', tileA, 9);
    touch('pointerup', tileA, 9);
    expect(document.querySelector('.confirm-order')).not.toBeNull();
    touch('pointerdown', tileB, 4);
    act(() => vi.advanceTimersByTime(200));
    touch('pointercancel', tileA, 3);
    expect(document.querySelector('.confirm-order')).not.toBeNull();
    act(() => vi.advanceTimersByTime(400));
    expect(document.querySelector('[aria-label="Tile actions"]')).not.toBeNull();
    touch('pointerup', tileB, 4);
    act(() => (document.querySelector('[aria-label="Close tile actions"]') as HTMLButtonElement).click());

    // 3. Stale touch A pointercancel after snap must NOT clear an active mouse path dragTarget.
    touch('pointerdown', tileA, 5);
    act(() => centerOnWorld(camera().x + 4, camera().y, false));
    const fromPt = toPt(unit.pos);
    const destPt = toPt(tileA);
    act(() => {
      map.dispatchEvent(new PointerEvent('pointerdown', { clientX: fromPt.x, clientY: fromPt.y, pointerId: 6, pointerType: 'mouse', button: 0, bubbles: true }));
      map.dispatchEvent(new PointerEvent('pointermove', { clientX: destPt.x, clientY: destPt.y, pointerId: 6, pointerType: 'mouse', button: 0, bubbles: true }));
    });
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).not.toBeNull();
    touch('pointercancel', tileA, 5);
    frame(performance.now());
    expect(vi.mocked(draw).mock.lastCall![1].path).not.toBeNull();
    act(() => {
      map.dispatchEvent(new PointerEvent('pointercancel', { pointerId: 6, pointerType: 'mouse', bubbles: true }));
    });
  });
});

it('keeps a city its owner\'s on the 2D map until the fight that takes it has played (#4453)', () => {
  const base = useGame.getState().views![0], at = { q: 12, r: 12 }, from = { q: 13, r: 12 };
  const town = { id: 77, owner: 0, name: 'Aarau', pos: at, population: 3, hp: 20, max_hp: 200, visible: true };
  const taker = { ...base.units[0]!, id: 902, owner: 1, pos: from, hp: 100 };
  // Its fall takes it out of sight, as in the sweep: no flip is planned for it, and only the board holds it back.
  const tiles = base.tiles.map((t, i) => i === tileIndex(at, base.width, base.height) ? { ...t, explored: true, visible: false } : t);
  const before = { ...base, cities: [town], units: [taker] } as unknown as PlayerView;
  const after = { ...base, tiles, cities: [{ ...town, owner: 1, hp: 0, visible: false }], units: [{ ...taker, pos: at }] } as unknown as PlayerView;
  const events = [
    { type: 'Battle', attacker: 902, attacker_owner: 1, defender: { kind: 'City', city: 77, owner: 0 }, at, attacker_at: from,
      damage_to_attacker: 0, damage_to_defender: 20, attacker_hp_after: 100, defender_hp_after: 0, ranged: false, meeting: false },
    { type: 'UnitMoved', unit: 902, owner: 1, from, to: at },
    { type: 'CityCaptured', city: 77, from: 0, to: 1 },
  ] as unknown as Event[];
  const plan = buildCombatPlan(events, before, after, { queue: true })!, falls = captureTime(plan, at)!;
  expect(falls).toBeGreaterThan(plan.queue!.beats[0]!.start);
  const start = performance.now(), board = playedBoard(events, before, after, plan.queue!.start, plan, null)!;
  act(() => useGame.setState({ views: [after], anim: { start, duration: 0, rate: 1, paths: new Map(), plan, moments: null, board } }));
  const owner = (t: number) => { frame(start + t); return vi.mocked(draw).mock.lastCall![1].view.cities[0]!.owner; };
  expect(vi.mocked(draw).mock.lastCall![1].cam.table).toBeUndefined();
  expect([owner(1), owner(falls - 1), owner(board.total + 1)]).toEqual([0, 0, 1]);
  // The game itself has the new state throughout.
  expect(useGame.getState().views![0]!.cities[0]!.owner).toBe(1);
});

describe('two cities lost far apart in one turn (#4453)', () => {
  /** The second one falls in the last fight, and its fall takes it and its land out of sight. */
  const lost = (withMoments: boolean) => {
    const base = useGame.getState().views![0]!;
    const sites = [{ q: 12, r: 12 }, { q: 4, r: 24 }], index = (h: Hex) => tileIndex(h, base.width, base.height);
    const land = sites.map((h) => [h, ...neighbors(h)].map(index));
    const tiles = (owner: number, sight: boolean) => base.tiles.map((t, i) => {
      const k = land.findIndex((l) => l.includes(i));
      // The last hex of each is given up as its city falls, and goes to nobody.
      return { ...t, explored: true, visible: sight || k !== 1, owner: k < 0 || owner && i === land[k]!.at(-1) ? null : owner };
    });
    const cities = (owner: number, sight: boolean) => sites.map((pos, i) => ({ id: 77 + i, owner, name: `Lost ${i}`, pos, population: 3, hp: owner ? 0 : 20, max_hp: 200, visible: sight || i === 0 }));
    const takers = (inside: boolean) => sites.map((h, i) => ({ ...base.units[0]!, id: 902 + i, owner: 1, pos: inside ? h : { q: h.q + 1, r: h.r }, hp: 100 }));
    const mine = { ...base.units[0]!, id: 950, owner: base.me, pos: { q: 13, r: 14 } };
    const before = { ...base, tiles: tiles(0, true), cities: cities(0, true), units: [...takers(false), mine] } as unknown as PlayerView;
    const after = { ...base, tiles: tiles(1, false), cities: cities(1, false), units: [...takers(true), mine] } as unknown as PlayerView;
    const events = sites.flatMap((at, i) => [
      { type: 'Battle', attacker: 902 + i, attacker_owner: 1, defender: { kind: 'City', city: 77 + i, owner: 0 }, at, attacker_at: { q: at.q + 1, r: at.r },
        damage_to_attacker: 0, damage_to_defender: 20, attacker_hp_after: 100, defender_hp_after: 0, ranged: false, meeting: false },
      { type: 'UnitMoved', unit: 902 + i, owner: 1, from: { q: at.q + 1, r: at.r }, to: at },
      { type: 'CityCaptured', city: 77 + i, from: 0, to: 1 },
      { type: 'TileReleased', city: 77 + i, owner: 1, tile: neighbors(at).at(-1) },
    ]) as unknown as Event[];
    const plan = buildCombatPlan(events, before, after, { queue: true })!, falls = sites.map((h) => captureTime(plan, h)!), begins = plan.queue!.start;
    const moments = withMoments ? buildMomentPlan(events, before, after, begins, (h) => captureTime(plan, h)) : null;
    const start = performance.now(), board = playedBoard(events, before, after, begins, plan, moments)!;
    act(() => useGame.setState({ views: [after], anim: { start, duration: 0, rate: 1, paths: new Map(), plan, moments, board } }));
    const input = (t: number) => { frame(start + t); return vi.mocked(draw).mock.lastCall![1]; };
    /** Who the real terrain says holds each lost hex, given what the map hands the renderer. */
    const terrain = new TableLand(after, MAP_STYLES.atlas);
    const painted = (t: number) => {
      const { view, moments: m } = input(t);
      terrain.update(view);
      terrain.setHold(m?.hold ?? null);
      return land.map((l) => [...new Set(l.map((i) => (terrain as unknown as { ownerOf(i: number): number | null }).ownerOf(i)))]);
    };
    return { after, falls, begins, board, input, painted };
  };

  it.each([['a player', true], ['an observer', false]])('paints the second one\'s land its owner\'s until it falls, for %s', (_, withMoments) => {
    const { falls, begins, painted } = lost(withMoments);
    // Late enough for the old clock (800 ms into the queue) to have given it away.
    expect(falls[1]).toBeGreaterThan(Math.max(falls[0]!, begins + 800) + 1000);
    expect(painted(falls[0]! - 1)).toEqual([[0], [0]]);
    expect(painted(falls[1]! - 1)).toEqual([[1, null], [0]]);
    expect(painted(falls[1]! + 5000)).toEqual([[1, null], [1, null]]);
  });

  it('keeps the board in step with the fights when orders change meanwhile, and ends it on another turn', () => {
    const { after, falls, input } = lost(true), t = falls[0]! - 1;
    const owners = () => input(t).view.cities.map((c) => c.owner);
    expect(owners()).toEqual([0, 0]);
    act(() => useGame.setState({ orders: [[{ type: 'RenameUnit', unit: 950, name: 'Old Guard' }]] }));
    expect(owners()).toEqual([0, 0]);
    expect(input(t).view.units.find((u) => u.id === 950)!.name).toBe('Old Guard');
    // The same view until something changes, so the terrain isn't compared on every frame.
    expect(input(t).view).toBe(input(t).view);
    // Online, a teammate's diplomacy sends the same turn again.
    act(() => useGame.setState({ views: [{ ...after }] }));
    expect(owners()).toEqual([0, 0]);
    for (const other of [{ turn: after.turn + 1 }, { me: 1 }, { observer: true }]) {
      act(() => useGame.setState({ views: [{ ...after, ...other }] }));
      expect(owners()).toEqual([1, 1]);
    }
  });
});

it('removes the lethal city fire cue when the declaration is refused (#5194)', () => {
  const { client, spear, team, defender } = warSetup('Peace');
  spear.hp = 1;
  keepAliveCity(client.debugState(), defender.owner, defender.pos).buildings.push('Walls');
  act(() => useGame.setState({ views: [client.view(0)], orders: [[{ type: 'DeclareWar', against: team, breach: false }]], errors: [[]] }));
  frame(100);
  expect(vi.mocked(draw).mock.calls.at(-1)?.[1].doomedUnits?.has(spear.id)).toBe(true);
  act(() => useGame.setState({ errors: [[{ index: 0, message: 'Not enough Gold.' }]] }));
  frame(200);
  expect(vi.mocked(draw).mock.calls.at(-1)?.[1].doomedUnits?.has(spear.id)).toBe(false);
});
