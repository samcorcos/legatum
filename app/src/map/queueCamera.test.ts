// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { buildCombatPlan, world } from './combatFx';
import { createCameraDriver } from './camera';
import { useWholeMap, wholeMapShown } from './wholeMap';
import { followQueue, type QueueCameraHost } from './queueCamera';
import * as tip from '../ui/Tip';
import { visibleTilePoint } from '../celebrate/visibleTile';
import type { Event, PlayerView } from '../types';

// A resolved turn whose only fight of yours is a loss far off screen: the queue's camera glides to it, even though
// the game itself asks for a jump meanwhile; only the player's own drag, zoom or armed order stops it.
const view = {
  me: 0, team: 0, width: 60, height: 40, players: [{ id: 0, team: 0, era: 3 }, { id: 2, team: 1, era: 3 }],
  units: [{ id: 7, owner: 0, kind: 'Spearman', pos: { q: 40, r: 30 } }, { id: 9, owner: 2, kind: 'Archer', pos: { q: 42, r: 30 } }]
    .map((u) => ({ hp: 100, military: true, ranged: 0, ...u })),
  cities: [], aircraft: [],
} as unknown as PlayerView;
const after = { ...view, units: view.units.filter((u) => u.id !== 7) } as PlayerView;
const events = [
  { type: 'Battle', attacker: 9, attacker_owner: 2, defender: { kind: 'Unit', unit: 7, owner: 0, unit_kind: 'Spearman' }, at: { q: 40, r: 30 }, attacker_at: { q: 42, r: 30 },
    damage_to_attacker: 0, damage_to_defender: 100, attacker_hp_after: 100, defender_hp_after: 0, ranged: true, meeting: false },
  { type: 'UnitDestroyed', unit: 7, owner: 0, unit_kind: 'Spearman', at: { q: 40, r: 30 } },
] as unknown as Event[];

let canvas: HTMLElement;
const clearHover = vi.fn();
beforeEach(() => {
  clearHover.mockClear();
  vi.useFakeTimers({ toFake: ['requestAnimationFrame', 'cancelAnimationFrame', 'performance', 'setTimeout', 'clearTimeout'] });
  useGame.setState(useGame.getInitialState(), true);
  canvas = document.body.appendChild(document.createElement('canvas'));
  canvas.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 600);
});
afterEach(() => { canvas.remove(); useGame.setState(useGame.getInitialState(), true); vi.useRealTimers(); });

const testGlide = (driver = createCameraDriver()): QueueCameraHost['glide'] => (run) => {
  const token = driver.enterGlide('queue', (tok, setRaf, done) => {
    run(() => driver.is(tok), setRaf, done);
  });
  return () => driver.cancelIf(token);
};

const resolve = () => {
  const plan = buildCombatPlan(events, view, after, { queue: true })!;
  const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
  useGame.setState({ views: [after], anim });
  const cam = { x: 0, y: 0, zoom: 1 };
  const driver = createCameraDriver();
  const stop = followQueue(anim, { canvas, cam, glide: testGlide(driver), redraw: () => {}, clearHover, moves: () => 0, story: () => false, covers: () => [] });
  return { plan, anim, cam, driver, stop };
};

it('glides to an off-screen loss when its beat starts, despite a jump the game makes on its own', () => {
  const { plan, cam, stop } = resolve();
  const fight = world({ q: 40, r: 30 });
  // The game's own centring (a focus request) does not take the camera from the queue.
  useGame.getState().jumpTo({ q: 1, r: 1 });
  vi.advanceTimersByTime(1);
  expect(clearHover).not.toHaveBeenCalled();
  vi.advanceTimersByTime(plan.queue!.beats[0].start + 600);
  expect(cam.x).toBeCloseTo(fight.x, 0);
  expect(cam.y).toBeCloseTo(fight.y, 0);
  // No tile card may open over the fight the camera went to show.
  expect(clearHover).toHaveBeenCalledTimes(1);
  stop();
});

it('from the whole map, shows the fight at the zoom the player was playing at', () => {
  const { plan, cam, stop } = resolve();
  Object.assign(cam, plan.queue!.beats[0].center, { zoom: 0.2 });
  wholeMapShown({ x: 0, y: 0, zoom: 1.2 }, 0.2);
  vi.advanceTimersByTime(plan.queue!.beats[0].start + 600);
  expect(cam.zoom).toBe(1.2);
  expect(useWholeMap.getState()).toMatchObject({ on: false, home: null, zoom: null });
  stop();
});

