// @vitest-environment happy-dom
import { act, createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, expect, it, vi } from 'vitest';
import type { CityDetail, CityView, Faction, PlayerView, ProductionItem, ProductionOption, UnitKind } from '../types';
import { UNIT_STATS, unitStatsFor } from '../data';
import { useGame } from '../store';
import { TileCard } from './TileCard';
import { unitDefenseStrength } from '../combat';
import { terrainYields } from '../settlement';
import { tileIndex } from '../hex';
import { blockerText } from '../map/settleAdvice';
import { useMapDisplay } from '../platform/mapDisplay';
import { stockRow } from '../test/stockFixture';

afterEach(() => { document.body.innerHTML = ''; vi.unstubAllGlobals(); });
const view = (faction: string) => ({
  me: 0, width: 4, height: 4,
  tiles: Array.from({ length: 16 }, () => ({ explored: true, visible: true, terrain: 'Hills', ruin: false, owner: null })),
  units: [], cities: [], players: [{ id: 0, team: 0, faction, name: 'You' }],
}) as unknown as PlayerView;

async function card(v: PlayerView) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  const text = host.querySelector('.tilecard')!.textContent!;
  await act(async () => root.unmount());
  return text;
}

it('only advertises Swiss passage with Alpine Passes enabled', async () => {
  const v = view('Germany');
  v.tiles[tileIndex({ q: 1, r: 1 }, v.width, v.height)].terrain = 'Mountains';
  expect(await card(v)).toContain('Only Swiss units can enter');
  v.rule_experiments = { ...v.rule_experiments, faction_rules_off: ['swiss_alpine_passes'] };
  expect(await card(v)).toContain("Land units can't enter");
});

it('shows base terrain without an obsolete Celts hill modifier', async () => {
  const celts = await card(view('Celts'));
  expect(celts).toContain('Hills');
  expect(celts).toContain('defence');
  expect(celts).not.toContain('Celts terrain rule');
  expect(celts).not.toContain('No yield');
  const other = await card(view('Switzerland'));
  expect(other).not.toContain('terrain rule');
});

it('explains a striped claim and a saved tile awaiting an own-city handoff', async () => {
  const v = view('Sparta');
  v.width = 12;
  v.height = 12;
  v.tiles = Array.from({ length: 144 }, () => ({ explored: true, visible: true, terrain: 'Hills', ruin: false, owner: null })) as PlayerView['tiles'];
  const hex = { q: 7, r: 5 };
  v.tiles[tileIndex(hex, v.width, v.height)].owner = 0;
  const source = { id: 11, owner: 0, name: 'Shizuoka', pos: { q: 3, r: 3 }, detail: { territory: [hex] } } as unknown as CityView;
  const recipient = { id: 27, owner: 0, name: 'Sparta Colony 11', pos: { q: 8, r: 5 }, detail: { territory: [] } } as unknown as CityView;
  v.cities = [source, recipient];
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex })));
  expect(host.querySelector('[data-testid="tile-work-status"]')?.textContent).toContain('Sparta Colony 11 will take it over and work it after the next turn');
  v.cities = [source];
  await act(async () => root.render(createElement(TileCard, { view: v, hex })));
  expect(host.querySelector('[data-testid="tile-work-status"]')?.textContent).toContain('Striped: Shizuoka owns this tile beyond its 3-tile work radius. It gives no yield.');
  await act(async () => root.unmount());
});

it('explains a hidden-city spacing blocker on the tile card without naming its city or owner', async () => {
  const v = view('India');
  const hex = { q: 1, r: 1 };
  v.city_gap_blocked = [hex];
  const note = blockerText(v, 'CityTooClose');
  expect(note).toBe('Too close to another city to found one here');
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex, note })));
  expect(host.querySelector('[data-testid="tile-note"]')?.textContent).toBe(note);
  expect(host.textContent).not.toMatch(/Rival|City \d/);
  await act(async () => root.unmount());
});

it('names every unit owner in the tile card and shows the matching faction emblem', async () => {
  const v = view('Mongols');
  v.players.push({ id: 1, team: 1, faction: 'Byzantium', name: 'Rival' } as never);
  v.units = [
    { id: 1, owner: 0, kind: 'Scout', pos: { q: 1, r: 1 }, military: true, hp: 100, strength: 5, fortify: 0 } as never,
    { id: 2, owner: 1, kind: 'Scout', pos: { q: 1, r: 1 }, military: true, hp: 100, strength: 5, fortify: 0 } as never,
    { id: 3, owner: 255, kind: 'Scout', pos: { q: 1, r: 1 }, military: true, hp: 100, strength: 5, fortify: 0 } as never,
  ];
  const host = document.createElement('div'); document.body.append(host);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  const rows = [...host.querySelectorAll('.tilecard-unit')];
  expect(rows.map((row) => row.textContent)).toEqual([
    expect.stringContaining('Your Scout · Ancient\u00a0era · 100 health · strength 5'),
    expect.stringContaining('Byzantine Scout · War · Ancient\u00a0era · 100 health · strength 5'),
    expect.stringContaining('Barbarian Scout · Ancient\u00a0era · 100 health · strength 5'),
  ]);
  expect(rows[0].querySelector('.faction-mark')?.getAttribute('aria-label')).toBe('Mongols');
  expect(rows[1].querySelector('.faction-mark')?.getAttribute('aria-label')).toBe('Byzantium');
  expect(rows[2].querySelector('.faction-mark')).toBeNull();
  // War or Peace beside a rival unit's name; barbarians carry no badge (their name says it).
  expect(rows[1].querySelector('[data-relation]')?.getAttribute('data-relation')).toBe('War');
  expect(rows[2].querySelector('[data-relation]')).toBeNull();
  await act(async () => root.unmount());
});

