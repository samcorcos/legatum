// @vitest-environment happy-dom
// The build list as a player reads it (#4777): every building row of every people carries the engine's own number for this city,
// with Industry on as in a new game and off as in an old one.
import { existsSync } from 'node:fs';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { BUILDING_KINDS, FACTIONS, RULES, availableToPlayer, isGreatWork, isWorkshopLine, treeTechs } from '../data';
import { useGame } from '../store';
import { coreFixture } from '../test/coreFixture';
import { eightCities } from '../test/revenueOfficeFixture';
import type { BuildingKind, Faction, Order, PlayerView, TechId } from '../types';
import { WasmClient } from '../wasmClient';
import { advisorWhy } from './advisorModel';
import { CityPanel } from './CityPanel';
import { YIELD_KEYS, YIELD_LABEL } from './yieldKeys';

// The city ranking under a building is not part of its row, and its work after each render would pile up here.
vi.mock('./WhereToBuild', () => ({ WhereToBuild: () => null, WhereToBuildLine: () => null }));

const available = existsSync('src/wasm-pkg/legatum.js');
let core: WasmClient, eight: ReturnType<typeof eightCities> | undefined;
let panel: HTMLDivElement, root: Root;

/** What the city has, so that each building of every line is offered once. */
const STANDING: BuildingKind[][] = [[], ['Walls', 'Granary', 'Workshop', 'Market', 'Library'], ['Walls', 'Forge', 'Mill', 'Bank', 'University'],
  ['Walls', 'Factory', 'Supermarket', 'StockExchange', 'ResearchLab', 'FertilizerWorks', 'MunitionsWorks', 'Roadworks']];

function view(faction: Faction, industry: boolean, buildings: BuildingKind[], road: boolean, researched = true, science_conversion = 'Gold', population = 8): { view: PlayerView; id: number } {
  const { fixture: f, noOffice: id } = structuredClone(eight ??= eightCities());
  f.players[0].faction = f.setup.players[0].faction = faction;
  if (faction === 'Byzantium') f.players[1].faction = f.setup.players[1].faction = 'India';
  Object.assign(f.setup, { industry, rule_experiments: { ...f.setup.rule_experiments, industry } });
  const leftOut: readonly string[] = industry ? RULES.industry.techsLeftOut : RULES.techsLeftOut;
  f.players[0].techs = !researched ? [] : treeTechs(industry).filter((t: TechId) => !leftOut.includes(t));
  Object.assign(f.players[0], { science_conversion });
  const city = f.cities.find((c) => c.id === id)!;
  Object.assign(city, { population, buildings: [...buildings] });
  if (road) { f.road = f.terrain.map((t) => (t === 'Ocean' ? 0 : 127)); f.roaded = true; }
  core.load(coreFixture(f));
  return { view: core.view(0), id };
}

/** Every building's row and its opened details, as the player reads them. */
function read(v: PlayerView, id: number, orders: Order[] = []): Map<string, { row: string; details: string[] }> {
  useGame.setState({ views: [v], humans: [0], orders: [orders], errors: [[]], seat: 0 });
  act(() => root.render(null)); // closes the details left open
  act(() => root.render(<CityPanel city={v.cities.find((c) => c.id === id)!} view={v} />));
  const out = new Map<string, { row: string; details: string[] }>();
  for (const row of panel.querySelectorAll('.production-choice[data-item^="b:"]')) {
    act(() => row.querySelector<HTMLElement>('[data-tip-info]')!.click());
    const lines = [...document.querySelectorAll('.tip-bubble:not([hidden]) p')].map((p) => p.textContent!);
    out.set(row.getAttribute('data-item')!.split(':')[1], { row: row.querySelector('.prod-effect')?.textContent ?? '', details: lines });
  }
  return out;
}

/** Every open row gives the engine's number for this city, and so does the advisor. Returns the buildings that add something. */
function checkNumbers(v: PlayerView, id: number, rows: ReturnType<typeof read>, road: boolean): BuildingKind[] {
  const city = v.cities.find((c) => c.id === id)!, faction = v.players.find((p) => p.id === 0)!.faction, checked: BuildingKind[] = [];
  for (const o of city.detail!.options) {
    if (o.item.kind !== 'Building' || !o.gain || o.gain.walls) continue;
    const b = o.item.building, gain = o.gain.total;
    const line = rows.get(b)!.row;
    const said = Object.fromEntries(YIELD_KEYS.map((k) => [k, [...line.matchAll(new RegExp(`([+−])(\\d+) ${YIELD_LABEL[k]}`, 'g'))]
      .reduce((n, m) => n + (m[1] === '+' ? 1 : -1) * Number(m[2]), 0)]));
    for (const m of line.matchAll(/[Ww]ins back ([^.·;]+)/g)) for (const k of YIELD_KEYS) said[k] += Number(new RegExp(`(\\d+) ${YIELD_LABEL[k]}`).exec(m[1])?.[1] ?? 0);
    expect(said, `${b}, road ${road}: ${line}`).toEqual({ food: gain.food, production: gain.production, gold: gain.gold, science: gain.science });
    if (gain.food && o.gain.shares_food) expect(line).toContain('before Food is shared');
    const why = advisorWhy({ type: 'SetProduction', city: id, item: o.item }, v, city);
    if (!(faction === 'Egypt' && isWorkshopLine(b))) for (const k of YIELD_KEYS) if (gain[k]) expect(why, `${b}: ${why}`).toContain(`${Math.abs(gain[k])} ${YIELD_LABEL[k]}`);
    if (YIELD_KEYS.some((k) => gain[k])) checked.push(b);
  }
  return checked;
}

/** What is wrong with a row's words: a long line, or an amount or a phrase said twice. */
function badWords(b: string, { row, details }: { row: string; details: string[] }): string[] {
  const wrong = [row, details[0] ?? 'no details. '.repeat(3), ...details].filter((line) => line.split(/\s+/).length > 25 || (line.match(/[.!?](\s|$)/g) ?? []).length > 2).map((line) => `${b} too long: ${line}`);
  // What a people's version differs by from the standard one is a difference, not an amount again.
  const said = details.map((l) => (/^(vs|Same as) /.test(l) ? l.replace(/[+−]\d+ (Food|Production|Gold|Science)/g, '') : l.replace(/ make \d+ Gold less than/, '')));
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
  afterEach(() => { act(() => root.unmount()); panel.remove(); vi.unstubAllGlobals(); });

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

  it.each(['Egypt', 'Rome'] as const)('%s: a row stays the same whatever Science is converted into', (faction) => {
    const { view: gold, id } = view(faction, true, [], false);
    expect(gold.cities.find((c) => c.id === id)!.detail!.idle_yields!.total.science).toBeGreaterThan(1);
    const rows = (v: PlayerView, orders: Order[] = []) => [...read(v, id, orders)].map(([b, x]) => `${b}: ${x.row}`);
    const plain = rows(gold), food = view(faction, true, [], false, true, 'Food').view;
    expect(food.cities.find((c) => c.id === id)!.detail!.yields.sources.map((x) => x.label)).toContain('Science conversion: Food (50%)');
    expect(rows(food)).toEqual(plain);
    expect(rows(view(faction, true, [], false, true, 'Production').view)).toEqual(plain);
    expect(rows(food, [{ type: 'SetScienceConversion', to: 'Gold' }])).toEqual(plain);
    // The yields beside the number come before the conversion too: a Library changes Science alone.
    expect(read(food, id).get('Library')!.details.at(-1)).toMatch(/before Science is converted: /);
  });
});
