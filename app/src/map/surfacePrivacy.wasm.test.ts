// The 3D map's uploads, built from real saves for every empire. No GPU: a recording renderer accepts whatever it is sent.
import { currentGame } from '../test/currentSave.mjs';
import { guestSave, openRoom } from '../test/onlineGuest';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { gunzipSync } from 'node:zlib';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import type { PlayerView } from '../types';
import { hexAt, hexToPixel, tileIndex } from '../hex';
import { siegePropFor } from '../siegeProps';
import { leaks } from '../test/surfaceAudit';
import { Game } from '../wasm-pkg/legatum.js';
import { HEX_SIZE } from './grid';
import { createMapSurface } from './mapSurface';
import type { RenderInput } from './render';
import { NORMAL } from './stance';
import { tableStandIn } from './tableStandIn';
import { POSE_WIDTH } from './poseWidth';

// The page is drawn by the 2D map's own code, which needs a canvas.
vi.mock('./tablePage', () => ({ TablePage: class { forget() {} update() {} dispose() {} } }));

type Upload = { method: string; args: unknown[] };
const text = (name: string) => currentGame((JSON.parse(gunzipSync(readFileSync(fileURLToPath(new URL(`../../e2e/saves/${name}.current.legatum.gz`, import.meta.url)))).toString('utf8')) as { game: string }).game);
const load = (name: string) => Game.load(text(name));

beforeAll(() => {
  vi.stubGlobal('navigator', { gpu: {} });
  vi.stubGlobal('window', new EventTarget());
  vi.stubGlobal('document', Object.assign(new EventTarget(), { baseURI: 'https://game.test/' }));
});
afterAll(() => vi.unstubAllGlobals());

/** The real packet builders in front of a renderer that places everything, so nothing is hidden by a refusal. It asks for the finer pack of
    every kind of unit in its last picture, and forgets them as another seat's land comes, as the real one does
    (`nothing_is_asked_for_twice_nor_for_the_seat_before` in crates/render/tests/board/close_units.rs), unless it `remembers`. */