it('clears a stationary hover once when an already centred fight starts', () => {
  const { plan, cam, stop } = resolve();
  const beat = plan.queue!.beats[0];
  Object.assign(cam, beat.center);
  vi.advanceTimersByTime(beat.start + 600);
  expect(cam).toMatchObject(beat.center);
  expect(clearHover).toHaveBeenCalledTimes(1);
  stop();
});

it('reaches an off-screen fight before its first blow lands (#2241)', () => {
  // A melee clash lands about 0.14 s into its fight, less than the glide: not while the camera is on its way.
  const armed = { ...view, units: view.units.map((u) => (u.id === 9 ? { ...u, kind: 'Musketman' } : u)) } as PlayerView;
  const hit = [{ ...events[0], damage_to_defender: 20, defender_hp_after: 80, attacker_at: { q: 41, r: 30 }, ranged: false }] as Event[];
  const plan = buildCombatPlan(hit, armed, armed, { queue: true })!;
  const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
  useGame.setState({ views: [armed], anim });
  const cam = { x: 0, y: 0, zoom: 1 };
  const stop = followQueue(anim, { canvas, cam, glide: testGlide(), redraw: () => {}, clearHover, moves: () => 0, story: () => false, covers: () => [] });
  const blow = Math.min(...plan.shots.map((s) => s.launch), ...plan.clashes.map((c) => c.t));
  vi.advanceTimersByTime(blow);
  const fight = world({ q: 40, r: 30 });
  expect(Math.hypot(cam.x - fight.x, cam.y - fight.y)).toBeLessThan(5);
  stop();
});

it('glides to a fight that would play just under the fight strip (#2428)', () => {
  // 150 px down a 600 px map: inside the middle 60% of the whole map (from 120), but the strip ends at 100, and the
  // middle 60% of the map below it starts at 200.
  const fight = world({ q: 40, r: 30 });
  const at = (strip: boolean, down = 150) => {
    const lane = document.body.appendChild(document.createElement('div'));
    lane.className = strip ? 'fight-strip' : 'elsewhere';
    lane.getBoundingClientRect = () => new DOMRect(300, 60, 400, 40);
    const plan = buildCombatPlan(events, view, after, { queue: true })!;
    const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    useGame.setState({ views: [after], anim });
    const cam = { x: fight.x, y: fight.y + 300 - down, zoom: 1 };
    const stop = followQueue(anim, { canvas, cam, glide: testGlide(), redraw: () => {}, clearHover, moves: () => 0, story: () => false, covers: () => [] });
    vi.advanceTimersByTime(plan.queue!.beats[0].start + 600);
    stop(); lane.remove();
    return Math.round(fight.y - cam.y + 300);
  };
  expect(at(false)).toBe(150);
  expect(at(true)).toBe(300);
  // The strip moves only the top edge: the foot of the frame stays 480 px down, so a fight at 490 still gets the camera.
  expect(at(true, 470)).toBe(470);
  expect(at(true, 490)).toBe(300);
});

it('glides to a fight a panel covers, and never to a spot under one (#2428)', () => {
  const fight = world({ q: 40, r: 30 });
  // Where a fight at (x, y) on the 1000x600 map ends up on screen, with these panels over it.
  const at = (x: number, y: number, ...panels: DOMRect[]) => atZoom(1, x, y, ...panels);
  const atZoom = (zoom: number, x: number, y: number, ...panels: DOMRect[]) => {
    const plan = buildCombatPlan(events, view, after, { queue: true })!;
    const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    useGame.setState({ views: [after], anim });
    const cam = { x: fight.x + (500 - x) / zoom, y: fight.y + (300 - y) / zoom, zoom };
    const stop = followQueue(anim, { canvas, cam, glide: testGlide(), redraw: () => {}, clearHover, moves: () => 0, story: () => false, covers: () => panels });
    vi.advanceTimersByTime(plan.queue!.beats[0].start + 600);
    stop();
    return [Math.round((fight.x - cam.x) * zoom + 500), Math.round((fight.y - cam.y) * zoom + 300)];
  };
  // Inside the frame (200 to 800, 120 to 480), where the turn dock stands.
  const dock = new DOMRect(720, 440, 280, 160);
  expect(at(760, 470)).toEqual([760, 470]);
  expect(at(760, 470, dock)).toEqual([500, 300]);
  // The dock's own corner of the frame moves the camera, not the rest of it.
  expect(at(600, 470, dock)).toEqual([600, 470]);
  // A panel over the middle: the fight goes beside it.
  const [x, y] = at(100, 100, new DOMRect(300, 0, 300, 600));
  expect(x).toBe(700);
  expect(y).toBe(300);
  // Too little room for the tiles around it: its own tile still clears the panels.
  const [narrow] = at(100, 100, new DOMRect(0, 0, 450, 600), new DOMRect(550, 0, 450, 600));
  expect(narrow).toBeGreaterThanOrEqual(486);
  expect(narrow).toBeLessThanOrEqual(514);
  // Zoomed out, "Destroyed" is wider than its tile: a panel 30 px to the side still cuts it off.
  expect(atZoom(0.4, 600, 300, new DOMRect(630, 0, 370, 600))).toEqual([500, 300]);
  // Zoomed in, a gap too narrow for 2.5 tiles of room still gives the fight 2, not its own tile alone against the panel.
  expect(atZoom(2, 100, 300, new DOMRect(300, 0, 700, 600))[0]).toBe(156);
});

