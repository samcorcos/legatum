// @vitest-environment happy-dom
// The Food advice of a starving city far from India's capital (#4755), against the engine: whatever its production, orders,
// buildings and roads, the card, the growth tooltip and the written answer say the same thing, and it is true.
import { existsSync } from 'node:fs';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { RULES, itemKey, itemName, treeTechs } from '../data';
import { coreFixture } from '../test/coreFixture';
import type { MCity } from '../test/fixtureState';
import { eightCities } from '../test/revenueOfficeFixture';
import { useGame } from '../store';
import type { BuildingKind, CityView, Order, PlayerView, ProductionItem } from '../types';
import { WasmClient } from '../wasmClient';
import { strategyTip } from './advisorTips';
import { QUESTIONS } from './ask/questions';
import { CityPanel } from './CityPanel';
import { foodHelp } from './foodHelp';

const available = existsSync('src/wasm-pkg/legatum.js');
const building = (b: BuildingKind): ProductionItem => ({ kind: 'Building', building: b });
const OFFICE = building('Market'), SPEARMAN: ProductionItem = { kind: 'Unit', unit: 'Spearman' }, FOOD: ProductionItem = { kind: 'Project', project: 'Food' };
let core: WasmClient, eight: ReturnType<typeof eightCities> | undefined;
let container: HTMLDivElement, root: Root;

interface Case { runs: 'idle' | 'Food project' | 'stops Food project'; office: 'locked' | 'open' | 'affordable' | 'ordered' | 'building' | 'queued' | 'bought' | 'built'; granary: boolean; road: boolean;
  /** The city where a Workshop adds Food only through the running project, so it must not be named. */
  trap?: boolean }
const CASES: Case[] = (['idle', 'Food project', 'stops Food project'] as const).flatMap((runs) =>
  (['locked', 'open', 'affordable', 'ordered', 'building', 'queued', 'bought', 'built'] as const).flatMap((office) =>
    [false, true].flatMap((granary) => [false, true].map((road) => ({ runs, office, granary, road })))))
  // One city can't run the project and build the Office at once.
  .filter((c) => !(c.runs === 'Food project' && (c.office === 'building' || c.office === 'ordered')) && !(c.runs === 'stops Food project' && c.office === 'building'))
  .concat((['Food project', 'stops Food project'] as const).map((runs) => ({ runs, office: 'built', granary: true, road: false, trap: true })));

/** The city as the engine sees it, with `extra` buildings standing. */
function play(c: Case, extra: BuildingKind[] = [], idle = false): { view: PlayerView; city: CityView; id: number } {
  const { fixture, noOffice } = structuredClone(eight ??= eightCities());
  const id = c.trap ? fixture.cities.find((x) => x.name === 'Jaunpur')!.id : noOffice;
  const city = fixture.cities.find((x) => x.id === id)! as MCity;
  city.population = 8;
  fixture.players[0].gold = c.office === 'affordable' || c.office === 'bought' ? 2000 : 0;
  if (c.office === 'locked') fixture.players[0].techs = fixture.players[0].techs.filter((t) => t !== 'Currency');
  city.buildings = [...(c.granary ? ['Granary'] as const : []), ...(c.office === 'built' ? ['Market'] as const : []), ...extra];
  city.producing = idle ? null : c.runs !== 'idle' ? FOOD : c.office === 'building' ? OFFICE : null;
  if (c.road) {
    fixture.road = fixture.terrain.map((t) => (t === 'Ocean' ? 0 : 127)); // every land tile, linked every way
    fixture.roaded = true;
  }
  core.load(coreFixture(fixture));
  const view = core.view(0);
  return { view, id, city: view.cities.find((x) => x.id === id)! };
}
function ordersOf(c: Case, id: number): Order[] {
  const queue = c.office === 'queued' ? [...(c.runs === 'Food project' ? [FOOD] : [SPEARMAN]), OFFICE]
    : c.office === 'ordered' ? [OFFICE] : c.runs === 'stops Food project' ? [SPEARMAN] : null;
  return [...(c.office === 'bought' ? [{ type: 'BuyItem', city: id, item: OFFICE } as Order] : []), ...(queue ? [{ type: 'SetProductionQueue', city: id, queue } as Order] : [])];
}
const idleFood = (city: CityView) => (city.detail!.idle_yields ?? city.detail!.yields).total.food;