async function recorder({ remembers = false } = {}) {
  const uploads: Upload[] = [], asked: string[] = [];
  let near: string[] = [], seat: number | undefined, ready = true;
  const accept: Record<string, (...args: never[]) => unknown> = {
    update: (packet: string) => { const next = (JSON.parse(packet) as { seat: number }).seat; if (next !== seat && !remembers) near = []; seat = next; }, update_shores: () => undefined, update_cities: () => undefined, update_improvements: () => undefined, update_sites: () => undefined, update_landmarks: () => undefined, update_fish: () => undefined, update_caravans: () => undefined, update_roads: () => undefined, update_borders: () => undefined,
    update_units: () => undefined,
    pose_units: (rows: Float32Array) => {
      const units = placed(uploads, 'update_units') as { id: number }[];
      return Uint32Array.from({ length: rows.length / POSE_WIDTH }, (_, i) => units[rows[i * POSE_WIDTH]!]!.id);
    },
    install_ground: () => undefined, packs_wanted: () => [], packs_ahead: () => [], packs_close: () => near, wonders: () => new Uint32Array(), landmarks: () => Uint32Array.from(placed(uploads, 'update_landmarks') as number[][], (r) => r[0]!), get_ready: () => ready, work_sides: () => new Float32Array(), works: () => Uint32Array.from([...placed(uploads, 'update_improvements'), ...placed(uploads, 'update_sites')] as { tile: number }[], (r) => r.tile), towns: () => Uint32Array.from(placed(uploads, 'update_cities') as number[][], (r) => r[0]!), install_pack: () => undefined, install_page: () => undefined,
    draw_view: () => { near = closeKinds(placed(uploads, 'update_units') as { kind: string }[]); return true; }, painting: () => false, ambient: () => 0, rising: () => false, turn_range: () => false, look_away: () => undefined, busy: () => false, free: () => undefined,
  };
  const map = Object.assign(tableStandIn(48, 32), Object.fromEntries(Object.entries(accept).map(([method, run]) => [method, (...args: never[]) => {
    // A packet stands until the next of its kind. The shores come in patches.
    if (/^update|^pose/.test(method)) {
      const old = method === 'update_shores' ? -1 : uploads.findIndex((u) => u.method === method);
      uploads.splice(old < 0 ? uploads.length : old, old < 0 ? 0 : 1, { method, args });
    }
    return run(...args);
  }])));
  const renderer = { default: async () => undefined, open_map: async () => map };
  const surface = await createMapSurface({} as HTMLCanvasElement, () => { throw new Error('lost'); }, new AbortController().signal, { pack: async (name) => { asked.push(name); throw new Error('offline'); }, runtime: { load: async () => renderer as never, wasm: './legatum_map_bg.wasm' } });
  const frame = (view: PlayerView) => ({
    view, cam: { ...hexToPixel(view.cities[0]?.pos ?? view.units[0]!.pos, HEX_SIZE), zoom: 1.25, table: { ...NORMAL, board: surface.board } }, width: 1440, height: 900, dpr: 1, time: 0,
    hover: null, selectedUnit: null, selectedCity: null, path: null, pathAttack: false, pathUnreachable: null, pendingLines: [],
    pendingMarks: new Map(), rangedTiles: null, unitPos: new Map(), unitShift: new Map(), unitMotion: new Map(), ghosts: [],
  }) as unknown as RenderInput;
  /** One frame, for which the board needs longer than there is. The last picture stays up. */
  const begin = (view: PlayerView) => { ready = false; surface.draw(frame(view)); ready = true; };
  const draw = (view: PlayerView) => {
    uploads.splice(0, uploads.length, ...uploads.filter((u) => u.method !== 'update_shores'));
    const input = frame(view);
    // On a busy machine the picture comes the frame after the work.
    expect(surface.draw(input) === 'defer' ? surface.draw(input) : true).toBe(true);
    return { input, uploads: [...uploads] };
  };
  return { draw, begin, asked, dispose: () => surface.dispose() };
}
const closeKinds = (units: { kind: string }[]) => [...new Set(units.map((u) => `unit-${u.kind}-close`))].sort();
const audit = (view: PlayerView, uploads: Upload[]) => uploads.flatMap((u) => leaks(view, u.method, u.args, undefined, undefined, POSE_WIDTH));
const placed = (uploads: Upload[], method: string) => {
  const last = uploads.filter((u) => u.method === method).at(-1);
  return last ? (JSON.parse(last.args[0] as string) as [number, unknown[]])[1] : [];
};