it('of two clear spots about as near the middle, takes the one on the fight\'s side (#2428)', () => {
  const report = { left: 351, right: 649, top: 0, bottom: 600 }, area = { left: 0, top: 0, right: 1000, bottom: 600 };
  const spot = (x: number) => visibleTilePoint({ x: 500, y: 300 }, 90, area, [report], { x, y: 300 });
  expect(spot(928)).toEqual({ x: 739, y: 300 });
  expect(spot(72)).toEqual({ x: 261, y: 300 });
  // Never away from the middle while that is clear.
  expect(visibleTilePoint({ x: 500, y: 300 }, 90, area, [], { x: 928, y: 40 })).toEqual({ x: 500, y: 300 });
});

it('moves a fight clear of a turn report opened over it, also while the camera is on its way (#2428)', () => {
  const report = new DOMRect(400, 0, 300, 600), fight = world({ q: 40, r: 30 });
  for (const wait of [600, 100]) {
    const plan = buildCombatPlan(events, view, after, { queue: true })!;
    const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    useGame.setState({ views: [after], anim, reportOpen: false });
    const cam = { x: 0, y: 0, zoom: 1 };
    const stop = followQueue(anim, { canvas, cam, glide: testGlide(), redraw: () => {}, clearHover, moves: () => 0, story: () => false, covers: () => (useGame.getState().reportOpen ? [report] : []) });
    vi.advanceTimersByTime(plan.queue!.beats[0].start + wait);
    useGame.setState({ reportOpen: true });
    vi.advanceTimersByTime(900);
    const x = fight.x - cam.x + 500;
    expect(x + 40 <= 400 || x - 40 >= 700, `clear of the report, opened ${wait} ms in: ${x}`).toBe(true);
    stop();
  }
});

it('leaves the map alone when panels leave no clear spot, unless the fight is outside the frame (#2428)', () => {
  const fight = world({ q: 40, r: 30 });
  for (const [x, ends] of [[436, 436], [50, 500]]) {
    const plan = buildCombatPlan(events, view, after, { queue: true })!;
    const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    useGame.setState({ views: [after], anim });
    const cam = { x: fight.x + 500 - x, y: fight.y, zoom: 1 };
    const stop = followQueue(anim, { canvas, cam, glide: testGlide(), redraw: () => {}, clearHover, moves: () => 0, story: () => false, covers: () => [new DOMRect(0, 0, 1000, 600)] });
    vi.advanceTimersByTime(plan.queue!.beats[0].start + 600);
    expect(Math.round(fight.x - cam.x + 500)).toBe(ends);
    stop();
  }
});

it('an Esc that closed a panel over the map does not skip the fights too (#2428)', () => {
  const { stop } = resolve();
  const esc = () => new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  const used = esc();
  used.preventDefault();
  window.dispatchEvent(used);
  window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', repeat: true }));
  expect(useGame.getState().anim!.plan!.queue!.skipped).toBeUndefined();
  window.dispatchEvent(esc());
  expect(useGame.getState().anim!.plan!.queue!.skipped).toBe(true);
  stop();
});