describe.skipIf(!available)('Food advice where corruption takes a share', () => {
  beforeAll(async () => { core = new WasmClient((await import(/* @vite-ignore */ '../wasm-pkg/legatum.js' as string)).Game); });
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    container = document.body.appendChild(document.createElement('div'));
    root = createRoot(container);
    useGame.setState(useGame.getInitialState(), true);
  });
  afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

  it.each(CASES)('$runs, Office $office, Granary $granary, road $road, trap $trap', (c) => {
    const { view, city, id } = play(c), d = city.detail!, orders = ordersOf(c, id);
    expect(d.corruption!.shares_food).toBe(c.road);
    const producing = orders.find((o) => o.type === 'SetProductionQueue')?.queue[0] ?? d.producing;
    const food = (producing ? d.options.find((o) => itemKey(o.item) === itemKey(producing))?.yields : d.idle_yields)?.total.food ?? d.yields.total.food;
    const help = foodHelp(view, city, orders, [], food)!;

    // The three places, as the player reads them.
    view.turn = 30;
    for (const x of view.cities) if (x.id !== id && x.detail) for (const y of [x.detail.yields, x.detail.idle_yields]) if (y) y.total.food = 99;
    const tip = strategyTip({ ...view, economy: { ...view.economy, gold: 0 } }, {}, false, null, orders);
    const card = tip?.id === `tip:food:${id}` ? tip.steps!.map((s) => s.instruction).join(' ') : null;
    const answer = QUESTIONS.find((q) => q.id === 'food')!.answer({ view, orders, errors: [], city }).text[0]!;
    d.turns_to_grow = null; d.turns_to_starve = 1;
    useGame.setState({ views: [view], humans: [0], orders: [orders], errors: [[]], seat: 0 });
    act(() => root.render(<CityPanel city={city} view={view} />));
    act(() => container.querySelector('[data-testid="city-growth"]')!.closest<HTMLElement>('.tip-trigger')!.click());
    const note = () => document.querySelector('.tip-bubble:not([hidden]) .bd-note')!.textContent!, tooltip = note();

    // The tooltip's limit: two sentences, 25 words.
    // Short of Food but not shrinking yet, the note opens with another sentence.
    act(() => root.render(<CityPanel city={{ ...city, detail: { ...d, turns_to_starve: null } }} view={view} />));
    for (const text of [tooltip, note()]) {
      expect(text.match(/[.!?](\s|$)/g)!.length).toBeLessThanOrEqual(2);
      expect(text.split(/\s+/).length).toBeLessThanOrEqual(25);
    }
    if (food - 2 * city.population >= 0) expect(card).toBeNull();

    if (c.trap) {
      expect(d.options.find((o) => itemKey(o.item) === 'b:Workshop')!.gain!.total.food).toBe(0);
      for (const text of [card, tooltip, answer]) expect(text ?? '').not.toContain('Workshop');
    }
    // What each status claims, checked by putting the building in the city with nothing being made.
    const base = idleFood(play(c, [], true).city);
    const alone = (b: BuildingKind) => idleFood(play(c, [b], true).city) - base;
    const named = 'option' in help ? itemName(help.option.item, 'India') : null;
    if (help.status === 'bought' || help.status === 'building' || help.status === 'queued') {
      expect({ bought: 'bought', building: 'building', ordered: 'building', queued: 'queued' }[c.office as string]).toBe(help.status);
      expect(alone('Market')).toBeGreaterThan(0);
      expect(card).toBeNull();
      for (const text of [tooltip, answer]) { expect(text).toContain('Revenue Office'); expect(text).toContain('will add Food.'); expect(text).not.toMatch(/Build|Choose/); }
    } else if (help.status === 'running') {
      expect(producing).toEqual(FOOD);
      for (const text of [card ?? tooltip, tooltip, answer]) { expect(text).toContain('already running the Food project.'); expect(text).not.toMatch(/No building|Build |Choose/); }
    } else if (help.status === 'build') {
      expect(alone((help.option.item as { building: BuildingKind }).building)).toBeGreaterThan(0);
      expect(['ordered', 'building', 'queued', 'bought', 'built']).not.toContain(named === 'Revenue Office' ? c.office : null);
      for (const text of [card ?? named!, tooltip, answer]) expect(text).toContain(named!);
    } else {
      // Nothing it can build adds Food by itself.
      for (const o of d.options) if (o.item.kind === 'Building' && o.gain) expect(alone(o.item.building), o.item.building).toBeLessThanOrEqual(0);
      if (help.status === 'project') {
        expect(help.option.yields.total.food).toBeGreaterThan(food);
        for (const text of [card ?? named!, tooltip, answer]) expect(text).toContain('Food project');
      } else for (const text of [card, tooltip, answer]) if (text) expect(text).not.toMatch(/Build |Choose/);
    }
    // Currency is only advice while it is unknown, and a road only while there is none.
    for (const text of [card, tooltip, answer]) if (text) {
      if (c.office !== 'locked') expect(text).not.toContain('Currency');
      if (c.road) expect(text).not.toMatch(/\broad\b/);
    }
  });

  it('names a building for its own Food, never for Science that becomes Food', () => {
    const help = (to: string, buildings: BuildingKind[]) => {
      const { fixture: f, noOffice: id } = structuredClone(eight ??= eightCities());
      f.players[0].techs = treeTechs(false).filter((t) => !(RULES.techsLeftOut as readonly string[]).includes(t));
      Object.assign(f.players[0], { science_conversion: to });
      Object.assign(f.cities.find((x) => x.id === id)!, { population: 8, buildings });
      core.load(coreFixture(f));
      const view = core.view(0), city = view.cities.find((x) => x.id === id)!;
      const h = foodHelp(view, city, [], [], city.detail!.yields.total.food)!;
      return { converts: city.detail!.yields.sources.some((s) => s.label.startsWith('Science conversion: Food')), names: 'option' in h ? itemName(h.option.item, 'India') : h.status };
    };
    for (const buildings of [['Market', 'Library'], ['Market', 'Granary', 'Library'], ['StockExchange', 'Supermarket', 'University']] as BuildingKind[][]) {
      const plain = help('Gold', buildings), food = help('Food', buildings);
      expect([plain.converts, food.converts]).toEqual([false, true]);
      expect(food.names, buildings.join()).toBe(plain.names);
      expect(['University', 'Research Lab']).not.toContain(food.names);
    }
    expect(help('Food', ['Market', 'Granary', 'Library']).names).toBe('Mill');
  });

  // Razing takes the population itself, and the engine never starves a city it is razing.
  describe.each([['corrupt', 'Fatehpur Sikri'], ['with no corruption', 'Delhi']])('a city being razed, %s', (_, name) => {
    /** A captured city short of Food. `razing`: it was being razed before this turn. */
    const captured = (razing: boolean) => {
      const { fixture } = structuredClone(eight ??= eightCities());
      const mine = fixture.cities.find((x) => x.name === name)! as MCity;
      mine.population = 8; mine.founder = 1; mine.producing = null;
      Object.assign(mine, { razing });
      core.load(coreFixture(fixture));
      const view = core.view(0), city = view.cities.find((x) => x.id === mine.id)!;
      expect(!!city.detail!.corruption).toBe(name === 'Fatehpur Sikri');
      expect(!!city.razing).toBe(razing);
      expect(city.detail!.yields.total.food).toBeLessThan(2 * city.population);
      view.turn = 30;
      for (const x of view.cities) if (x.id !== city.id && x.detail) for (const y of [x.detail.yields, x.detail.idle_yields]) if (y) y.total.food = 99;
      return { view, city };
    };
    it.each([
      ['Raze ordered', false, true, false], ['razing', true, null, false], ['Stop ordered', true, false, true], ['not razing', false, null, true],
    ] as const)('%s', (_step, razing, order, advises) => {
      const { view, city } = captured(razing);
      const orders: Order[] = order === null ? [] : [{ type: 'Raze', city: city.id, razing: order }];
      const tip = strategyTip({ ...view, economy: { ...view.economy, gold: 0 } }, {}, false, null, orders);
      expect(tip?.id === `tip:food:${city.id}`).toBe(advises);
      const answer = QUESTIONS.find((q) => q.id === 'food')!.answer({ view, orders, errors: [], city }).text;
      if (advises) expect(answer[0]).toContain('add');
      else expect(answer).toEqual([`${name} doesn’t grow while you raze it.`]);
      // The engine: razing alone takes 1 population, however short of Food the city is.
      if (order === true) {
        core.endTurn({ 0: orders });
        expect(core.view(0).cities.find((x) => x.id === city.id)!.population).toBe(7);
      }
    });
  });
});