async function wonderCard(patch: (v: PlayerView) => void, hex = { q: 1, r: 1 }) {
  const v = view('India');
  v.tiles[tileIndex({ q: 1, r: 1 }, v.width, v.height)].wonder = 'GrandCanyon';
  patch(v);
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex })));
  const out = { text: host.textContent!, host, root };
  return out;
}

it('shows a painted natural wonder, its bonus in plain words and the open discovery reward', async () => {
  const { text, host, root } = await wonderCard(() => {});
  expect(text).toContain('Grand Canyon');
  expect(text).toContain('The city that owns this tile gets +25% Science');
  expect(text).toContain("Unclaimed: grow a city's borders over it to own it.");
  expect(text).toContain('Earn 50 Science if your unit or city sees it first.');
  expect(host.querySelector('.tilecard-lead img')?.getAttribute('src')).toContain('grand-canyon-a-512.png');
  // The wonder leads: the lead block comes before the terrain line.
  expect(host.querySelector('.tilecard')!.firstElementChild!.classList.contains('tilecard-wonder-lead')).toBe(true);
  await act(async () => root.unmount());
});

it('names the city that would gain most from an unclaimed wonder, in the engine’s amount', async () => {
  const science = (n: number) => ({ food: 0, production: 0, gold: 0, science: n });
  const near = (id: number, name: string, n: number) => ({ id, owner: 0, name, pos: { q: 2 + id, r: 2 }, visible: true, detail: { territory: [], yields: { total: science(9), sources: [] }, buyable_tiles: [{ tile: { q: 1, r: 1 }, ring: 2, price: 50, wonder_gain: science(n) }] } }) as never;
  const some = await wonderCard((v) => { v.cities = [near(1, 'Agra', 2), near(2, 'Delhi', 4)]; });
  expect(some.text).toContain("Grow a city's borders over this unclaimed tile: Delhi would get +4 Science from it each turn.");
  await act(async () => some.root.unmount());
  const none = await wonderCard((v) => { v.cities = [near(1, 'Agra', 0)]; });
  expect(none.text).toContain('Agra would get no extra Science from it each turn.');
  await act(async () => none.root.unmount());
});

it('says who holds the wonder, and what it adds to your own city', async () => {
  const mine = await wonderCard((v) => {
    v.tiles[tileIndex({ q: 1, r: 1 }, v.width, v.height)].owner = 0;
    v.tiles[tileIndex({ q: 1, r: 1 }, v.width, v.height)].wonder_found = true;
    v.cities = [{ id: 1, owner: 0, name: 'Kyoto', pos: { q: 2, r: 2 }, visible: true, detail: { territory: [{ q: 1, r: 1 }], yields: { total: { food: 0, production: 0, gold: 0, science: 15 }, sources: [{ label: 'Grand Canyon (+25%)', yields: { food: 0, production: 0, gold: 0, science: 3 } }] } } } as never];
  });
  expect(mine.text).toContain('Held by your city Kyoto, where that bonus is 3 Science a turn.');
  expect(mine.text).toContain('Discovery reward already paid');
  await act(async () => mine.root.unmount());
  const theirs = await wonderCard((v) => {
    v.tiles[tileIndex({ q: 1, r: 1 }, v.width, v.height)].owner = 1;
    v.players.push({ id: 1, team: 1, faction: 'Byzantium', name: 'Rival' } as never);
  });
  expect(theirs.text).toMatch(/Held by .+\./);
  expect(theirs.text).not.toContain('Held by your city');
  await act(async () => theirs.root.unmount());
});

