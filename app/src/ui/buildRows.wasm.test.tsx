// @vitest-environment happy-dom
// The build list as a player reads it (#4777): every building row of every people carries the engine's own number for this city,
// with Industry on as in a new game and off as in an old one.
import { existsSync } from 'node:fs';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { BUILDING_KINDS, FACTIONS, RULES, TECHS, TECH_ERA, availableToPlayer, isGreatWork, isWorkshopLine, itemKey, treeTechs } from '../data';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { marketState } from '../test/marketState';
import { eightCities } from '../test/revenueOfficeFixture';
import type { BuildingKind, Faction, Order, PlayerView, TechId } from '../types';
import { WasmClient } from '../wasmClient';
import { advisorWhy } from './advisorModel';
import { CityPanel } from './CityPanel';
import { YIELD_KEYS, YIELD_LABEL } from './yieldKeys';

const available = existsSync('src/wasm-pkg/legatum.js');
let core: WasmClient, eight: ReturnType<typeof eightCities> | undefined;
let panel: HTMLDivElement, root: Root;

/** What the city has, so that each building of every line is offered once. */
const STANDING: BuildingKind[][] = [[], ['Walls', 'Granary', 'Workshop', 'Market', 'Library'], ['Walls', 'Forge', 'Mill', 'Bank', 'University'],
  ['Walls', 'Factory', 'Supermarket', 'StockExchange', 'ResearchLab', 'FertilizerWorks', 'MunitionsWorks', 'Roadworks']];

function view(faction: Faction, industry: boolean, buildings: BuildingKind[], road: boolean, researched = true, science_conversion = 'Gold', population = 8, every?: BuildingKind[]): { view: PlayerView; id: number } {
  const { fixture: f, noOffice: id } = structuredClone(eight ??= eightCities());
  f.players[0].faction = f.setup.players[0].faction = faction;
  if (faction === 'Byzantium') f.players[1].faction = f.setup.players[1].faction = 'India';
  Object.assign(f.setup, { industry, rule_experiments: { ...f.setup.rule_experiments, industry } });
  const leftOut: readonly string[] = industry ? RULES.industry.techsLeftOut : RULES.techsLeftOut;
  f.players[0].techs = !researched ? [] : treeTechs(industry).filter((t: TechId) => !leftOut.includes(t));
  Object.assign(f.players[0], { science_conversion });
  const city = f.cities.find((c) => c.id === id)!;
  Object.assign(city, { population, buildings: [...buildings] });
  if (every) for (const c of f.cities.filter((c) => c.owner === 0)) Object.assign(c, { population, buildings: [...every] });
  if (road) { f.road = f.terrain.map((t) => (t === 'Ocean' ? 0 : 127)); f.roaded = true; }
  core.load(coreFixture(f));
  return { view: core.view(0), id };
}

/** `changes`: each yield in the details' table, its change and what the sources under it add up to. */
type Row = { row: string; details: string[]; note: string; sources: string[]; changes: Record<string, { change: number; sources: number }> };
const number = (text: string) => Number(text.replace('−', '-').replace('+', ''));
function tableOf(tip: ParentNode): Row['changes'] {
  const out: Row['changes'] = {};
  let last: { change: number; sources: number } | undefined;
  for (const r of tip.querySelectorAll('.yields-after .bd-row')) {
    const [name, value] = [...r.children].map((x) => x.textContent!.trim());
    if (!r.classList.contains('bd-part')) { const [now, after] = value.split(' → ').map(number); out[name] = last = { change: after - now, sources: 0 }; }
    else if (!name.startsWith('Left over')) last!.sources += number(value);
  }
  return out;
}

function showCity(v: PlayerView, id: number, orders: Order[] = []) {
  useGame.setState({ views: [v], humans: [0], orders: [orders], errors: [[]], seat: 0 });
  act(() => root.render(null)); // closes the details left open
  act(() => root.render(<CityPanel city={v.cities.find((c) => c.id === id)!} view={v} />));
}