describe.each(['p892-race-panel-t203', 'sidebar-mid-t117', 'p892-fighter-t204-1432'])('uploads of %s', (name) => {
  const views: PlayerView[] = [];
  beforeAll(() => {
    const game = load(name);
    const seats = (JSON.parse(game.view(0)) as PlayerView).players;
    for (const p of seats) if (p.alive) views.push(JSON.parse(game.view(p.id)) as PlayerView);
    game.free();
  });

  it('show each empire only what it sees, and the same renderer keeps nothing of the last one', async () => {
    const map = await recorder();
    let towns = 0, units = 0, land = 0;
    for (const view of views) {
      const { input, uploads } = map.draw(view);
      expect(audit(view, uploads), `player ${view.me}`).toEqual([]);
      // A new view must replace every layer: one that is not sent again would still show the last empire's.
      expect([...new Set(uploads.map((u) => u.method))].sort()).toEqual(expect.arrayContaining(
        ['update', 'update_cities', 'update_improvements', 'update_sites', 'update_landmarks', 'update_fish', 'update_roads', 'update_caravans', 'update_borders', 'update_units', 'pose_units']));
      for (const tile of input.modeledCities ?? []) {
        expect(view.tiles[tile]!.explored, `player ${view.me}: tile ${tile} counted as drawn`).toBe(true);
      }
      towns += input.modeledCities?.size ?? 0; land += input.modeledImprovements?.size ?? 0; units += input.modeledUnits?.size ?? 0;
    }
    expect(Math.min(towns, units, land), 'the save exercises towns, units and land').toBeGreaterThan(0);
    map.dispose();
  });

  it('place nothing but the towns and works last seen on tiles that have gone dark, whatever the view still lists there', async () => {
    const map = await recorder();
    let works = 0;
    for (const view of views) {
      const dark = { ...view, tiles: view.tiles.map((t) => ({ ...t, visible: false })) };
      const { uploads } = map.draw(dark);
      expect(audit(dark, uploads), `player ${view.me}`).toEqual([]);
      for (const { method } of uploads) if (method === 'update_units') expect(placed(uploads, method), `player ${view.me}: ${method}`).toEqual([]);
      works += placed(uploads, 'update_improvements').length;
    }
    expect(works).toBeGreaterThan(0);
    map.dispose();
  });

  it('name the natural wonders an empire has explored, and say nothing of the others', async () => {
    const map = await recorder();
    // Every wonder any empire knows, against what each one is told. The land packet is the only one with a word for them.
    const all = new Map(views.flatMap((v) => v.tiles.flatMap((t, i) => t.wonder ? [[i, t.wonder] as const] : [])));
    let named = 0, untold = 0;
    for (const view of views) {
      const packet = map.draw(view).uploads.find((u) => u.method === 'update')!.args[0] as string, sent = JSON.parse(packet) as { tiles: unknown[]; wonders?: [number, string][] };
      expect(sent.wonders ?? [], `player ${view.me}`).toEqual([...all].filter(([i]) => view.tiles[i]!.explored).sort(([a], [b]) => a - b));
      for (const [i, wonder] of all) {
        if (view.tiles[i]!.explored) { named++; continue; }
        untold++;
        expect(packet, `player ${view.me} has not found ${wonder}`).not.toContain(wonder);
        expect(sent.tiles[i]).toBeNull();
        expect(leaks(view, 'update', [JSON.stringify({ ...sent, wonders: [...sent.wonders ?? [], [i, wonder]] })])).toHaveLength(1);
      }
    }
    expect(Math.min(named, untold), 'the save has wonders found and not found').toBeGreaterThan(0);
    map.dispose();
  });

  it("asks for finer models only of units the seat sees, also as a failed download is tried again between two seats", async () => {
    vi.spyOn(console, 'warn').mockImplementation(() => {});
    let others = 0;
    // The page asks for nothing before the new seat's first picture, even if the renderer still named what the last seat saw.
    for (const remembers of [false, true]) {
      const map = await recorder({ remembers });
      let last: string[] = [];
      for (const view of views) {
        const own = closeKinds(view.units.filter((u) => view.tiles[tileIndex(u.pos, view.width, view.height)]!.visible));
        // The next seat's land is in and its picture is not, and the network comes back.
        map.begin(view);
        map.asked.length = 0;
        window.dispatchEvent(new Event('online'));
        expect(map.asked, `player ${view.me}, before its picture`).toEqual([]);
        map.draw(view);
        window.dispatchEvent(new Event('online'));
        expect(map.asked.filter((name) => !own.includes(name)), `player ${view.me}`).toEqual([]);
        if (own.length) expect(map.asked.length, `player ${view.me}`).toBeGreaterThan(0);
        others += last.filter((name) => !own.includes(name)).length;
        last = own;
        // It fails.
        await new Promise<void>((done) => { setImmediate(done); });
      }
      map.dispose();
    }
    expect(others, 'one seat sees units that the next does not').toBeGreaterThan(0);
  });

  it('sends mineral deposits only on explored tiles, never leaking unexplored ores', async () => {
    const map = await recorder();
    const minerals = new Set(['Stone', 'Copper', 'Iron', 'Coal', 'Niter', 'Silicon']);
    // Ground truth across all seats for explored vs unexplored deposit tiles.
    const allDeposits = new Map<number, string>();
    for (const v of views) {
      v.tiles.forEach((t, i) => {
        if (t.resource && minerals.has(t.resource)) allDeposits.set(i, t.resource);
      });
    }
    let shown = 0, hiddenUnexplored = 0;
    for (const view of views) {
      const packet = map.draw(view).uploads.find((u) => u.method === 'update')!.args[0] as string;
      const sent = JSON.parse(packet) as { tiles: unknown[]; resources?: [number, string][] };
      const expected = view.tiles.flatMap((t, i) => t.explored && t.resource && minerals.has(t.resource) ? [[i, t.resource] as const] : []);
      expect(sent.resources ?? [], `player ${view.me}`).toEqual(expected);
      for (const [i, res] of allDeposits) {
        const t = view.tiles[i]!;
        if (t.explored && t.resource === res) { shown++; continue; }
        if (!t.explored) hiddenUnexplored++;
        expect(sent.resources ?? [], `player ${view.me} must not see ${res} on tile ${i}`).not.toContainEqual([i, res]);
        const forged: [number, string][] = [...sent.resources ?? [], [i, res] as [number, string]].sort((a, b) => a[0] - b[0]);
        expect(leaks(view, 'update', [JSON.stringify({ ...sent, resources: forged })])).toHaveLength(1);
      }
    }
    expect(shown, 'save exercises visible mineral deposits').toBeGreaterThan(0);
    expect(hiddenUnexplored, 'save exercises unexplored mineral deposits').toBeGreaterThan(0);
    map.dispose();
  });

  it('moves a river only when a town is founded or first known, never when it grows, changes hands or gets walls', async () => {
    const map = await recorder(), view = views.find((v) => v.cities.length)!;
    map.draw(view);
    const shores = (cities: PlayerView['cities']) => map.draw({ ...view, cities }).uploads.filter((u) => u.method === 'update_shores');
    const [first, ...rest] = view.cities;
    expect(shores([{ ...first!, population: first!.population + 9 }, ...rest])).toEqual([]);
    expect(shores([{ ...first!, owner: view.players.find((p) => p.id !== first!.owner)!.id }, ...rest])).toEqual([]);
    expect(shores([{ ...first!, walls: !first!.walls, walls_level: 3 }, ...rest])).toEqual([]);
    expect(shores([...rest, first!])).toEqual([]);
    // Beside a river it does move for a town that was not there before.
    const river = view.tiles.findIndex((t, i) => t.explored && t.river && !view.cities.some((c) => tileIndex(c.pos, view.width, view.height) === i));
    const patches = river < 0 ? [] : shores([...view.cities, { ...first!, id: 9999, pos: hexAt(river, view.width) }]);
    if (river >= 0) expect(patches.length).toBeGreaterThan(0);
    map.dispose();
  });

  it("sends the siege gear of each unit in sight as the 2D map draws it, and a rival's from its public era", async () => {
    const map = await recorder();
    let gear = 0;
    for (const real of views) {
      // Every unit with Siege, so that each kind and each rival is asked about.
      const view = { ...real, units: real.units.map((u) => ({ ...u, siege: u.military })) };
      const { uploads } = map.draw(view), sent = placed(uploads, 'update_units') as { id: number; gear?: string }[];
      expect(audit(view, uploads), `player ${view.me}`).toEqual([]);
      for (const row of sent) {
        const unit = view.units.find((u) => u.id === row.id);
        expect(row.gear, `unit ${row.id} for player ${view.me}`).toBe(unit ? siegePropFor(view, unit) ?? undefined : undefined);
        gear += row.gear ? 1 : 0;
      }
    }
    expect(gear).toBeGreaterThan(0);
    map.dispose();
  });

  it('would be caught showing the previous empire', async () => {
    const map = await recorder();
    const [first, second] = views;
    const { uploads } = map.draw(first!);
    expect(uploads.filter((u) => u.method === 'update_shores').flatMap((u) => leaks(second!, u.method, u.args)).length, 'its shores').toBeGreaterThan(0);
    // The seat number alone never decides it: an observer's whole-map view has the same number as player zero's.
    expect(audit({ ...second!, me: first!.me }, uploads).length).toBeGreaterThan(0);
    map.dispose();
  });

  // Remembered city health always stays as last seen; population stays as last seen unless Printing Press reveals a met empire's live population (`population_known`).
  it('stay the same when a city out of sight grows and falls in health', async () => {
    const map = await recorder(), save = text(name);
    let hidden = 0;
    for (const view of views) {
      const far = view.cities.filter((c) => !c.visible), { uploads } = map.draw(view);
      if (!far.length) continue;
      // Edited as text: a save holds whole numbers too long for JavaScript.
      // Health never leaks through fog; population only updates when Printing Press makes it live (`population_known`).
      const changed = far.reduce((s, { id, population_known }) => {
        const from = s.indexOf(`"${id}":{`, s.indexOf('"cities":{'));
        const next = population_known
          ? s.slice(from).replace(/"hp":\d+/, '"hp":1')
          : s.slice(from).replace(/"population":(\d+)/, (_, n: string) => `"population":${+n + 9}`).replace(/"hp":\d+/, '"hp":1');
        return s.slice(0, from) + next;
      }, save);
      const game = Game.load(changed), other = JSON.parse(game.view(view.me)) as PlayerView;
      game.free();
      expect(placed(map.draw(other).uploads, 'update_cities'), `player ${view.me}`).toEqual(placed(uploads, 'update_cities'));
      const real = JSON.parse(changed) as { cities: Record<string, { population: number; hp: number }> };
      hidden += far.filter((c) => real.cities[c.id]!.hp === 1 && (c.population_known || real.cities[c.id]!.population >= c.population + 9)).length;
    }
    expect(hidden).toBeGreaterThan(0);
    map.dispose();
  });

  it('the check finds one tile, town or unit slipped in', async () => {
    const map = await recorder();
    const view = views[0]!;
    const { uploads } = map.draw(view);
    const last = (method: string) => uploads.filter((u) => u.method === method).at(-1)!;
    const at = (p: { q: number; r: number }) => tileIndex(p, view.width, view.height);
    const [town] = placed(uploads, 'update_cities') as [number, number, number, number, string | null, number, number, number, number[], number][];
    const towns = (field: number, value: unknown, v = view) => leaks(v, 'update_cities', [JSON.stringify([v.me, [town!.map((x, i) => i === field ? value : x)]])]);
    expect(towns(6, town![6])).toEqual([]);
    for (const [field, value] of [[0, town![0] + 1], [1, 9999], [2, town![2] ? 0 : 3], [3, 12], [4, 'Nobody'], [5, town![5] ? 0 : 1], [7, town![7] ? 0 : 1], [9, town![9] + 1]] as const) expect(towns(field, value), `field ${field}`).toHaveLength(1);
    expect(towns(6, 0, { ...view, tiles: view.tiles.map((t, i) => i === town![0] ? { ...t, explored: false } : t) })).toHaveLength(1);
    const dark = view.tiles.findIndex((t) => !t.explored), fog = view.tiles.findIndex((t) => t.explored && !t.visible);
    const terrain = JSON.parse(last('update').args[0] as string) as { tiles: unknown[] };
    const edit = (tile: number, value: unknown) => JSON.stringify({ ...terrain, tiles: terrain.tiles.map((t, i) => i === tile ? value : t) });
    expect(leaks(view, 'update', [edit(dark, ['Plains', false, 0])])).toHaveLength(1);
    expect(leaks(view, 'update', [edit(fog, [view.tiles[fog]!.terrain, true, view.tiles[fog]!.river ?? 0])])).toHaveLength(1);
    const own = view.units.find((u) => u.owner === view.me)!;
    const units = (v: PlayerView, id: number, more = {}) => leaks(v, 'update_units', [JSON.stringify([v.me, [{ id, kind: own.kind, faction: null, ...more }]])]);
    const people = view.players.find((p) => p.id === view.me)!.faction;
    expect(units(view, own.id, { faction: people })).toEqual([]);
    expect(units(view, own.id, { faction: view.players.find((p) => p.faction !== people)!.faction })).toHaveLength(1);
    const roads = Uint8Array.from(last('update_roads').args[0] as Uint8Array);
    roads[dark] = 1;
    expect(leaks(view, 'update_roads', [roads])).toHaveLength(1);
    const sides = Uint8Array.from(last('update_borders').args[0] as Uint8Array);
    sides[dark] = 1;
    expect(leaks(view, 'update_borders', [sides])).toHaveLength(1);
    const pose = Float32Array.from({ length: POSE_WIDTH }, (_, i) => i === 1 ? fog : 0);
    expect(leaks(view, 'pose_units', [pose], undefined, undefined, POSE_WIDTH)).toHaveLength(1);
    expect(units(view, own.id)).toEqual([]);
    expect(units(view, 0xffffffff)).toHaveLength(1);
    const armed = (v: PlayerView, siege: boolean) => ({ ...v, units: v.units.map((u) => ({ ...u, siege })) });
    expect(units(armed(view, true), own.id, { gear: 'ladders' })).toEqual([]);
    expect(units(armed(view, false), own.id, { gear: 'ladders' })).toHaveLength(1);
    // A rival's gear follows its public era: a siege tower beside a unit of the Classical era would give its technologies away.
    const rival = { ...armed(view, true), me: view.players.find((p) => p.id !== view.me)!.id }, early = (era: number) => ({ ...rival, players: rival.players.map((p) => ({ ...p, era })) });
    const theirs = (v: PlayerView, gear: string) => units(v, own.id, { gear }).filter((l) => l.includes(gear));
    expect(theirs(early(2), 'ladders')).toEqual([]);
    expect(theirs(early(3), 'siege-tower')).toEqual([]);
    expect(theirs(early(2), 'siege-tower')).toHaveLength(1);
    expect(units({ ...view, tiles: view.tiles.map((t, i) => i === at(own.pos) ? { ...t, visible: false } : t) }, own.id)).toHaveLength(1);
    expect(leaks(view, 'update_improvements', [JSON.stringify([view.me, [{ tile: fog, kind: 'Farm' }]])])).toHaveLength(1);
    const works = (site: object, t: object) => leaks({ ...view, tiles: view.tiles.map((u, i) => i === fog ? { ...u, improvement: { kind: 'Farm', ...t } as typeof u.improvement } : u) },
      'update_improvements', [JSON.stringify([view.me, [{ tile: fog, kind: 'Farm', upgraded: false, pillaged: false, ...site }]])]);
    expect(works({}, {})).toEqual([]);
    const sites = (kind: string, t: object) => leaks({ ...view, barbarian_camps: [], tiles: view.tiles.map((u, i) => i === fog ? { ...u, ...t } : u) },
      'update_sites', [JSON.stringify([view.me, [{ tile: fog, kind }]])]);
    expect(sites('Ruin', { ruin: true })).toEqual([]);
    for (const [kind, t] of [['Ruin', { ruin: false }], ['Ruin', { ruin: true, explored: false }], ['Camp', { ruin: true }]] as const) expect(sites(kind, t)).toHaveLength(1);
    for (const [site, t] of [[{ upgraded: true }, {}], [{ kind: 'Mine' }, {}], [{}, { pillaged: true }], [{ pillaged: true }, {}]]) expect(works(site!, t!)).toHaveLength(1);
    map.dispose();
  });
});