it('a resource leads its tile with a big medallion, short benefit lines, then the status, then the terrain', async () => {
  const v = view('India');
  const i = tileIndex({ q: 1, r: 1 }, v.width, v.height);
  (v.tiles[i] as { terrain: string }).terrain = 'Forest';
  (v.tiles[i] as { resource?: string }).resource = 'Iron';
  v.tiles[i]!.ground = { size: 'Large', left: 84 };
  (v as unknown as { research: { known: string[] } }).research = { known: [] };
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  const card = host.querySelector('.tilecard')!;
  expect(card.firstElementChild!.getAttribute('data-testid')).toBe('tile-resource');
  expect(card.querySelector('.tilecard-lead img')?.getAttribute('width')).toBe('46');
  expect(card.querySelector('.tilecard-lead-name')!.textContent).toBe('Iron');
  expect(card.querySelector('.tilecard-lead-kind')!.textContent).toBe('Strategic resource');
  expect(card.querySelector('[data-testid="tile-ground"]')!.textContent).toBe('Large deposit: 84 of 200 left');
  const benefits = [...card.querySelectorAll('.tilecard-benefits li')].map((li) => li.textContent);
  expect(benefits).toEqual(['+2 Production with a Mine', '+1 Iron a turn with a Mine', 'Used by your Classical and Medieval units, Forges and Universities']);
  expect(card.querySelector('[data-testid="tile-improvement"]')!.textContent).toBe('Unclaimed: bring it inside your borders');
  // Order: lead, benefits, status, then the terrain name.
  const order = [...card.children].map((c) => c.className.split(' ')[0]);
  expect(order.indexOf('tilecard-lead')).toBeLessThan(order.indexOf('resource-line'));
  expect(order.indexOf('resource-line')).toBeLessThan(order.indexOf('tilecard-terrain'));
  expect(card.querySelector('.tilecard-terrain')!.textContent).toBe('Forest');
  await act(async () => root.unmount());
});

it('shows only the total left when replenishment pushes a deposit above its starting size', async () => {
  const v = view('India');
  const i = tileIndex({ q: 1, r: 1 }, v.width, v.height);
  (v.tiles[i] as { terrain: string }).terrain = 'Hills';
  (v.tiles[i] as { resource?: string }).resource = 'Iron';
  v.tiles[i]!.ground = { size: 'Medium', left: 150 };
  (v as unknown as { research: { known: string[] } }).research = { known: ['Mining'] };
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  expect(host.querySelector('[data-testid="tile-ground"]')!.textContent).toBe('Medium deposit: 150 left');
  await act(async () => root.unmount());
});

/** A minimal own or foreign city at (1,1), for the tile card's production line. */
function cardWithCity(owner: number, detail: CityDetail | null) {
  const city = {
    id: 1, owner, name: 'Outpost', pos: { q: 1, r: 1 }, population: 1, hp: 100, max_hp: 100, strength: 10,
    is_capital: true, walls: false, visible: true, detail,
  } as CityView;
  const view = {
    me: 0, width: 4, height: 4,
    tiles: Array.from({ length: 16 }, () => ({ explored: true, visible: true, terrain: 'Hills', ruin: false, owner: null })),
    units: [], cities: [city], players: [{ id: 0, team: 0, faction: 'India', name: 'You' }, { id: 1, team: 1, faction: 'Byzantium', name: 'Rival' }],
  } as unknown as PlayerView;
  return { view, city };
}

async function render(view: PlayerView, hex = { q: 1, r: 1 }) {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view, hex })));
  const text = host.querySelector('.tilecard')!.textContent!;
  await act(async () => root.unmount());
  return text;
}

const baseDetail: CityDetail = {
  yields: { total: { food: 0, production: 0, gold: 0, science: 0 }, sources: [], focus: 'Balanced', focus_reason: '', worked: [] },
  food_stored: 0, growth_threshold: 20, turns_to_grow: 5,
  producing: { kind: 'Unit', unit: 'Settler' }, production_queue: [], production_stored: 12, production_cost: 45, turns_to_complete: 4,
  production_stall: null, idle_production_cap: 30, idle_production_waste: 0,
  buy_cost: null, buildings: [], options: [], unavailable: [], production_banked: [], territory: [], next_claim: null,
  tile_base_price: 40, buyable_tiles: [],
  resistance: 0,
};

it('explains that a claimed tile beyond the city work radius blocks rivals but yields nothing', async () => {
  const v = view('India');
  v.width = 6;
  v.height = 6;
  v.tiles = Array.from({ length: 36 }, () => ({ explored: true, visible: true, terrain: 'Hills', ruin: false, owner: null })) as never;
  const hex = { q: 0, r: 0 };
  v.tiles[tileIndex(hex, v.width, v.height)].owner = 0;
  v.cities = [{ id: 1, owner: 0, name: 'Outpost', pos: { q: 3, r: 5 }, detail: { territory: [hex] } } as never];
  const text = await render(v, hex);
  expect(text).toContain('Striped: Outpost owns this tile beyond its 3-tile work radius. It gives no yield. It blocks rivals.');
});

it('says what the dots round a province mean, on its land and nowhere else', async () => {
  const v = view('India'), hex = { q: 1, r: 1 };
  v.tiles[tileIndex(hex, v.width, v.height)].owner = 0;
  v.cities = [{ id: 6, owner: 0, name: 'Agra', pos: { q: 2, r: 1 }, detail: { territory: [hex] } } as never];
  expect(await render(v, hex)).not.toContain('province');
  v.provinces = { hand_run: [1, 2, 3, 4, 5], provinces: [{ id: 0, name: 'Bengal', focus: 'Balanced', cities: [6] }], next_name: null, replacements: [], offer: false };
  expect(await render(v, hex)).toContain('Dots inside the border mark Bengal, a province. Its governor chooses builds when you give no orders.');
  v.cities[0]!.detail!.territory = [];
  expect(await render(v, hex)).not.toContain('province');
});