/** Every building's row and its opened details, as the player reads them. */
function read(v: PlayerView, id: number, orders: Order[] = []): Map<string, Row> {
  showCity(v, id, orders);
  const out = new Map<string, Row>();
  for (const row of panel.querySelectorAll('.production-choice[data-item^="b:"]')) {
    act(() => row.querySelector<HTMLElement>('[data-tip-info]')!.click());
    const tip = document.querySelector('.tip-bubble:not([hidden])')!, lines = [...tip.querySelectorAll('p')].map((p) => p.textContent!);
    out.set(row.getAttribute('data-item')!.split(':')[1], { row: row.querySelector('.prod-effect')?.textContent ?? '', details: lines, note: tip.querySelector('.bd-note')?.textContent ?? '', sources: [...tip.querySelectorAll('.yields-after .bd-part')].map((r) => r.textContent!.trim()), changes: tableOf(tip) });
  }
  return out;
}

/** Every open row gives the engine's number for this city, and so does the advisor. Returns the buildings that add something. */
function checkNumbers(v: PlayerView, id: number, rows: ReturnType<typeof read>, road: boolean): BuildingKind[] {
  const city = v.cities.find((c) => c.id === id)!, faction = v.players.find((p) => p.id === 0)!.faction, checked: BuildingKind[] = [];
  for (const o of city.detail!.options) {
    if (o.item.kind !== 'Building' || !o.gain || o.gain.walls) continue;
    const b = o.item.building, gain = o.gain.total, { row: line, details, changes } = rows.get(b)!;
    const why = advisorWhy({ type: 'SetProduction', city: id, item: o.item }, v, city);
    if (o.gain.new_walls) {
      const { strength, health } = o.gain.new_walls;
      for (const text of [line, details[0], why]) expect(text).toContain(`+${strength} city strength and ${health} Walls health`);
      continue;
    }
    expect(/about (\d+) Food a turn from sharing/.exec(details.join(' '))?.[1] ?? '0', b).toBe(String(o.gain.road_food ?? 0));
    const said = Object.fromEntries(YIELD_KEYS.map((k) => [k, [...line.matchAll(new RegExp(`([+−])(\\d+) ${YIELD_LABEL[k]}`, 'g'))]
      .reduce((n, m) => n + (m[1] === '+' ? 1 : -1) * Number(m[2]), 0)]));
    for (const m of line.matchAll(/[Ww]ins back ([^.·;]+)/g)) for (const k of YIELD_KEYS) said[k] += Number(new RegExp(`(\\d+) ${YIELD_LABEL[k]}`).exec(m[1])?.[1] ?? 0);
    expect(said, `${b}, road ${road}: ${line}`).toEqual({ food: gain.food, production: gain.production, gold: gain.gold, science: gain.science });
    // The details of a building that a technology unlocks give the same change, and the sources they name add up to it.
    const table = o.gain.after ?? v.research.unlocks.find((u) => u.item.kind === 'Building' && u.item.building === b)?.cities?.some((c) => c.city === id);
    if (table) expect(changes, `${b}, road ${road}`).toEqual(Object.fromEntries(YIELD_KEYS.filter((k) => gain[k]).map((k) => [YIELD_LABEL[k], { change: gain[k], sources: gain[k] }])));
    if (gain.food && o.gain.shares_food) expect(line).toContain('before Food is shared');
    if (!(faction === 'Egypt' && isWorkshopLine(b))) for (const k of YIELD_KEYS) if (gain[k]) expect(why, `${b}: ${why}`).toContain(`${Math.abs(gain[k])} ${YIELD_LABEL[k]}`);
    if (YIELD_KEYS.some((k) => gain[k])) checked.push(b);
  }
  return checked;
}

/** What is wrong with a row's words: a long line, or an amount or a phrase said twice. */
function badWords(b: string, { row, details }: Row): string[] {
  const wrong = [row, details[0] ?? 'no details. '.repeat(3), ...details].filter((line) => line.split(/\s+/).length > 25 || (line.match(/[.!?](\s|$)/g) ?? []).length > 2).map((line) => `${b} too long: ${line}`);
  // What a people's version differs by from the standard one is a difference, not an amount again. Nor is what all
  // cities gain from sharing, which can equal this city's own Food.
  const said = details.map((l) => (/^(vs|Same as) /.test(l) ? l.replace(/[+−]\d+ (Food|Production|Gold|Science)/g, '') : l.replace(/ make \d+ Gold less than/, '').replace(/about \d+ Food a turn from sharing/, '')));
  for (const text of [row, said.join(' ')]) {
    const facts = [...(text.match(/\d+%? (?!to )\p{L}+/gu) ?? []), ...text.split(/[.;·] ?/).map((x) => x.trim().toLowerCase()).filter(Boolean)];
    for (const fact of new Set(facts.filter((x, i) => facts.indexOf(x) !== i))) wrong.push(`${b} says "${fact}" twice: ${text}`);
  }
  return wrong;
}

