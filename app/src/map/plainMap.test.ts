// @vitest-environment happy-dom
// The flat 2D map's own land, badges and counters (plainMap.ts, mapLook.json).
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { PlayerView } from '../types';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import { hexToPixel, tileIndex } from '../hex';
import { HEX_SIZE } from './grid';
import { deltaE00, labOf } from '../test/cvd';
import { FACTIONS } from '../data';
import { borderCorner, drawCounter, landColour, MAP_LOOK, MARKED, PlainGround, ZOOM_REST_MS, type PlainInput } from './plainMap';
import { mapBorderColor, mapPlayerColor } from './style';
import { setSeatFactions } from '../theme';

/** Every call on every canvas, with the colours set at that moment. */
let log: { op: string; fill: string; stroke: string; dash: number; width: number; args: unknown[] }[];
const icons = vi.hoisted(() => new Map<unknown, string>());
vi.mock('../icons', async (original) => ({ ...await original<typeof import('../icons')>(), tintedIcon: (name: string) => { const c = { width: 8, height: 8 }; icons.set(c, name); return c; } }));

function recorder() {
  let dash = 0;
  const own: Record<PropertyKey, unknown> = { canvas: { width: 800, height: 600 }, setLineDash: (d: number[]) => { dash = d.length; } };
  for (const op of ['fill', 'stroke', 'drawImage', 'fillRect', 'arc', 'roundRect', 'fillText']) own[op] = (...args: unknown[]) => log.push({ op, fill: String(own.fillStyle), stroke: String(own.strokeStyle), dash, width: Number(own.lineWidth), args });
  return new Proxy(own, { get: (o, k) => k in o ? o[k] : () => {}, set: (o, k, v) => { o[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
}
beforeEach(() => {
  log = []; icons.clear();
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} });
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => recorder() as never);
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

const at = { q: 6, r: 5 };
function input(view: PlayerView, more: Partial<PlainInput> = {}): PlainInput {
  const { x, y } = hexToPixel(at, HEX_SIZE);
  return { view, cam: { x, y, zoom: 1 }, w: 800, h: 600, dpr: 1, hold: null, quiet: false, yields: false, epoch: '', occupied: () => {}, ...more };
}
const drawn = (view: PlayerView, more: Partial<PlainInput> = {}) => { log = []; new PlainGround().draw(recorder(), input(view, more)); return log; };
const badges = () => log.filter((l) => l.op === 'drawImage').map((l) => icons.get(l.args[0])).filter(Boolean);

it('land never seen is the bare ground colour, whatever the view holds about it', async () => {
  const view = await arenaView('Rome');
  view.tiles.forEach((t) => { t.explored = false; t.visible = false; t.terrain = 'Mountains'; t.owner = 2; t.road = 63; });
  const [ground, blit, ...rest] = drawn(view).filter((l) => l.op !== 'stroke');
  expect([ground!.op, ground!.fill, blit!.op, rest]).toEqual(['fillRect', MAP_LOOK.ground.unexplored, 'drawImage', []]);
});

it('remembered land has a paler colour than land in sight', async () => {
  const view = await arenaView('Rome');
  const colours = () => new Set(drawn(view).filter((l) => l.op === 'fill').map((l) => l.fill));
  const seen = colours();
  view.tiles.forEach((t) => { t.visible = false; });
  expect(seen.size).toBe(1);
  expect(colours()).not.toEqual(seen);
});

it('paints the land once and slides it while the map pans, until the window leaves it', async () => {
  const g = new PlainGround(), ctx = recorder(), i = input(await arenaView('Rome')), pan = (x: number) => g.draw(ctx, { ...i, cam: { ...i.cam, x: i.cam.x + x } });
  pan(0); pan(50); pan(159);
  expect(g.paints).toBe(1);
  pan(170);
  expect(g.paints).toBe(2);
});

it('stretches the land while the zoom changes and paints it sharp once the zoom rests', async () => {
  const g = new PlainGround(), ctx = recorder(), i = input(await arenaView('Rome')), zoom = (z: number, now: number) => g.draw(ctx, { ...i, cam: { ...i.cam, zoom: z } }, now);
  expect(zoom(1, 0)).toBe(false);
  expect([zoom(1.1, 1000), zoom(1.3, 1016), g.paints]).toEqual([true, true, 1]);
  expect([zoom(1.3, 1016 + ZOOM_REST_MS), g.paints]).toEqual([false, 2]);
  // Too far out for the layer to cover the window, or too blurred: painted at once.
  expect([zoom(0.8, 3000), g.paints]).toEqual([false, 3]);
  expect([zoom(1.4, 3016), g.paints]).toEqual([false, 4]);
});

it('a new turn paints the land again', async () => {
  const g = new PlainGround(), ctx = recorder(), view = await arenaView('Rome');
  g.draw(ctx, input(view)); g.draw(ctx, input({ ...view }));
  expect(g.paints).toBe(2);
});

it('shows improvements, a pillaged one crossed out, camps and ruins', async () => {
  const view = await arenaView('Rome'), tile = (q: number) => view.tiles[tileIndex({ q, r: 5 }, view.width, view.height)]!;
  tile(6).improvement = { kind: 'Farm', pillaged: false } as never;
  tile(8).ruin = true;
  view.barbarian_camps = [{ pos: { q: 7, r: 5 }, visible: true }];
  const crossed = () => drawn(view).filter((l) => l.op === 'stroke' && l.stroke === MAP_LOOK.mark.harm).length;
  const whole = crossed();
  expect(badges().sort()).toEqual(['improvement-farm', 'ruin', 'ui-camp']);
  tile(6).improvement!.pillaged = true;
  expect(crossed()).toBe(whole + 1);
});

it('no two kinds of land differ only by a colour that is hard to tell apart, whoever owns it, in sight or not', () => {
  const kinds = (Object.keys({ ...MAP_LOOK.ground.land, ...MAP_LOOK.ground.water }) as (keyof typeof MAP_LOOK.ground.land)[]).filter((t) => !MARKED.has(t));
  setSeatFactions(FACTIONS as never);
  for (const owner of [null, ...FACTIONS.map((_, i) => mapBorderColor(i))]) for (const visible of [true, false]) for (const a of kinds) for (const b of kinds) if (a < b)
    expect(deltaE00(labOf(landColour(a, owner, true, visible)), labOf(landColour(b, owner, true, visible))), `${a} ${b} ${owner} ${visible}`).toBeGreaterThan(visible ? 5 : 3);
});

it('an improvement shows beside a unit on its land and beside a tomb or wonder being built there', async () => {
  const view = await arenaView('Rome'), place = () => { const [x, y] = drawn(view).filter((l) => l.op === 'drawImage' && icons.get(l.args[0]) === 'improvement-farm')[0]!.args.slice(1) as number[]; return [x, y]; };
  view.tiles[tileIndex(at, view.width, view.height)]!.improvement = { kind: 'Farm', pillaged: true } as never;
  const alone = place();
  addUnit(view, 0, 'Archer', at);
  expect(place()[0]! - alone[0]!).toBeGreaterThan(0.4 * HEX_SIZE);
  // Two units stand side by side, so the badge goes under them.
  addUnit(view, 0, 'Settler', at);
  expect(place()[1]! - alone[1]!).toBeGreaterThan(0.2 * HEX_SIZE);
});

it('a counter of an empire not met yet has a dashed edge', () => {
  const dashed = (unmet: boolean) => { log = []; drawCounter(recorder(), 'Archer', true, 3, 9, 9, unmet ? 13 : 12.5, 1, undefined, unmet); return log.some((l) => l.dash > 0); };
  expect([dashed(false), dashed(true)]).toEqual([false, true]);
});

it('a city shows its population while it is in sight, and has walls only when it was built with them', async () => {
  const view = await arenaView('Rome'), city = addCity(view, 0, 'Rome', at, false), said = () => drawn(view).filter((l) => l.op === 'fillText').map((l) => l.args[0]);
  const walls = () => drawn(view).filter((l) => l.stroke === MAP_LOOK.city.walls && l.op === 'stroke').length;
  city.population = 7;
  expect([walls(), badges(), said()]).toEqual([0, [], ['7']]);
  city.visible = false;
  expect([said(), badges()]).toEqual([[], ['city']]);
  city.walls = true;
  expect(walls()).toBe(1);
});

it('the border of an empire not met yet is dashed, and a met one is whole', async () => {
  const view = await arenaView('Rome'), them = view.players.find((p) => p.team !== view.team)!;
  view.tiles[tileIndex(at, view.width, view.height)]!.owner = them.id;
  const dashed = () => drawn(view).some((l) => l.op === 'stroke' && l.dash > 0);
  expect(dashed()).toBe(false);
  view.diplomacy = { ...view.diplomacy, legacy: false, met: [] } as PlayerView['diplomacy'];
  expect(dashed()).toBe(true);
});

it('your own border is wider than the others at every zoom', async () => {
  const view = await arenaView('Rome'), them = view.players.find((p) => p.team !== view.team)!, tile = (q: number) => view.tiles[tileIndex({ q, r: 5 }, view.width, view.height)]!;
  tile(6).owner = view.me; tile(8).owner = them.id;
  for (const zoom of [1, 0.5, 0.3]) {
    const i = input(view), wide = (owner: number) => Math.max(...drawn(view, { cam: { ...i.cam, zoom } }).filter((l) => l.op === 'stroke' && l.stroke === mapBorderColor(owner)).map((l) => l.width * zoom));
    expect(wide(view.me) - wide(them.id), `${zoom}`).toBeGreaterThan(1);
  }
});

it('border lines of two hexes of one empire meet on the side they share', () => {
  // Corner 1 of a hex, where its own edge 0 is a border and edge 1 is not: the line leaves along the shared side.
  const inset = 4, [x, y] = borderCorner(1, inset, false, true), round = borderCorner(1, inset, true, true);
  expect(Math.hypot(x, y)).toBeGreaterThan(Math.hypot(...round));
  expect(Math.hypot(...borderCorner(1, 0, true, true))).toBeCloseTo(HEX_SIZE);
});

it('every empire at the table has a counter of its own colour, two of one people included, and a soldier is square', async () => {
  setSeatFactions(['Rome', 'Rome', 'India', 'Mongols', 'Sparta', 'Egypt', 'India', 'Athens']);
  const colours = Array.from({ length: 8 }, (_, i) => mapPlayerColor(i));
  expect(new Set(colours).size).toBe(8);
  const view = await arenaView('Rome'), shapes = (kind: 'Archer' | 'Settler') => { log = []; const u = addUnit(view, 0, kind, at); drawCounter(recorder(), kind, u.military, 0, 9, 9, 13.5, 1); return [log.some((l) => l.op === 'roundRect'), log.some((l) => l.op === 'arc')]; };
  expect([shapes('Archer'), shapes('Settler')]).toEqual([[true, false], [false, true]]);
});