it('names the item, stored Production and turns left for your own city', async () => {
  const { view } = cardWithCity(0, baseDetail);
  const text = await render(view);
  expect(text).toContain('Producing Settler: 12/45, 4 turns');
});

it('shows a project as a per-turn result, never as a fraction of a zero cost', async () => {
  const yields = { ...baseDetail.yields, total: { food: 0, production: 11, gold: 0, science: 0 } };
  const detail = { ...baseDetail, yields, producing: { kind: 'Project', project: 'Gold' } as ProductionItem, production_stored: 11, production_cost: null, turns_to_complete: null };
  const text = await render(cardWithCity(0, detail).view);
  expect(text).toMatch(/Producing Gold project: \+\d+ Gold\/turn/);
  expect(text).not.toContain('/0');
});

it("takes a project's amount from the core's line, not the Production after Science conversion", async () => {
  const yields = { ...baseDetail.yields, total: { food: 0, production: 40, gold: 5, science: 0 }, sources: [
    { label: 'Gold project (25% of Production)', yields: { food: 0, production: 0, gold: 5, science: 0 } },
    { label: 'Science conversion: Production (50%)', yields: { food: 0, production: 20, gold: 0, science: -40 } },
  ] };
  const detail = { ...baseDetail, yields, producing: { kind: 'Project', project: 'Gold' } as ProductionItem, production_stored: 0, production_cost: null, turns_to_complete: null };
  expect(await render(cardWithCity(0, detail).view)).toContain('Producing Gold project: +5 Gold/turn');
});

it('names the item queued after Grow, which starts when the city grows', async () => {
  const pop = 3;
  const yields = { ...baseDetail.yields, total: { food: 2 * pop + 5, production: 0, gold: 0, science: 0 } };
  const detail = { ...baseDetail, yields, producing: { kind: 'Project', project: 'Grow' } as ProductionItem, production_queue: [{ kind: 'Unit', unit: 'Scout' } as ProductionItem],
    production_stored: 0, production_cost: null, turns_to_complete: null, food_stored: 0, growth_threshold: 10 };
  const { view } = cardWithCity(0, detail);
  view.cities[0].population = pop;
  expect(await render(view)).toMatch(/Producing Grow: Grows in 2 turns, then Scout/);
});

it('never shows production for a city you do not own (pillar 6: no hidden info)', async () => {
  // A foreign city's detail is null (the core only sends full detail for your own cities), but
  // the row must stay hidden even if a detail happened to be present.
  const { view } = cardWithCity(1, null);
  const text = await render(view);
  expect(text).not.toContain('Producing');
  expect(text).not.toContain('No production chosen');
  const { view: leaked } = cardWithCity(1, baseDetail);
  expect(await render(leaked)).not.toContain('Producing');
});

it('shows the idle "choose" state and a stall reason', async () => {
  const { view: idle } = cardWithCity(0, { ...baseDetail, producing: null, production_queue: [] });
  expect(await render(idle)).toContain('No production chosen');
  const { view: stalled } = cardWithCity(0, { ...baseDetail, production_stall: { kind: 'SpawnBlocked' } });
  expect(await render(stalled)).toContain('Build stalled: no room for the new unit. Move a unit away from the city.');
});

it('shows a choice made this turn at once, as the banner beside it does', async () => {
  const item = { kind: 'Unit', unit: 'Scout' } as ProductionItem;
  const option = { item, cost: 60, production_stored: 0, production_banked: 0, buy_cost: null, turns: 6 } as unknown as ProductionOption;
  const { view } = cardWithCity(0, { ...baseDetail, producing: null, production_queue: [], options: [option] });
  const before = useGame.getState();
  useGame.setState({ seat: 0, orders: [[{ type: 'SetProduction', city: 1, item }]] });
  try {
    const text = await render(view);
    expect(text).toContain('Chosen this turn: Scout · 6 turns');
    expect(text).not.toContain('No production chosen');
  } finally {
    useGame.setState({ seat: before.seat, orders: before.orders });
  }
});

it('a dormant strategic resource says its fact once and names the city that builds it', async () => {
  const { view } = cardWithCity(0, { ...baseDetail, territory: [{ q: 2, r: 1 }] });
  const city = view.cities[0];
  city.pos = { q: 3, r: 3 }; city.name = 'Astra';
  const i = 1 * 4 + 2;
  (view.tiles[i] as { owner: number | null; resource?: string }).owner = 0;
  (view.tiles[i] as { resource?: string }).resource = 'Iron';
  (view as unknown as { research: { known: string[] } }).research = { known: ['IronWorking'] };
  city.detail = { ...baseDetail, territory: [{ q: 2, r: 1 }] };
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view, hex: { q: 2, r: 1 } })));
  const text = host.querySelector('.tilecard')!.textContent!;
  await act(async () => root.unmount());
  expect(text).toContain('+2 Production with a Mine');
  expect(text).toContain("Its Production bonus is dormant: build the Mine from Astra's production list");
  expect(text).not.toContain('already counts');
  expect(text).not.toContain('In use');
  expect(text.match(/\+1 Iron a turn/g)).toHaveLength(1);
});