describe.skipIf(!available)('a build row says what the engine says', () => {
  beforeAll(async () => { core = new WasmClient((await import(/* @vite-ignore */ '../wasm-pkg/legatum.js' as string)).Game); });
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    useGame.setState(useGame.getInitialState(), true);
    root = createRoot(panel = document.body.appendChild(document.createElement('div')));
  });
  // React frees a closed panel only once the test pauses. Without that the 90 panels here fill the worker's memory.
  afterEach(async () => { act(() => root.unmount()); panel.remove(); await new Promise((done) => setTimeout(done, 50)); vi.unstubAllGlobals(); });

  it('compares the Coal Mine and Workshop in Piraeus beside the Giant’s Causeway', () => {
    const f = marketState({ faction: 'Athens', techs: ['Irrigation', 'BronzeWorking', 'Mining', 'Currency', 'Writing', 'IronWorking', 'MilitaryEngineering'] });
    Object.assign(f.cities[0]!, { population: 1, buildings: [], isCapital: false });
    const tiles = f.tileCity.flatMap((id, i) => id === 0 ? [i] : []);
    f.wonder = f.terrain.map(() => null);
    for (const [j, i] of tiles.entries()) {
      f.terrain[i] = [0, 2, 5].includes(j) ? 'Hills' : 'Forest';
      f.resource![i] = j === 4 ? 'Coal' : null;
      if (j === 5) f.wonder[i] = 'GiantsCauseway';
    }
    const check = (production: number, mine: number | null, workshop: number | null) => {
      core.load(coreFixture(f));
      const v = core.view(0), d = v.cities.find((c) => c.id === 0)!.detail!;
      expect(d.idle_yields!.total.production).toBe(production);
      if (workshop) expect(d.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Workshop')?.gain?.total.production).toBe(workshop);
      if (!mine) return;
      expect(d.options.find((o) => o.improvement?.resource === 'Coal')?.gain?.total.production).toBe(mine);
      showCity(v, 0);
      const row = panel.querySelector('.production-choice[data-item^="i:Mine:"]:not([data-terrain-place])')!;
      const promise = `+${mine} Production and +1 Coal a turn`;
      expect(row.querySelector('.prod-effect')!.textContent).toBe(promise);
      act(() => row.querySelector<HTMLElement>('[data-tip-info]')!.click());
      const details = document.querySelector('.tip-bubble:not([hidden])')!.textContent!;
      expect(details).toContain(promise);
      expect(details.includes('The tile itself gives +3 Production.')).toBe(mine !== 3);
    };
    check(19, 4, 3);
    f.cities[0]!.buildings = ['Workshop'];
    check(22, 3, null);
    f.cities[0]!.buildings = [];
    f.improved = f.terrain.map((_, i) => Number(i === tiles[4]));
    check(23, null, 2);
    f.improved = undefined;
    f.wonder = undefined;
    check(15, 3, 2);
  });

  it('counts a repair, a replaced Farm and Egypt’s Coal in the city’s own yields', () => {
    const f = marketState({ faction: 'Athens', techs: ['Mining', 'IronWorking'] });
    const tile = f.resource!.indexOf('Iron');
    for (const [i, id] of f.tileCity.entries()) if (id === 0 && i !== tile) f.terrain[i] = 'Hills';
    f.resource![tile] = 'Coal';
    f.improved = f.terrain.map((_, i) => Number(i === tile));
    f.land = f.terrain.map(() => ({}));
    const mine = () => {
      core.load(coreFixture(f));
      const v = core.view(0), d = v.cities.find((c) => c.id === 0)!.detail!;
      const option = d.options.find((o) => o.improvement?.resource === f.resource![tile])!;
      return { v, option };
    };
    f.land[tile] = { pillaged: true };
    const repair = mine().option;
    expect(repair.improvement!.repair).toBe(true);
    expect(repair.gain!.total.production).toBe(3);
    f.land[tile] = { terrain_improvement: 'Farm' };
    const replacement = mine();
    expect(replacement.option.gain!.total).toMatchObject({ production: 3, food: -1 });
    showCity(replacement.v, 0);
    const change = panel.querySelector('[data-item^="i:Mine:"]:not([data-terrain-place])')!;
    expect(change.querySelector('.prod-effect')!.textContent).toMatch(/[−-]1 Food, \+3 Production/);
    act(() => change.querySelector<HTMLElement>('[data-tip-info]')!.click());
    const details = document.querySelector('.tip-bubble:not([hidden])')!.textContent!;
    expect(details).toMatch(/[−-]1 Food, \+3 Production/);
    expect(details).not.toContain('The tile itself');
    f.improved = undefined;
    // The city's minimum Production absorbs an early Mine's whole gain.
    f.terrain.fill('Grassland');
    f.players[0]!.techs = ['Mining'];
    f.resource![tile] = 'Iron';
    const plain = mine();
    expect(plain.option.gain!.total.production).toBe(0);
    showCity(plain.v, 0);
    expect(panel.querySelector('[data-item^="i:Mine:"] .prod-effect')!.textContent).toBe('No extra Production here · +1 Iron a turn');
    f.resource![tile] = 'Coal';
    f.players[0]!.techs = ['Mining', 'IronWorking'];
    f.players[0]!.faction = f.setup.players[0]!.faction = 'Egypt';
    const { v, option } = mine();
    expect(option.gain!.total.production).toBe(0);
    showCity(v, 0);
    const row = panel.querySelector('.production-choice[data-item^="i:Mine:"]:not([data-terrain-place])')!;
    expect(row.querySelector('.prod-effect')!.textContent).toBe('+1 Coal a turn');
  });

  it('uses the improvement row’s city gain before Food is shared, even far from the capital', () => {
    for (const faction of ['Rome', 'India'] as const) {
      const { view: v, id } = view(faction, true, [], true);
      showCity(v, id);
      const row = panel.querySelector('[data-terrain-place="Farm"]')!;
      const option = v.cities.find((c) => c.id === id)!.detail!.options.find((o) => itemKey(o.item) === row.getAttribute('data-item'))!;
      const gain = option.gain!;
      expect(gain.shares_food).toBe(true);
      expect(row.querySelector('.prod-effect')!.textContent).toBe(gain.total.food ? `+${gain.total.food} Food (before Food is shared)` : 'No extra Food here');
      act(() => row.querySelector<HTMLElement>('[data-tip-info]')!.click());
      expect(document.querySelector('.tip-bubble:not([hidden])')!.textContent).toContain('This tile: Food');
    }
  });

  // Before any technology, then with all of them at each step of the building lines, last in a city too small for the next one:
  // open, locked and Walls rows alike.
  it.each(FACTIONS)('%s', (faction) => {
    const wrong: string[] = [], seen = new Set<string>(), checked = new Set<BuildingKind>();
    for (const [i, buildings] of [['Walls'] as BuildingKind[], ...STANDING, STANDING[1]].entries()) {
      // Roads share Food: two of the cities are on them.
      const road = i === 2 || i === 3, { view: v, id } = view(faction, true, i === 4 && faction === 'Mongols' ? [...buildings, 'YamRelayStation'] : buildings, road, i > 0, 'Gold', i === 5 ? 2 : 8), rows = read(v, id);
      for (const [b, row] of rows) {
        seen.add(b);
        wrong.push(...badWords(b, row));
      }
      for (const b of checkNumbers(v, id, rows, road)) checked.add(b);
    }
    expect(wrong).toEqual([]);
    const own = BUILDING_KINDS.filter((b) => !isGreatWork(b) && availableToPlayer(faction, { kind: 'Building', building: b }, true));
    expect(own.filter((b) => !seen.has(b))).toEqual([]);
    expect(checked.size).toBeGreaterThanOrEqual(6);
  });

  it.each(FACTIONS)('%s, Industry off', (faction) => {
    const { view: v, id } = view(faction, false, STANDING[0], false);
    expect(new Set(checkNumbers(v, id, read(v, id), false)).size).toBeGreaterThanOrEqual(3);
  });

  // A building can also end a source: the bonus that lifts a far Indian city to the minimum Production goes once a
  // Revenue Office halves the corruption.
  // A running project is not the building's doing, so it is never listed.
  it('India: the sources add up in cities of every size, also while a project runs', () => {
    const ended = new Set<string>();
    for (const population of [1, 2, 3, 4]) for (const producing of [null, { kind: 'Project', project: 'Science' }]) {
      const { fixture: f } = structuredClone(eight ??= eightCities());
      Object.assign(f.setup, { industry: true, rule_experiments: { ...f.setup.rule_experiments, industry: true } });
      f.players[0].techs = ['CropRotation', 'Writing', 'BronzeWorking', 'Masonry', 'Currency'];
      const own = f.cities.filter((c) => c.owner === 0);
      for (const c of own) Object.assign(c, { population, buildings: [], producing });
      core.load(coreFixture(f));
      const v = core.view(0);
      for (const { id } of own) {
        const rows = read(v, id);
        checkNumbers(v, id, rows, false);
        for (const [b, r] of rows) if (r.sources.some((s) => s.startsWith('Minimum city production−'))) ended.add(b);
        expect([...rows.values()].flatMap((r) => r.sources).filter((s) => /project/i.test(s))).toEqual([]);
      }
    }
    expect(ended).toContain('Market');
  });

  // Walls follow the era: the row, its details and the advisor give what the city has once they stand.
  it.each(['Rome', 'Athens', 'Switzerland'] as const)('%s: Walls in every era', (faction) => {
    const load = (era: number, walls: boolean, people: Faction = faction) => {
      const { fixture: f, noOffice: id } = structuredClone(eight ??= eightCities());
      f.players[0].faction = f.setup.players[0].faction = people;
      f.players[0].techs = TECHS.filter((t) => TECH_ERA[t] < era || t === 'Masonry');
      Object.assign(f.cities.find((c) => c.id === id)!, walls ? { buildings: ['Walls'], wallsLevel: era + 1 } : { buildings: [] });
      core.load(coreFixture(f));
      const v = core.view(0);
      return { v, id, city: v.cities.find((c) => c.id === id)! };
    };
    for (let era = 0; era < 9; era++) {
      const { v, id, city } = load(era, false), rows = read(v, id), walls = rows.get('Walls')!;
      expect(v.players.find((p) => p.id === 0)!.era).toBe(era + 1);
      checkNumbers(v, id, rows, false);
      const standing = load(era, true).city;
      expect(walls.row).toBe(`Finished defenses give +${standing.strength - city.strength} city strength and ${standing.walls_max_hp} Walls health. Fires at enemies`);
      // The Alpine Redoubt's lead over standard Walls grows too.
      if (faction === 'Switzerland') expect(walls.details.join(' ')).toContain(`vs Walls: +${standing.strength - load(era, true, 'Athens').city.strength} city strength`);
    }
  });

  // Eight cities with Food to share and Science to convert, so Roadworks promise shared Food.
  it.each(['Egypt', 'Rome'] as const)('%s: a row and its details stay the same whatever Science is converted into', (faction) => {
    const fed = (to: string) => view(faction, true, [], false, true, to, 4, ['Granary', 'Mill', 'Library', 'University']);
    const { view: gold, id } = fed('Gold'), city = (v: PlayerView) => v.cities.find((c) => c.id === id)!;
    // Converted Science does feed growth. Otherwise only the words that say the yields come before the conversion may differ.
    const rows = (v: PlayerView, orders: Order[] = []) => [...read(v, id, orders)].map(([b, x]) => [b, x.row, ...[...x.details, x.note].map((d) => d.replace(', before Science is converted', '').replace(/ Next growth in .*/, '')), x.changes]);
    const plain = rows(gold), { view: food } = fed('Food');
    checkNumbers(gold, id, read(gold, id), false);
    if (faction === 'Rome') expect(city(gold).detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Roadworks')!.gain!.road_food).toBeGreaterThan(0);
    expect(city(food).detail!.yields.sources.find((x) => x.conversion)?.label).toBe('Science conversion: Food (50%)');
    expect(rows(food)).toEqual(plain);
    expect(rows(fed('Production').view)).toEqual(plain);
    for (const to of ['Gold', 'Production'] as const) expect(rows(food, [{ type: 'SetScienceConversion', to }])).toEqual(plain);
    // The yields beside the number come before the conversion too: so does the Food left over.
    expect(read(food, id).get('Market')!.note).toContain('before Science is converted');
  });
});