// No checked-in save holds Fish, so this one is given some before the engine loads it: the views are the engine's own.
it('sends each empire the Fish it has in sight, and none that it remembers or has not found', async () => {
  const save = JSON.parse(text('p892-race-panel-t203')) as { map: { tiles: { terrain: string; resource: string | null }[] } };
  save.map.tiles.forEach((t) => { if (t.terrain === 'Coast') t.resource = 'Fish'; });
  const game = Game.load(JSON.stringify(save));
  const seats = (JSON.parse(game.view(0)) as PlayerView).players.filter((p) => p.alive);
  const views = seats.map((p) => JSON.parse(game.view(p.id)) as PlayerView);
  game.free();
  const map = await recorder(), sent: number[][] = [];
  let remembered = 0, hidden = 0;
  for (const view of views) {
    const { uploads } = map.draw(view), fish = placed(uploads, 'update_fish') as number[];
    expect(audit(view, uploads), `player ${view.me}`).toEqual([]);
    const real = save.map.tiles.flatMap((t, i) => t.resource === 'Fish' ? [i] : []);
    expect(fish, `player ${view.me}`).toEqual(real.filter((i) => view.tiles[i]!.explored && view.tiles[i]!.visible));
    const slip = (i: number) => leaks(view, 'update_fish', [JSON.stringify([view.me, [i]])]);
    const past = real.filter((i) => view.tiles[i]!.explored && !view.tiles[i]!.visible), dark = real.filter((i) => !view.tiles[i]!.explored);
    for (const i of [past[0], dark[0]]) if (i !== undefined) expect(slip(i), `tile ${i} for player ${view.me}`).not.toEqual([]);
    remembered += past.length; hidden += dark.length;
    sent.push(fish);
  }
  expect(sent.filter((f) => f.length).length, 'empires with Fish in sight').toBeGreaterThan(1);
  expect(Math.min(remembered, hidden), 'Fish remembered and Fish not found').toBeGreaterThan(0);
  // The next empire in the same renderer gets its own list, and the last one's would be caught.
  const [a, b] = sent.flatMap((f, i) => sent.flatMap((g, j) => g.length && f.some((t) => !g.includes(t)) ? [[i, j]] : []))[0] as [number, number];
  map.draw(views[a]!);
  const after = map.draw(views[b]!).uploads;
  expect(placed(after, 'update_fish')).toEqual(sent[b]);
  expect(leaks(views[b]!, 'update_fish', [JSON.stringify([views[b]!.me, sent[a]])])).not.toEqual([]);
  // Out of sight, the same tiles send nothing.
  const dark = { ...views[b]!, tiles: views[b]!.tiles.map((t) => ({ ...t, visible: false })) };
  expect(placed(map.draw(dark).uploads, 'update_fish')).toEqual([]);
  map.dispose();
});