it('an Esc that skips the fights does nothing else, and one that closes a tooltip or a dialog skips nothing (#2428)', () => {
  const { stop } = resolve();
  const game = vi.fn(), strip = document.body.appendChild(document.createElement('div')), dialog = document.createElement('dialog');
  strip.className = 'fight-strip';
  window.addEventListener('keydown', game);
  const esc = () => document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  const skipped = () => useGame.getState().anim!.plan!.queue!.skipped;
  const open = vi.spyOn(tip, 'tipOpen').mockReturnValue(true);
  try {
    esc();
    expect([skipped(), game.mock.calls.length], 'a tooltip').toEqual([undefined, 1]);
    open.mockReturnValue(false);
    dialog.setAttribute('open', '');
    document.body.append(dialog);
    esc();
    expect([skipped(), game.mock.calls.length], 'a dialog').toEqual([undefined, 2]);
    dialog.remove();
    esc();
    expect([skipped(), game.mock.calls.length], 'the fights').toEqual([true, 2]);
  } finally { window.removeEventListener('keydown', game); strip.remove(); dialog.remove(); open.mockRestore(); stop(); }
});

it('before the strip is up, Esc still only skips; once the fights are over it is the game\'s again (#2428)', () => {
  const { anim, stop } = resolve();
  const game = vi.fn();
  window.addEventListener('keydown', game);
  const esc = () => document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
  try {
    // No `.fight-strip` on the page: the moves are still playing, or the first fight's pictures are loading.
    esc();
    expect([useGame.getState().anim!.plan!.queue!.skipped, game.mock.calls.length], 'the fights').toEqual([true, 0]);
    stop();
    // A queue that has played out: the same playback is still the store's, and Esc must not be used up for nothing.
    useGame.setState({ anim });
    const again = followQueue(anim, { canvas, cam: { x: 0, y: 0, zoom: 1 }, glide: testGlide(), redraw: () => {}, covers: () => [], clearHover, moves: () => 0, story: () => false });
    vi.advanceTimersByTime(anim.plan.queue!.end + 1);
    esc();
    expect([useGame.getState().anim!.plan!.queue!.skipped, game.mock.calls.length], 'after the fights').toEqual([undefined, 1]);
    again();
  } finally { window.removeEventListener('keydown', game); }
});

it('an Esc that skips from a focused control or a lens choice hands focus back to the map, and a text field or the open Lens sheet keeps its Esc (#2428)', () => {
  const { stop } = resolve();
  const map = document.body.appendChild(document.createElement('div')), button = document.body.appendChild(document.createElement('button')), input = document.body.appendChild(document.createElement('input'));
  map.setAttribute('data-game-map', '');
  map.tabIndex = 0;
  const esc = (from: HTMLElement) => { from.focus(); return from.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })); };
  const skipped = () => useGame.getState().anim!.plan!.queue!.skipped;
  try {
    expect([esc(input), skipped(), document.activeElement === input], 'a text field').toEqual([true, undefined, true]);
    // The open Lens sheet closes on its own Esc.
    const sheet = document.body.appendChild(document.createElement('div')), choice = sheet.appendChild(document.createElement('button'));
    sheet.className = 'map-lenses';
    sheet.setAttribute('data-open', 'true');
    try {
      expect([esc(choice), skipped()], 'the open Lens sheet').toEqual([true, undefined]);
      // A click on Yields in it hands focus to the map and leaves the sheet open.
      expect([esc(map), skipped()], 'the map, with the Lens sheet open').toEqual([true, undefined]);
    } finally { sheet.remove(); }
    // A map lens choice reached with Tab has no use for Esc: Skip works from there as from any button.
    const lenses = document.body.appendChild(document.createElement('div')), lens = lenses.appendChild(document.createElement('button'));
    lenses.setAttribute('role', 'radiogroup');
    try { expect([esc(lens), skipped(), document.activeElement === map], 'a lens choice').toEqual([false, true, true]); } finally { lenses.remove(); }
  } finally { map.remove(); button.remove(); input.remove(); stop(); }
});

it('stops for good once the player zooms or arms an order', () => {
  const { cam, stop } = resolve();
  canvas.dispatchEvent(new Event('wheel'));
  vi.advanceTimersByTime(3000);
  expect([cam.x, cam.y]).toEqual([0, 0]);
  stop();
  const second = resolve();
  useGame.getState().setMode('move');
  vi.advanceTimersByTime(3000);
  expect([second.cam.x, second.cam.y]).toEqual([0, 0]);
  second.stop();
});

it('a map click skips what is left and still reaches the map', () => {
  const { stop } = resolve();
  canvas.dispatchEvent(new Event('pointerdown'));
  expect(useGame.getState().anim!.plan!.queue!.skipped).toBe(true);
  stop();
});