it('a strategic deposit in another empire’s land names its holder, and says when you lack the resource', async () => {
  const v = view('India');
  v.players.push({ id: 1, team: 1, faction: 'Mongols', name: 'Rival' } as never);
  const i = tileIndex({ q: 1, r: 1 }, v.width, v.height);
  Object.assign(v.tiles[i], { terrain: 'Plains', resource: 'Niter', owner: 1 });
  (v as unknown as { research: { known: string[] } }).research = { known: [] };
  v.stockpiles = [stockRow('Niter', 0)];
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  const status = host.querySelector('[data-testid="tile-improvement"]')!.textContent;
  expect(status).toBe('The Mongols hold this deposit. You don’t have enough Niter: take it or find another.');
  await act(async () => root.unmount());
});

it('reads what a deposit gives the viewer, by the viewer\'s faction, not the tile owner\'s', async () => {
  const run = async (viewer: string, owner: string) => {
    const v = view(viewer);
    v.players = [{ id: 0, team: 0, faction: viewer, name: 'You' }, { id: 1, team: 1, faction: owner, name: 'Them' }] as unknown as PlayerView['players'];
    v.research = { known: ['IronWorking'] } as unknown as PlayerView['research'];
    const hex = { q: 1, r: 1 }, i = tileIndex(hex, v.width, v.height);
    v.tiles[i] = { ...v.tiles[i], resource: 'Iron', owner: 1 } as PlayerView['tiles'][number];
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    const host = document.createElement('div'); document.body.append(host);
    const root = createRoot(host);
    await act(async () => root.render(createElement(TileCard, { view: v, hex })));
    const text = host.querySelector('.tilecard')!.textContent!;
    await act(async () => root.unmount());
    return text;
  };
  // A rival looking at a German deposit: the income is the viewer's (1), not Germany's doubled 2.
  const rival = await run('Mongols', 'Germany');
  expect(rival).toContain('+1 Iron a turn with a Mine');
  expect(rival).not.toContain('+2 Iron');
  // Germany looking at a rival's deposit: its own doubled numbers.
  const german = await run('Germany', 'Mongols');
  expect(german).toContain('+2 Iron a turn with a Mine');
});

it('shows terrain improvement status and bonus yields on non-resource improved tiles', async () => {
  const v = view('India');
  v.research = { known: ['Irrigation', 'CropRotation'] } as unknown as PlayerView['research'];
  const hex = { q: 1, r: 1 }, i = tileIndex(hex, v.width, v.height);
  v.tiles[i] = { ...v.tiles[i], terrain: 'Grassland', resource: null, owner: 0, improvement: { kind: 'Farm', upgraded: false } } as PlayerView['tiles'][number];
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex })));
  const card = host.querySelector('.tilecard')!;
  expect(card.querySelector('[data-testid="tile-terrain-improvement"]')!.textContent).toBe('Farm: +1 Food');
  // Grassland base 2 Food + 1 Food from bare Farm = 3 Food.
  expect(card.querySelector('.tilecard-yields')!.textContent).toContain('3');
  await act(async () => root.unmount());
});

it('shows veteran unit name on TileCard when present', async () => {
  const v = view('Rome');
  const hex = { q: 1, r: 1 };
  v.units = [{
    id: 1, owner: 0, kind: 'Spearman', pos: hex, hp: 100, moves_left: 2, max_moves: 2,
    strength: 20, ranged: 0, range: 0, military: true, fortify: 0, goto: null, level: 3, name: '1st Legio',
    upgrade_cost: null,
  }];
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex })));
  const card = host.querySelector('.tilecard')!;
  expect(card.querySelector('[data-testid="tilecard-unit-name"]')!.textContent).toBe('1st Legio');
  expect(card.textContent).toContain('1st Legio · Your Spearman');
  await act(async () => root.unmount());
});

it('shows 1 move on Hills and Forest for the Inca, and 2 moves when inca_terrain_mobility is ablated', async () => {
  const hex = { q: 1, r: 1 };
  const incaHills = view('Inca');
  expect(await render(incaHills, hex)).toContain('Costs 1 move');

  const incaForest = view('Inca');
  incaForest.tiles[tileIndex(hex, incaForest.width, incaForest.height)].terrain = 'Forest';
  expect(await render(incaForest, hex)).toContain('Costs 1 move');

  const ablated = { ...view('Inca'), rule_experiments: { faction_rules_off: ['inca_terrain_mobility'] } } as PlayerView;
  expect(await render(ablated, hex)).toContain('Costs 2 moves');

  const romeHills = view('Rome');
  expect(await render(romeHills, hex)).toContain('Costs 2 moves');
});