/** Edit specific tile objects and player 0's tech list inside a raw save string without touching 64-bit integer seeds elsewhere. */
function stageSave(save: string, tileEdits: Map<number, string | null>, p0Techs: string[]): string {
  // Replace player 0's techs array (first `"techs":[...]` in the save).
  let out = save.replace(/"techs":\[[^\]]*\]/, `"techs":${JSON.stringify(p0Techs)}`);
  if (tileEdits.size === 0) return out;
  const marker = '"tiles":[';
  const start = out.indexOf(marker);
  if (start < 0) throw new Error('map.tiles not found');
  let pos = start + marker.length;
  let idx = 0;
  const pieces: string[] = [out.slice(0, pos)];
  let cursor = pos;
  while (pos < out.length && out[pos] !== ']') {
    const objStart = pos;
    let depth = 0, inStr = false, esc = false;
    while (pos < out.length) {
      const ch = out[pos]!;
      if (inStr) {
        if (esc) esc = false;
        else if (ch === '\\') esc = true;
        else if (ch === '"') inStr = false;
      } else if (ch === '"') {
        inStr = true;
      } else if (ch === '{') {
        depth++;
      } else if (ch === '}') {
        depth--;
        if (depth === 0) { pos++; break; }
      }
      pos++;
    }
    const edit = tileEdits.get(idx);
    if (edit !== undefined) {
      const tileObj = JSON.parse(out.slice(objStart, pos)) as Record<string, unknown>;
      if (edit === null) delete tileObj.resource;
      else tileObj.resource = edit;
      pieces.push(out.slice(cursor, objStart), JSON.stringify(tileObj));
      cursor = pos;
    }
    idx++;
    if (out[pos] === ',') pos++;
  }
  pieces.push(out.slice(cursor));
  return pieces.join('');
}

