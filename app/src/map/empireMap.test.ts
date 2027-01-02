// @vitest-environment happy-dom
// The units' groups and the empires' names on the Empire map (empireMap.ts).
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { hexAt, hexToPixel, pixelToHex } from '../hex';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { PlayerView, UnitView } from '../types';
import { drawEmpire, TALL, widthOf } from './empireMap';
import { turned } from './empire';
import { HEX_SIZE } from './grid';
import type { RenderInput } from './render';
import { tableStandIn } from './tableStandIn';
import { Board, type Point } from './view';

const names: Point[] = [];
let badges: { id: number; x: number; y: number }[], counts: number[], written: string[], lands: { text: string; x: number; y: number; px: number }[];
vi.mock('./tableMarks', async (original) => ({ ...await original<object>(), drawPieceBadge: (_: unknown, u: UnitView, p: Point) => { badges.push({ id: u.id, x: p.x, y: p.y }); } }));
vi.mock('./unitGroups', async (original) => ({ ...await original<object>(), drawCount: (_: unknown, count: number) => { counts.push(count); } }));

const FAR = 0.3, mid = { q: 10, r: 10 };
const paper = () => {
  const own: Record<PropertyKey, unknown> = { canvas: { width: 800, height: 600 }, measureText: (s: string) => ({ width: s.length * 6 }), fillText: (s: string, x: number, y: number) => { written.push(s); if (/^([A-Z]{3}|AI \d)/.test(s)) lands.push({ text: s, x, y, px: parseFloat(String(own.font).split(' ')[1]!) }); }, translate: (x: number, y: number) => { names.push({ x, y }); } };
  return new Proxy(own, { get: (o, k) => k in o ? o[k] : () => {}, set: (o, k, v) => { o[k] = v; return true; } }) as unknown as CanvasRenderingContext2D;
};
beforeEach(() => {
  vi.stubGlobal('Path2D', class { moveTo() {} lineTo() {} });
  vi.stubGlobal('OffscreenCanvas', undefined);
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(() => paper() as never);
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

/** What the map at rest shows: each badge, and each number beside one. */
function shown(view: PlayerView, more: Partial<RenderInput> = {}, middle = mid, far = FAR, turn = 0) {
  badges = []; counts = []; written = []; lands = [];
  const { x, y } = hexToPixel(middle, HEX_SIZE);
  drawEmpire(paper(), { view, cam: { x, y, zoom: far, table: { lean: 90, turn, empire: 1, board: new Board(tableStandIn(view.width, view.height)) } }, width: 800, height: 600, dpr: 1, time: 0,
    selectedUnit: null, selectedCity: null, hover: null, path: null, unitPos: new Map(), pendingMarks: new Map(), ...more } as unknown as RenderInput, 1, far, []);
  return { at: new Map(badges.map((b) => [b.id, { x: b.x, y: b.y }])), ids: badges.map((b) => b.id).sort((a, b) => a - b), counts };
}
/** Three units close together. The first drawn leads. */
const three = async () => {
  const view = await arenaView('Rome');
  const units = [{ q: 9, r: 10 }, { q: 10, r: 10 }, { q: 10, r: 9 }].map((pos) => addUnit(view, 0, 'Archer', pos)), lead = shown(view).ids[0]!;
  expect(shown(view)).toMatchObject({ ids: [lead], counts: [3] });
  return { view, units, lead };
};

it('selecting the unit that leads a group takes only that one out of it', async () => {
  const { view, lead } = await three(), after = shown(view, { selectedUnit: lead });
  expect(after.ids).toHaveLength(2);
  expect(after.ids).toContain(lead);
  expect(after.counts).toEqual([2]);
});

it('a unit on the move leaves its group and its number, whether it led or not', async () => {
  const { view, units } = await three();
  for (const u of units) {
    const p = hexToPixel({ q: 14, r: 10 }, HEX_SIZE), { ids, counts: number } = shown(view, { unitPos: new Map([[u.id, p]]) });
    expect(ids).toContain(u.id);
    expect(ids).toHaveLength(2);
    expect(number).toEqual([2]);
  }
});

it('a unit not yet in sight is not counted', async () => {
  const { view, units } = await three(), hidden = units[2]!;
  expect(shown(view, { edgeUnits: new Map([[hidden.id, { unit: hidden, veil: 1, lit: false }]]) as never })).toMatchObject({ counts: [2] });
});

it('a selected garrison stays beside its city', async () => {
  const view = await arenaView('Rome');
  addCity(view, 0, 'Roma', mid);
  const guard = addUnit(view, 0, 'Archer', mid), at = shown(view).at.get(guard.id)!;
  expect(Math.hypot(at.x - 400, at.y - 300)).toBeGreaterThan(5);
  expect(shown(view, { selectedUnit: guard.id }).at.get(guard.id)).toEqual(at);
});

it('two rival empires of one people have names that tell them apart', async () => {
  const view = await arenaView('Rome'), rival = (id: number, name: string) => Object.assign(view.players.find((p) => p.id === id)!, { faction: 'Switzerland', name, team: id });
  rival(1, 'AI 2'); rival(2, 'AI 3');
  view.diplomacy = { ...view.diplomacy, met: [1, 2] } as never;
  view.tiles.forEach((t, i) => { const q = i % view.width; t.owner = q < view.width / 2 ? 1 : 2; });
  shown(view, { width: 4000, height: 3000 }, { q: view.width / 2, r: view.height / 2 });
  const all = written.join(' ');
  expect(all).toContain('AI 2');
  expect(all).toContain('AI 3');
});

it('puts the seat of such an empire under its name where the land is too narrow for one line', async () => {
  const view = await arenaView('Rome');
  for (const [id, name] of [[1, 'AI 2'], [2, 'AI 3']] as const) Object.assign(view.players.find((p) => p.id === id)!, { faction: 'Switzerland', name, team: id });
  view.tiles.forEach((t, i) => { const q = i % view.width, r = Math.floor(i / view.width); t.owner = q > 6 && q < 14 && r > 6 && r < 13 ? 1 : null; });
  shown(view);
  expect([...new Set(written)]).toEqual(['SWITZERLAND', 'AI 2']);
});

it('writes YOU on the land of someone who plays, and the empire\'s name for someone who only watches', async () => {
  const view = await arenaView('Rome');
  view.tiles.forEach((t) => { t.owner = 0; });
  const names = (watching: boolean) => { shown(view, { width: 4000, height: 3000, watching }); return [...new Set(written)]; };
  expect(names(false)).toEqual(['YOU']);
  // The same view: a player who is out watches on.
  expect(names(true)).toEqual(['ROME']);
  expect(names(false)).toEqual(['YOU']);
});

it('a city name goes to a side clear of the flags and their numbers, and under its city when all are as good', async () => {
  const view = await arenaView('Rome');
  addCity(view, 0, 'Roma', mid);
  /** Where the name stands from the middle of its city. */
  const side = () => { names.length = 0; shown({ ...view }); return { x: Math.round(names[0]!.x - 400), y: Math.round(names[0]!.y - 300) }; };
  expect(side()).toMatchObject({ x: 0 });
  expect(side().y).toBeGreaterThan(0);
  for (const pos of [{ q: 9, r: 11 }, { q: 10, r: 11 }]) addUnit(view, 1, 'Archer', pos);
  const moved = side();
  expect(moved.y).toBeLessThanOrEqual(0);
  // The same every time it is worked out.
  expect(side()).toEqual(moved);
});

it('a name with no clear place straight over, under or beside its city goes over or under it and to one side', async () => {
  const view = await arenaView('Rome');
  addCity(view, 0, 'Constantinople', mid);
  // A flag on each of those four places, in px from the city, as the plan sees them.
  const hex = (x: number, y: number) => pixelToHex(hexToPixel(mid, HEX_SIZE).x + x / FAR, hexToPixel(mid, HEX_SIZE).y + y / FAR, HEX_SIZE);
  // Of four kinds, so that none share a flag.
  for (const [owner, kind, pos] of [[0, 'Archer', hex(-19, 0)], [0, 'Settler', hex(19, 0)], [1, 'Archer', hex(-28, 16)], [1, 'Settler', hex(-28, -16)]] as const) addUnit(view, owner, kind, pos, { military: kind === 'Archer' });
  names.length = 0;
  expect(shown(view).ids).toHaveLength(4);
  expect(names[0]!.x - 400).toBeGreaterThan(0);
  expect(Math.abs(names[0]!.y - 300)).toBeGreaterThan(5);
});

/** An arena whose only land is the Inca's, on these hexes. `more`: what other hexes belong to. */
const inca = async (on: (q: number, r: number) => boolean, more: (q: number, r: number) => number | null = () => null) => {
  const view = await arenaView('Rome');
  Object.assign(view.players.find((p) => p.id === 1)!, { faction: 'Inca', name: 'AI 2' });
  view.tiles.forEach((t, i) => { const { q, r } = hexAt(i, view.width); t.owner = on(q, r) ? 1 : more(q, r); });
  return view;
};
/** How much of each owner's land, in px², lies under a line of a country's name: its box cut along the sides of every hex. */
const under = (view: PlayerView, name: { text: string; x: number; y: number; px: number }, far = FAR, turn = 0, middle = mid) => {
  const c = hexToPixel(middle, HEX_SIZE), wide = widthOf(name.text, name.px), x = name.x - 400 - name.px * (name.px > 14 ? 0.12 : 0.05), y = name.y - 300, high = name.px * TALL;
  const box = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([u, v]) => { const p = turned({ x: (x + u! * wide / 2) / far, y: (y + v! * high / 2) / far }, -turn); return { x: c.x + p.x, y: c.y + p.y }; });
  const centre = { x: (box[0]!.x + box[2]!.x) / 2, y: (box[0]!.y + box[2]!.y) / 2 }, sum = new Map<number | null, number>();
  view.tiles.forEach((t, i) => {
    const h = hexToPixel(hexAt(i, view.width), HEX_SIZE);
    if (Math.hypot(h.x - centre.x, h.y - centre.y) > Math.hypot(wide, high) / 2 / far + HEX_SIZE) return;
    let left = box;
    for (let e = 0; e < 6 && left.length; e++) {
      const nx = Math.cos(e * Math.PI / 3), ny = Math.sin(e * Math.PI / 3), past = (p: Point) => (p.x - h.x) * nx + (p.y - h.y) * ny - HEX_SIZE * Math.sqrt(3) / 2;
      left = left.flatMap((p, k) => { const q = left[(k + 1) % left.length]!, a = past(p), b = past(q); return [...a <= 0 ? [p] : [], ...a < 0 !== b < 0 && a !== b ? [{ x: p.x + (q.x - p.x) * a / (a - b), y: p.y + (q.y - p.y) * a / (a - b) }] : []]; });
    }
    const area = Math.abs(left.reduce((all, p, k) => { const q = left[(k + 1) % left.length]!; return all + p.x * q.y - q.x * p.y; }, 0)) / 2 * far * far;
    if (area > 0.05) sum.set(t.owner, (sum.get(t.owner) ?? 0) + area);
  });
  return sum;
};

it('a country’s name stays inside its land over the whole height of its letters', async () => {
  // A rival's hex reaches up between two of the row, and its corner is all that a larger name would cross.
  for (const rival of [false, true]) {
    const view = await inca((q, r) => r === 10 && q > 5 && q < 15, (q, r) => rival && q === 10 && r === 11 ? 2 : null);
    shown(view);
    expect(lands.map((l) => l.text)).toEqual(['INCA']);
    expect([...under(view, lands[0]!).keys()]).toEqual([1]);
  }
});

it('no country’s name lies over any of a rival’s land, whatever the land, the zoom and the way the map is turned', async () => {
  const view = await arenaView('Rome'), middle = { q: 8, r: 10 };
  let seed = 7, seen = 0, two = 0, crossing = 0;
  const any = (n: number) => { seed = (seed * 1103515245 + 12345) % 2147483648; return Math.floor(seed / 65536) % n; };
  const peoples = view.players.map((p) => ({ p, faction: p.faction, name: p.name }));
  for (let round = 0; round < 60; round++) {
    const seats = Array.from({ length: 9 }, (_, k) => ({ owner: [0, 1, 2, null][k % 4]!, q: any(view.width), r: any(view.height) }));
    view.tiles.forEach((t, i) => {
      const q = i % view.width, r = Math.floor(i / view.width), near = seats.map((s) => ({ s, d: Math.hypot(q - s.q, r - s.r) + any(3) })).sort((a, b) => a.d - b.d)[0]!;
      t.owner = near.s.owner;
    });
    view.cities = [];
    for (const owner of [0, 1, 2]) { const at = any(view.tiles.length); view.tiles[at]!.owner = owner; addCity(view, owner, 'Cusco', hexAt(at, view.width)); }
    const far = [0.2, 0.3, 0.45][round % 3]!, turn = [0, 17, 90, 211][round % 4]!;
    // In every other round two empires are of one people, whose names may take two lines.
    for (const { p, faction, name } of peoples) Object.assign(p, round % 2 && (p.id === 1 || p.id === 2) ? { faction: 'Switzerland', name: `AI ${p.id + 1}` } : { faction, name });
    const text = new Map(view.players.map((p) => [p.faction.toUpperCase(), p.id]));
    // Looking on, so that everyone has a name and not “You”.
    shown({ ...view }, { watching: true }, middle, far, turn);
    for (const [k, l] of lands.entries()) {
      if (/^AI/.test(l.text)) continue;
      // The seat follows its people's name, on the same line or under it.
      const under2 = lands[k + 1], lines = under2 && /^AI/.test(under2.text) ? [l, under2] : [l], seat = lines.map((x) => x.text).join(' ').match(/AI (\d)/);
      const owner = seat ? Number(seat[1]) - 1 : text.get(l.text), ground = new Map<number | null, number>();
      expect(owner, l.text).toBeDefined();
      for (const line of lines) for (const [who, area] of under(view, line, far, turn, middle)) ground.set(who, (ground.get(who) ?? 0) + area);
      seen++; two += lines.length - 1;
      for (const [who, area] of ground) if (who !== null && who !== owner) { crossing++; expect(area, `round ${round}: ${l.text} over the land of ${who}`).toBe(0); }
      expect((ground.get(owner!) ?? 0) / lines.reduce((sum, x) => sum + widthOf(x.text, x.px) * x.px * TALL, 0), `round ${round}: ${l.text}`).toBeGreaterThanOrEqual(0.4999);
    }
  }
  expect([seen > 100, two > 5, crossing]).toEqual([true, true, 0]);
});

it('a country too narrow for its name has it partly over open country, but never over a rival’s land', async () => {
  const column = (q: number, r: number) => q === 10 && r > 6 && r < 14, open = await inca(column);
  shown(open);
  expect(lands.map((l) => l.text)).toEqual(['INCA']);
  const ground = under(open, lands[0]!);
  expect([...ground.keys()].sort()).toEqual([1, null]);
  expect(ground.get(1)!).toBeGreaterThan(ground.get(null)! * 0.9);
  shown(await inca(column, () => 0));
  expect(lands.map((l) => l.text)).not.toContain('INCA');
});

it('a small city’s name makes way for its country’s, and a capital’s or your own does not', async () => {
  /** The Inca own the city and the row under it, where the city's name would stand. */
  const row = (q: number, r: number) => r === 11 && q > 7 && q < 12 || q === 10 && r === 10;
  const at = async (capital: boolean, owner: number) => {
    const view = await inca(row, () => 2);
    Object.assign(addCity(view, owner, 'Cusco', mid), { is_capital: capital });
    names.length = 0;
    shown(view);
    return { country: lands.some((l) => l.text === 'INCA'), city: names.length ? Math.sign(Math.round(names[0]!.y - 300)) : null };
  };
  const small = await at(false, 1);
  expect(small.country).toBe(true);
  expect(small.city).not.toBe(1);
  expect((await at(true, 1)).city).toBe(1);
  expect((await at(false, 0)).city).toBe(1);
});

it('a country with no room inside its land has its name where most of it is on its own land, in two lines if that is more, and none where that is less than half', async () => {
  const swiss = async (on: (q: number, r: number) => boolean) => {
    const view = await arenaView('Rome');
    for (const [id, name] of [[1, 'AI 2'], [2, 'AI 3']] as const) Object.assign(view.players.find((p) => p.id === id)!, { faction: 'Switzerland', name, team: id });
    view.tiles.forEach((t, i) => { const { q, r } = hexAt(i, view.width); t.owner = on(q, r) ? 1 : null; });
    shown(view);
    return [...new Set(written)];
  };
  // Three hexes across: 49 px, too few for the 56 of the first line at the smallest size.
  expect(await swiss((q, r) => q > 8 && q < 12 && r > 6 && r < 14)).toEqual(['SWITZERLAND', 'AI 2']);
  // One across holds less than half of it.
  expect(await swiss((q, r) => q === 10 && r > 6 && r < 14)).toEqual([]);
});

it('at least half of a name’s letters are on its country’s land, by area and not by points along them', async () => {
  const view = await arenaView('Rome'), far = 0.13;
  for (const [id, name] of [[1, 'AI 2'], [2, 'AI 3']] as const) Object.assign(view.players.find((p) => p.id === id)!, { faction: 'Switzerland', name, team: id });
  // Seven hexes in a row are less tall than two lines at 9 px: by points these had half, and by area 47%.
  view.tiles.forEach((t, i) => { const { q, r } = hexAt(i, view.width); t.owner = r === 10 && q > 6 && q < 14 ? 1 : null; });
  shown(view, {}, mid, far);
  expect(lands.length).toBeGreaterThan(0);
  const own = lands.reduce((sum, l) => sum + (under(view, l, far).get(1) ?? 0), 0);
  expect(own / lands.reduce((sum, l) => sum + widthOf(l.text, l.px) * l.px * TALL, 0)).toBeGreaterThanOrEqual(0.5);
});

it('draws population on a fogged city disc only when population_known is true', async () => {
  const view = await arenaView('Rome');
  const fogKnown = addCity(view, 1, 'Antioch', { q: 8, r: 10 });
  fogKnown.visible = false;
  fogKnown.population = 7;
  fogKnown.population_known = true;
  const fogUnknown = addCity(view, 2, 'Ephesus', { q: 12, r: 10 });
  fogUnknown.visible = false;
  fogUnknown.population = 9;
  fogUnknown.population_known = false;
  shown(view);
  expect(written).toContain('7');
  expect(written).not.toContain('9');
});