it('omits the Celts sack warning on a rival original capital, and keeps it on non-original rival cities', async () => {
  const { view: v, city } = cardWithCity(1, null);
  v.players[0].faction = 'Celts';
  city.founder = 1;
  city.original_capital = true;
  expect(await render(v)).not.toContain('Celts sack this city when they capture it.');

  city.original_capital = false;
  expect(await render(v)).toContain('Celts sack this city when they capture it.');
});

it('gives a visible walled city its own Walls row: level, bar and upgrades (#2103)', async () => {
  const v = view('India');
  v.players.push({ id: 1, team: 1, faction: 'Germany', name: 'Them' } as never);
  v.cities = [{ id: 5, owner: 1, name: 'Berlin', pos: { q: 1, r: 1 }, visible: true, population: 4, strength: 20, hp: 100,
    walls: true, walls_level: 2, walls_hp: 130, walls_max_hp: 180, walls_upgrades: 2 } as unknown as CityView];
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  expect(host.querySelector('[data-testid="tile-walls"]')?.textContent).toBe('Walls II · 130 of 180 · 2 of 5 upgrades');
  await act(async () => root.unmount());
});

it("names the owner's own Walls and drops the upgrade count once all 5 are built (#2148)", async () => {
  const v = view('India');
  v.players.push({ id: 1, team: 1, faction: 'Rome', name: 'Them' } as never);
  v.cities = [{ id: 5, owner: 1, name: 'Roma', pos: { q: 1, r: 1 }, visible: true, population: 9, strength: 40, hp: 100,
    walls: true, walls_level: 3, walls_hp: 240, walls_max_hp: 300, walls_upgrades: 5 } as unknown as CityView];
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div'); document.body.append(host);
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: v, hex: { q: 1, r: 1 } })));
  // The banner's five filled squares already say every upgrade is built; the row stays on one line.
  expect(host.querySelector('[data-testid="tile-walls"]')?.textContent).toBe('Castrum III · 240 of 300');
  await act(async () => root.unmount());
});

it('shows the padlock line on a rival unit held in a city it took from you (#2104)', async () => {
  const { view } = cardWithCity(1, null);
  view.cities[0].name = 'Yaroslavl';
  view.units = [{ id: 7, owner: 1, kind: 'Knight', military: true, pos: { q: 1, r: 1 }, hp: 60, strength: 48, fortify: 0, level: 0, occupation_lock: 0 } as never];
  const text = await render(view);
  expect(text).toContain('Garrison of Yaroslavl · held here until Peace with you');
  view.units = [{ ...view.units[0], occupation_lock: null }];
  expect(await render(view)).not.toContain('held here');
});

it('names the empire instead of "your" for someone who only watches (#2535)', async () => {
  const seat = { ...view('Switzerland'), units: [{ id: 1, owner: 0, kind: 'Spearman', pos: { q: 1, r: 1 }, hp: 100, strength: 20, military: true, fortify: 0 }] } as unknown as PlayerView;
  seat.tiles.forEach((t) => { t.owner = 0; });
  const text = async () => {
    const host = document.createElement('div');
    const root = createRoot(host);
    await act(async () => root.render(createElement(TileCard, { view: seat, hex: { q: 1, r: 1 } })));
    const said = host.textContent!;
    await act(async () => root.unmount());
    return said;
  };
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  expect(await text()).toMatch(/Your territory.*Your Spearman/);
  const { observer } = useGame.getState();
  useGame.setState({ observer: { ...observer, active: true } });
  expect(await text()).toMatch(/Switzerland.*Swiss Spearman/);
  expect(await text()).not.toContain('Your');
  useGame.setState({ observer });
});

it('names a watched plural people with its "the" on a city worth a free technology (#2883)', async () => {
  const seat = { ...view('Celts'), cities: [{ id: 1, owner: 1, name: 'Sparta', pos: { q: 1, r: 1 }, population: 3, strength: 20, visible: true, greece_captive_tech: true }] } as unknown as PlayerView;
  seat.players = [...seat.players, { id: 1, team: 1, faction: 'Sparta', name: 'AI 1' }] as unknown as PlayerView['players'];
  const { observer } = useGame.getState();
  useGame.setState({ observer: { ...observer, active: true } });
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  const root = createRoot(host);
  await act(async () => root.render(createElement(TileCard, { view: seat, hex: { q: 1, r: 1 } })));
  expect(host.textContent).toContain('The Celts get 1 free technology for taking it');
  // Watching through the eyes of an empire that hasn't met the Athenians, the reward would give them away (#4553).
  const apart = { ...seat, diplomacy: { ...seat.diplomacy, met: [], relations: [] } } as unknown as PlayerView;
  await act(async () => root.render(createElement(TileCard, { view: apart, hex: { q: 1, r: 1 } })));
  expect(host.textContent).toContain('Sparta');
  expect(host.textContent).not.toContain('free technology');
  await act(async () => root.unmount());
  useGame.setState({ observer });
});