describe('staged strategic mineral tech-reveal privacy', () => {
  it('hides strategic deposits on explored tiles until their revealing tech is researched, matching an empty twin beforehand', async () => {
    const raw = text('sidebar-mid-t117');
    const parsed = JSON.parse(raw) as { players: { techs: string[] }[]; map: { tiles: { terrain: string; resource?: string | null; improvement?: unknown; city?: unknown; wonder?: unknown }[] } };
    const baseGame = Game.load(raw);
    const baseView = JSON.parse(baseGame.view(0)) as PlayerView;
    baseGame.free();

    const pickExplored = (terrain: string, used: Set<number>) => {
      const i = baseView.tiles.findIndex((t, idx) =>
        !used.has(idx) && t.explored && t.terrain === terrain && !t.resource && !t.wonder && !t.improvement && !parsed.map.tiles[idx]?.resource && !parsed.map.tiles[idx]?.city);
      expect(i, `explored empty ${terrain} tile`).toBeGreaterThanOrEqual(0);
      used.add(i);
      return i;
    };

    const used = new Set<number>();
    const staged: { tile: number; resource: string; tech: string; terrain: string }[] = [
      { tile: pickExplored('Hills', used), resource: 'Iron', tech: 'IronWorking', terrain: 'Hills' },
      { tile: pickExplored('Forest', used), resource: 'Coal', tech: 'Industrialization', terrain: 'Forest' },
      { tile: pickExplored('Hills', used), resource: 'Coal', tech: 'Industrialization', terrain: 'Hills' },
      { tile: pickExplored('Plains', used), resource: 'Niter', tech: 'Gunpowder', terrain: 'Plains' },
      { tile: pickExplored('Hills', used), resource: 'Silicon', tech: 'AutonomousSystems', terrain: 'Hills' },
    ];
    const revealTechs = new Set(staged.map((s) => s.tech));
    const preTechs = parsed.players[0]!.techs.filter((t) => !revealTechs.has(t));
    const postTechs = [...preTechs, ...revealTechs];

    const emptyEdits = new Map<number, string | null>(staged.map((s) => [s.tile, null]));
    const fullEdits = new Map<number, string | null>(staged.map((s) => [s.tile, s.resource]));

    const loadView = (save: string) => {
      const g = Game.load(save);
      try { return JSON.parse(g.view(0)) as PlayerView; }
      finally { g.free(); }
    };

    const viewEmpty = loadView(stageSave(raw, emptyEdits, preTechs));
    const viewPreTech = loadView(stageSave(raw, fullEdits, preTechs));
    const viewPostTech = loadView(stageSave(raw, fullEdits, postTechs));

    // Fresh recorders compare every upload byte-for-byte between the empty twin and the pre-tech staged save.
    const recEmpty = await recorder();
    const recPre = await recorder();
    const recPost = await recorder();
    try {
      const upEmpty = recEmpty.draw(viewEmpty).uploads;
      const upPre = recPre.draw(viewPreTech).uploads;
      const upPost = recPost.draw(viewPostTech).uploads;

      expect(audit(viewPreTech, upPre)).toEqual([]);
      expect(audit(viewPostTech, upPost)).toEqual([]);

      // Exact upload parity (method order + bytes) with the empty twin before research.
      const serialize = (u: Upload) => ({
        method: u.method,
        args: u.args.map((a) => ArrayBuffer.isView(a) ? Array.from(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)) : a),
      });
      expect(upPre.map(serialize)).toEqual(upEmpty.map(serialize));

      const preUpdate = JSON.parse(upPre.find((u) => u.method === 'update')!.args[0] as string) as { resources?: [number, string][] };
      const postUpdate = JSON.parse(upPost.find((u) => u.method === 'update')!.args[0] as string) as { resources?: [number, string][] };

      let hiddenBeforeResearch = 0;
      let revealedAfterResearch = 0;
      for (const { tile, resource, tech, terrain } of staged) {
        // Before research: absent from core view AND absent from 3D packet, and leaks() rejects forging it.
        expect(viewPreTech.tiles[tile]!.explored, `${resource}@${terrain} must be explored`).toBe(true);
        expect(viewPreTech.tiles[tile]!.resource, `${resource}@${terrain} hidden before ${tech}`).toBeFalsy();
        expect(preUpdate.resources ?? [], `${resource}@${terrain} omitted before ${tech}`).not.toContainEqual([tile, resource]);
        const forged: [number, string][] = [...preUpdate.resources ?? [], [tile, resource] as [number, string]].sort((a, b) => a[0] - b[0]);
        expect(leaks(viewPreTech, 'update', [JSON.stringify({ ...preUpdate, resources: forged })])).toHaveLength(1);
        hiddenBeforeResearch++;

        // After research: present in core view AND present in 3D resources packet on that exact tile.
        expect(viewPostTech.tiles[tile]!.resource, `${resource}@${terrain} revealed by ${tech}`).toBe(resource);
        expect(postUpdate.resources ?? [], `${resource}@${terrain} sent after ${tech}`).toContainEqual([tile, resource]);
        revealedAfterResearch++;
      }

      expect(hiddenBeforeResearch).toBe(staged.length);
      expect(revealedAfterResearch).toBe(staged.length);
    } finally {
      recEmpty.dispose();
      recPre.dispose();
      recPost.dispose();
    }
  });
});

// An online guest's browser is not sent the facts of empires it has not met (issue 4185).
it('draws the same map for an online guest as if it were sent everything', async () => {
  const guest = 4, save = guestSave('sidebar-mid-t119', guest, true);
  const [told, all] = [false, true].map((local) => { const room = openRoom(save, guest, local); room.free(); return room.first; }) as [PlayerView, PlayerView];
  const unmet = new Set(told.players.filter((p) => p.unmet).map((p) => p.id));
  expect(told.cities.some((c) => unmet.has(c.owner)), 'a grey city is on the map').toBe(true);
  const uploads = async (view: PlayerView) => { const map = await recorder(), sent = map.draw(view).uploads; map.dispose(); return sent; };
  expect(await uploads(told)).toEqual(await uploads(all));
});