it('releases its camera driver token on glide landing and on early selection exit while anim stays mounted', () => {
  // Case 1: landing naturally returns driver to idle so a later selection reveal can fire.
  const first = resolve();
  vi.advanceTimersByTime(first.plan.queue!.beats[0].start + 100);
  expect(first.driver.state).toMatchObject({ kind: 'glide', source: 'queue' });
  vi.advanceTimersByTime(500);
  expect(first.driver.state.kind).toBe('idle');
  first.stop();

  // Case 2: selecting a unit mid-glide immediately releases the queue glide token without unmounting anim.
  const second = resolve();
  vi.advanceTimersByTime(second.plan.queue!.beats[0].start + 100);
  expect(second.driver.state).toMatchObject({ kind: 'glide', source: 'queue' });
  const before = { ...second.cam };
  useGame.setState({ selection: { kind: 'unit', id: 9 } });
  expect(second.driver.state.kind).toBe('idle');
  vi.advanceTimersByTime(500);
  expect(second.cam).toEqual(before);
  second.stop();
});

it('goes back to the selected unit after the last fight, only when it is out of sight and the player left the map alone (#4452)', () => {
  const home = { q: 3, r: 3 }, at = world(home), fight = world({ q: 40, r: 30 });
  const unit = { ...view.units[0]!, id: 8, pos: home };
  const run = (meanwhile: (cam: { x: number; y: number; zoom: number }) => void = () => {}, opts: { covers?: DOMRect[]; near?: boolean; pos?: { q: number; r: number }; replay?: boolean; moved?: () => number; story?: boolean } = {}) => {
    const plan = buildCombatPlan(events, view, after, { queue: true })!;
    if (opts.replay) plan.queue!.replay = true;
    const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null };
    const pos = opts.pos ?? (opts.near ? { q: 44, r: 30 } : home);
    useGame.setState({ views: [{ ...after, units: [...after.units, { ...unit, pos }] } as PlayerView], seat: 0, anim, selection: { kind: 'unit', id: 8 }, focus: null, mode: 'normal' });
    const cam = { ...(opts.replay ? fight : at), zoom: 1 };
    const stop = followQueue(anim, { canvas, cam, glide: testGlide(), redraw: () => {}, clearHover, moves: opts.moved ?? (() => 0), story: () => !!opts.story, covers: () => opts.covers ?? [] });
    vi.advanceTimersByTime(plan.queue!.beats[0].start + 600);
    expect(cam.x).toBeCloseTo(fight.x, 0);
    meanwhile(cam);
    vi.advanceTimersByTime(plan.queue!.end + 1000);
    stop();
    return [Math.round(cam.x), Math.round(cam.y)];
  };
  const there = [Math.round(fight.x), Math.round(fight.y)];
  expect(run(), 'off the screen').toEqual([Math.round(at.x), Math.round(at.y)]);
  expect(run(undefined, { near: true }), 'still in sight').toEqual(there);
  const near = world({ q: 44, r: 30 }), x = near.x - fight.x + 500, y = near.y - fight.y + 300;
  expect(run(undefined, { near: true, covers: [new DOMRect(x - 5, y - 5, 10, 10)] }), 'under a panel').not.toEqual(there);
  // The foot of a 340 px map cuts its tile in half.
  canvas.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 340);
  const low = { q: 40, r: 33 }, cut = Math.round(world(low).y - fight.y + 170);
  expect([cut < 340, cut + 40 > 340]).toEqual([true, true]);
  expect(run(undefined, { pos: low }), 'cut off by the edge').not.toEqual(there);
  canvas.getBoundingClientRect = () => new DOMRect(0, 0, 1000, 600);
  let moves = 0;
  expect(run(() => { moves = 1; }, { moved: () => moves }), 'moved by key or minimap').toEqual(there);
  expect(run(() => canvas.dispatchEvent(new Event('wheel'))), 'zoomed').toEqual(there);
  expect(run(() => useGame.getState().skipFights()), 'skipped').toEqual(there);
  expect(run(() => useGame.getState().jumpTo({ q: 20, r: 20 }, true)), 'a Show on map').toEqual(there);
  expect(run(() => useGame.setState({ selection: null })), 'nothing selected').toEqual(there);
  expect(run(undefined, { replay: true }), 'a replay').toEqual(there);
  expect(run(undefined, { story: true }), 'a card shows its own tile').toEqual(there);
});