it("leaves out the yields a wonder's placement note already lists, and keeps them when they differ", async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  const yieldsRow = async (givesUp?: { food: number; production: number; gold: number; science: number }) => {
    await act(async () => root.render(createElement(TileCard, { view: view('Switzerland'), hex: { q: 1, r: 1 }, note: 'The Marib Dam here gives up its yields.', givesUp })));
    return host.querySelector('.tilecard-yields');
  };
  const { food, production, gold, science } = terrainYields('Switzerland', 'Hills');
  const all = { food, production, gold, science };
  expect(await yieldsRow()).not.toBeNull();
  expect(await yieldsRow(all)).toBeNull();
  expect(await yieldsRow({ ...all, food: food + 1 })).not.toBeNull();
  // The move cost doesn't help choose a wonder's tile; its defence does.
  expect(host.textContent).toContain('defence');
  expect(host.textContent).not.toMatch(/Costs \d/);
  await yieldsRow();
  expect(host.textContent).toMatch(/Costs \d moves? · \+\d+ defence/);
  await act(async () => root.unmount());
});

it('shows the wonder selected on the same turn as its mission instead of the standing build', async () => {
  const { view } = cardWithCity(0, baseDetail);
  view.players[0]!.faction = 'Mongols';
  const item: ProductionItem = { kind: 'Wonder', building: 'GrandCanal', tile: { q: 2, r: 1 } };
  const slot = { chapter: 3, route: 1 };
  const option = { item, cost: 400, turns: 19 } as ProductionOption;
  view.missions = [{ ...slot, player: 0, status: 'available', cities: [{ city: 1, wonders: [{ option, other_sites: [] }] }] }];
  const before = useGame.getState();
  useGame.setState({ seat: 0, orders: [[{ type: 'PursueMission', ...slot, city: 1 }, { type: 'SetProductionQueue', city: 1, queue: [item] }]] });
  try {
    expect(await render(view)).toContain('Chosen this turn: Grand Canal · 19 turns');
  } finally {
    useGame.setState({ seat: before.seat, orders: before.orders });
  }
});

it('says who occupies a tile’s city and whose it is, to its owner, its holder and anyone else (#4607)', async () => {
  const occupied = (me: number, holder: number, legal: number, tile = { q: 2, r: 1 }) => {
    const v = view('Germany');
    v.me = me;
    v.players = (['Germany', 'Athens', 'Mongols'] as const).map((faction, id) => ({ id, team: id, faction, name: faction })) as never;
    v.tiles.forEach((t) => { t.owner = holder; });
    // The card reads tile 1,1: the city's centre, or land beside it.
    v.cities = [{ id: 27, name: 'Munich', owner: holder, occupied_from: legal, pos: tile, population: 1, hp: 20, strength: 9, visible: true } as never];
    return card(v);
  };
  expect(await occupied(0, 1, 0)).toMatch(/Athens.*War.*Munich: occupied by Athens, belongs to you/);
  expect(await occupied(0, 1, 0, { q: 1, r: 1 })).toContain('Munich: occupied by Athens, belongs to you');
  const mine = await occupied(0, 0, 1);
  expect(mine).toContain('Munich: occupied by you, belongs to Athens');
  expect(mine).not.toContain('Your territory');
  expect(await occupied(0, 1, 2)).toContain('Munich: occupied by Athens, belongs to the Mongols');
});

it("shows an easier AI's unit at the strength it fights with", async () => {
  const v = view('India');
  const unit = { id: 1, owner: 0, kind: 'Spearman', pos: { q: 1, r: 1 }, hp: 100, strength: 20, ranged: 0, military: true, fortify: 0, level: 0 };
  expect(await card({ ...v, units: [unit] } as unknown as PlayerView)).toContain('strength 20');
  expect(await card({ ...v, units: [{ ...unit, handicap: 20 }] } as unknown as PlayerView)).toContain('strength 16 (Very Easy level)');
  expect(await card({ ...v, units: [{ ...unit, owner: 255, handicap: 20 }] } as unknown as PlayerView)).toContain('strength 16 (Very Easy level)');
  // Promotions and wounds count, as they do in the combat forecast.
  expect(await card({ ...v, units: [{ ...unit, level: 2, hp: 70 }] } as unknown as PlayerView)).toContain(`strength ${unitDefenseStrength('Spearman', 70, 'Grassland', 0, 'India', 2).total}`);
  expect(unitDefenseStrength('Spearman', 70, 'Grassland', 0, 'India', 2).total).toBe(21);
});

it("counts a rival's own numbers only once you have met it (#4553)", async () => {
  const v = view('Rome');
  const strength = async (faction: Faction, kind: UnitKind, handicap: number, met: boolean) => {
    const { strength: own, ranged } = unitStatsFor(faction, kind);
    const text = await card({ ...v, team: 0, diplomacy: { met: met ? [1] : [], relations: [], proposals: [], actions: [], deals: false },
      players: [v.players[0], { id: 1, team: 1, faction, name: 'AI 1' }],
      units: [{ id: 1, owner: 1, kind, pos: { q: 1, r: 1 }, hp: 100, strength: own, ranged, military: true, fortify: 0, level: 0, handicap }],
    } as unknown as PlayerView);
    return Number(/strength (\d+)/.exec(text)![1]);
  };
  expect(await strength('Russia', 'Spearman', 0, true)).toBe(18);
  expect(await strength('Russia', 'Spearman', 0, false)).toBe(20);
  // An ordinary Knight, never India's War Elephant, whoever fields it.
  for (const f of ['India', 'Rome'] as const) expect(await strength(f, 'Knight', 0, false)).toBe(UNIT_STATS.Knight.strength);
  expect(await strength('India', 'Knight', 0, true)).toBe(45);
  // The level's cut comes off the ordinary unit too.
  for (const f of ['Aztecs', 'Rome'] as const) expect(await strength(f, 'Spearman', 20, false)).toBe(16);
});

it("leaves out a veteran's name until you have met its empire (#4677)", async () => {
  const v = view('Rome');
  const seat = (met: number[]) => ({ ...v, team: 0, diplomacy: { met, relations: [], proposals: [], actions: [], deals: false },
    players: [v.players[0], { id: 1, team: 1, faction: 'Egypt', name: 'AI 1' }],
    units: [{ id: 1, owner: 1, kind: 'Spearman', name: 'Falcons of Memphis', pos: { q: 1, r: 1 }, hp: 100, strength: 20, ranged: 0, military: true, fortify: 0, level: 3 }],
  }) as unknown as PlayerView;
  expect(await card(seat([1]))).toContain('Falcons of Memphis');
  const stranger = await card(seat([]));
  expect(stranger).toContain('Rival Spearman');
  expect(stranger).not.toContain('Falcons');
  // The end of the game names everyone, as on the map.
  const over = await card({ ...seat([]), finished: true });
  expect(over).toContain('Falcons of Memphis');
  expect(over).toContain('Egyptian');
});

it('shows a level 6 unit as level 5 until you have met Sparta, the only people with a sixth level (#4677)', async () => {
  const v = view('Rome');
  const seat = (met: number[], level: number) => ({ ...v, team: 0, diplomacy: { met, relations: [], proposals: [], actions: [], deals: false },
    players: [v.players[0], { id: 1, team: 1, faction: 'Sparta', name: 'AI 1' }],
    units: [{ id: 1, owner: 1, kind: 'Spearman', pos: { q: 1, r: 1 }, hp: 100, strength: 20, ranged: 0, military: true, fortify: 0, level }],
  }) as unknown as PlayerView;
  expect(await card(seat([1], 6))).not.toBe(await card(seat([1], 5)));
  const stranger = await card(seat([], 6));
  expect(stranger).toContain('Rival Spearman');
  expect(stranger).toBe(await card(seat([], 5)));
});

it('says what a scholar on the road brings, on the 3D map alone', async () => {
  const v = view('Athens'), here = tileIndex({ q: 1, r: 1 }, v.width, v.height);
  v.players = ['Athens', 'Mongols', 'Rome', 'India'].map((faction, id) => ({ id, team: id, faction, name: faction, alive: true })) as unknown as PlayerView['players'];
  const from = (ids: number[]) => { v.research = { known: [], current: 'Writing', catalog: [{ tech: 'Writing', cheaper_from: ids }] } as unknown as PlayerView['research']; };
  const comes = (id: number, percent: number, path = [here, here + 1]) => ({ from: id, path, era: 0, percent });
  from([1]);
  v.scholars = [comes(1, 20)];
  expect(await card(v)).not.toContain('Knowledge');
  useMapDisplay.setState({ solid: true });
  try {
    expect(await card(v)).toContain('Knowledge of Writing from the Mongols: 20% cheaper.');
    from([1, 2]);
    v.scholars = [comes(1, 40), comes(2, 40)];
    expect(await card(v)).toContain('Knowledge of Writing from the Mongols and Rome: 40% cheaper.');
    from([1, 2, 3]);
    v.scholars = [comes(1, 50), comes(2, 50, [0, 1]), comes(3, 50, [0, 1])];
    expect(await card(v)).toContain('Knowledge of Writing from the Mongols. 3 empires together make it 50% cheaper.');
    v.scholars = [comes(1, 50, [0, 1])];
    expect(await card(v)).not.toContain('Knowledge');
    // Tech-diffusion hover text also works in later eras (Machine Age and beyond).
    v.scholars = [{ from: 1, path: [here, here + 1], era: 6, percent: 20 }];
    from([1]);
    expect(await card(v)).toContain('Knowledge of Writing from the Mongols: 20% cheaper.');
  } finally { useMapDisplay.setState({ solid: false }); }
});
