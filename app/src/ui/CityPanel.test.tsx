// @vitest-environment happy-dom
import { useEmpirePanel } from '../map/empirePanelShown';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi, onTestFinished } from 'vitest';
import { stockRow } from '../test/stockFixture';
import { playerQueue } from '../provinces';
import { bannerMeters } from '../map/render';
import { CityPanel } from './CityPanel';
import { CityList } from './CityList';
import { useGuide } from './guideState';
import { signed, TileFocusNote } from './bits';
import { TileCard } from './TileCard';
import { fromOffset, neighbors, tileIndex } from '../hex';
import { siteBlocker } from '../settlement';
import { FixtureClient, beginGreatDeed, beginWonder, idxOf, keepAliveCity } from '../test/fixtureEngine';
import { useGame } from '../store';
import { FIRST_GROWTH, TECHS, itemName, sameItem, upgradeWallsCost } from '../data';
import { projectRate } from '../cityProgress';
import { WALLS_UNDER_ATTACK_NOTE } from '../format';
import { TILE_RELEASE_RULE } from './cityTerritoryText';
import { pickerClick } from '../map/tilePickers';
import type { CityView, Faction, Order, PlayerView, ProductionItem } from '../types';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  // These tests drive the touch-screen + Queue buttons; the desktop Shift+click path has its own tests.
  vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('coarse'), addEventListener() {}, removeEventListener() {} }));
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

/** Opens a build row's ⓘ, as a click, a tap or the keyboard does, and reads the details (they render outside the panel). */
function openDetails(name: string) {
  act(() => container.querySelector<HTMLButtonElement>(`[aria-label="Details of ${name}"], [aria-label^="Details of ${name},"]`)!.click());
  return document.querySelector('.tip-bubble:not([hidden])')?.textContent ?? '';
}

async function renderCity(faction: Faction = 'Switzerland', gold?: number, population = 1) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', faction, 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const state = client.debugState();
  const city = state.cities.find((c) => c.owner === 0)!;
  city.population = population;
  for (const h of neighbors(city.pos)) state.terrain[tileIndex(h, state.width, state.height)] = 'Grassland';
  state.terrain[tileIndex(neighbors(city.pos)[0], state.width, state.height)] = 'Hills';
  if (gold !== undefined) state.players[0].gold = gold;
  const view = client.view(0);
  const c = view.cities.find((c) => c.id === city.id)!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<CityPanel city={c} view={view} />));
  return { client, city: c, view };
}

it("a build row's details open its history article, whether the city can build it yet or not", async () => {
  const { city, view } = await renderCity();
  city.detail!.unavailable!.push({ item: { kind: 'Building', building: 'University' }, cost: 220, reason: 'Needs 5 population', production_banked: 0 });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  for (const name of ['Granary', 'University', 'Scout']) {
    openDetails(name);
    const link = [...document.querySelectorAll<HTMLButtonElement>('.tip-bubble button')].find((b) => b.textContent === `History of the ${name}`)!;
    act(() => link.click());
    expect(useGuide.getState()).toMatchObject({ section: 'history', heading: `History of the ${name}` });
  }
});

it('names the watched empire on mission and goal lines without offering mission buttons', async () => {
  const { city, view } = await renderCity('Egypt');
  const watched: PlayerView = { ...view, missions: [
    { player: 0, chapter: 1, route: 1, status: 'active', targets: [{ city: city.id, name: city.name, owner: 0 }] },
    { player: 0, chapter: 2, route: 1, status: 'active', city: city.id },
    { player: 0, chapter: 4, route: 1, status: 'scored', city: city.id },
  ], royal_tombs: [{ of: 0, holder: 0, city: city.id, name: city.name, at: city.pos }] };
  act(() => {
    useGame.setState({ observer: { ...useGame.getState().observer, active: true } });
    root.render(<CityPanel city={city} view={watched} />);
  });
  const lines = [...container.querySelectorAll('[data-testid="city-mission"]')].map((e) => e.textContent);
  expect(lines).toEqual([expect.stringContaining('Target of a mission of Egypt'), expect.stringMatching(/^Mission of Egypt:/),
    expect.stringMatching(/^Mission of Egypt: .*1 VP for holding this city/)]);
  expect(container.querySelector('button[data-testid="city-mission"]')).toBeNull();
  expect(container.querySelector('[data-testid="city-goal-tomb"]')!.textContent).toContain("Egypt's Royal Tomb");
});

it('keeps the player’s mission button and hides the mission and tomb of an unmet empire', async () => {
  const { city, view } = await renderCity();
  const target = { city: city.id, name: city.name, owner: 0 };
  // The first two seats are teammates in the standard setup.
  const unseen: PlayerView = { ...view,
    players: view.players.map((p) => p.id === 2 ? { ...p, faction: 'Egypt' } : p),
    diplomacy: { ...view.diplomacy, met: [view.team], relations: [] },
    missions: [0, 2].map((player) => ({ player, chapter: 1, route: 1, status: 'active', targets: [target] })),
    royal_tombs: [{ of: 2, holder: 2, city: city.id, name: city.name, at: city.pos }] };
  act(() => root.render(<CityPanel city={city} view={unseen} />));
  expect(container.querySelectorAll('[data-testid="city-mission"]')).toHaveLength(1);
  expect(container.querySelector('button[data-testid="city-mission"]')!.textContent).toContain('Target of your mission');
  expect(container.querySelector('[data-testid="city-goal-tomb"]')).toBeNull();

  const met = { ...unseen, diplomacy: { ...unseen.diplomacy, met: unseen.players.map((p) => p.team) } };
  act(() => root.render(<CityPanel city={city} view={met} />));
  expect(container.querySelectorAll('[data-testid="city-mission"]')).toHaveLength(2);
  expect(container.querySelector('[data-testid="city-goal-tomb"]')!.textContent).toContain("Egypt's Royal Tomb");
});

it("a rival city's header says 'the' before a people", async () => {
  const { city, view } = await renderCity();
  const header = (faction: Faction) => {
    const players = view.players.map((p) => (p.id === 1 ? { ...p, faction } : p));
    const seen = { ...view, players, diplomacy: { ...view.diplomacy, met: [0, 1] } };
    act(() => root.render(<CityPanel city={{ ...city, owner: 1, detail: null } as typeof city} view={seen} />));
    return container.textContent!.replace(/\s+/g, ' ');
  };
  expect(header('Celts')).toMatch(/(Capital|City) of the .{0,4}Celts/);
  expect(header('Rome')).toMatch(/(Capital|City) of (?!the).{0,4}Rome/);
});

it('hides the Raze section on a captured original capital', async () => {
  const { city, view } = await renderCity('Switzerland', undefined, 2);
  city.detail!.captured = true;
  city.detail!.raze_blocker = `${city.name} is an original capital and cannot be razed`;
  city.original_capital_of = 1;
  city.original_capital = true;
  view.players[0].capitals_taken = [[city.id, city.name]];
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-raze"]')).toBeNull();
});

it('shows Raze toggle countdown, confirms turning it on, allows stopping, and explains protected cities', async () => {
  const { city, view } = await renderCity();
  const edit = vi.fn((change: (orders: any[]) => any[]) => {
    useGame.setState({ orders: [change(useGame.getState().orders[0])] });
  });
  act(() => useGame.setState({ editOrders: edit as any }));
  city.population = 3;
  city.original_capital = false;
  city.detail!.captured = true;
  city.detail!.raze_blocker = undefined;
  act(() => root.render(<CityPanel city={city} view={view} />));
  const raze = container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!;
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('3 turns');
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('Gone in 3 turns · +10 Gold a turn');
  act(() => raze.click());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).not.toContain('1 VP');
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).toContain('+30 Gold in all.');
  // Nothing else to lose: the city is named once, with no list. Return keeps the city.
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).toContain(`Raze ${city.name}? Growth stops. It loses 1 population a turn and is destroyed in 3 turns.`);
  expect(document.activeElement).toBe(container.querySelector('[data-testid="raze-keep"]'));
  // Keep it, and Escape, give the keyboard back to Raze city rather than dropping it on the page.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="raze-keep"]')!.click());
  expect(document.activeElement?.textContent).toBe('Raze city');
  act(() => (document.activeElement as HTMLButtonElement).click());
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })); });
  expect(document.activeElement?.textContent).toBe('Raze city');
  act(() => (document.activeElement as HTMLButtonElement).click());
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="raze-confirm-go"]')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'Raze', city: city.id, razing: true }]);
  act(() => [...container.querySelectorAll('button')].find((b) => b.textContent?.includes('Undo'))!.click());
  // When already actively razing, Stop razing queues { razing: false } and shows countdown status.
  city.razing = true;
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-razing-status"]')!.textContent).toContain('3 turns left');
  act(() => [...container.querySelectorAll('button')].find((b) => b.textContent === 'Stop razing')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'Raze', city: city.id, razing: false }]);
  act(() => [...container.querySelectorAll('button')].find((b) => b.textContent?.includes('Undo'))!.click());
  city.razing = false;
  city.detail!.raze_blocker = 'Berea can be razed from the turn after its capture';
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.textContent).toContain('can be razed from the turn after its capture');
  expect(container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!.disabled).toBe(true);

  // Food deficit while razing: growth & starvation are paused while effectiveRazing is true,
  // and queueing Stop razing restores the starvation forecast immediately.
  city.population = 3;
  city.razing = true;
  city.detail!.raze_blocker = undefined;
  city.detail!.resistance = 0;
  city.detail!.food_stored = 0;
  city.detail!.yields.total.food = 2; // deficit: 2 - 2*3 = -4
  city.detail!.turns_to_grow = null;
  city.detail!.turns_to_starve = null;
  useGame.setState({ orders: [[]] });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.textContent).toContain('Paused');
  expect(container.textContent).not.toContain('Starving');
  act(() => [...container.querySelectorAll('button')].find((b) => b.textContent === 'Stop razing')!.click());
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.textContent).toContain('Starving');
  expect(container.textContent).toContain('−1 population in 1');

  // Size-2 city with a queued Settler purchase or 1-turn Settler production projects 1 turn
  // left and +10 Gold total (final turn this turn).
  city.population = 2;
  city.razing = false;
  city.detail!.producing = { kind: 'Unit', unit: 'Settler' };
  const settlerOpt = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Settler');
  if (settlerOpt) {
    settlerOpt.consumes_population = true;
    settlerOpt.turns = 1;
  } else {
    city.detail!.options.push({
      item: { kind: 'Unit', unit: 'Settler' },
      cost: 40,
      turns: 1,
      buy_cost: 160,
      production_stored: 39,
      production_banked: 0,
      consumes_population: true,
      yields: city.detail!.yields,
    });
  }
  useGame.setState({ orders: [[]] });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('Gone in 1 turn');
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!.click());
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).toContain('It is destroyed at the end of this turn.');
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).toContain('+10 Gold in all.');
});

it('shows razing and Swiss capture rewards in Food for moneyless Inca Mit’a', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const { city, view } = await renderCity();
  view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : { ...p, faction: 'Switzerland', team: view.team + 1 }));
  city.population = 3;
  city.original_capital = false;
  city.detail!.captured = true;
  city.detail!.raze_blocker = undefined;
  const home = { ...city, id: 92, name: 'Cusco', detail: null } as CityView;
  view.cities = [city, home];
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).not.toContain('Gold');
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!.click());
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).toContain('+30 Food');

  // Moneyless Inca production cards omit the empty Buy column (.production-secondary) and Gold upkeep lines.
  expect(container.querySelectorAll('.production-choice')).not.toHaveLength(0);
  expect(container.querySelectorAll('.production-secondary')).toHaveLength(0);
  expect(container.querySelectorAll('.production-choice.no-secondary').length).toBeGreaterThan(0);
  expect(container.querySelectorAll('.prod-upkeep')).toHaveLength(0);
  expect(container.textContent).not.toContain('Upkeep:');
  expect(container.textContent).not.toContain('No upkeep');

  // Enemy Swiss city with a capture_bounty on the view must not advertise Gold to Inca.
  const swissCity = { ...city, id: 91, owner: 1, visible: true, capture_bounty: 240, detail: null };
  view.cities = [swissCity, home];
  view.diplomacy.met = view.players.map((p) => p.team);
  act(() => root.render(<CityPanel city={swissCity} view={view} />));
  expect(container.textContent).toMatch(/Capture bounty.*Food/);
  act(() => root.render(<TileCard view={view} hex={swissCity.pos} />));
  expect(container.textContent).toMatch(/Capture bounty.*Food/);

  // A teammate sees the Swiss treasury at risk, regardless of the viewer’s faction.
  view.players = view.players.map((p) => p.id === swissCity.owner ? { ...p, team: view.team } : p);
  act(() => root.render(<CityPanel city={swissCity} view={view} />));
  expect(container.textContent).toMatch(/Capture bounty.*240 Gold/);
  act(() => root.render(<TileCard view={view} hex={swissCity.pos} />));
  expect(container.textContent).toMatch(/Capture bounty.*240 Gold/);
});

it('promises the Inca no Food when no city of theirs can take it (#4434)', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const { city, view } = await renderCity();
  view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : { ...p, faction: 'Switzerland', team: view.team + 1 }));
  Object.assign(city, { population: 3, original_capital: false, occupied_from: 1, razing: false });
  Object.assign(city.detail!, { captured: true, raze_blocker: undefined });
  const home = { ...city, id: 92, name: 'Cusco', occupied_from: undefined, detail: null } as unknown as CityView;
  const text = (cities: CityView[], orders: Order[] = []) => {
    useGame.setState({ orders: [orders] });
    act(() => root.render(<CityPanel city={city} view={{ ...view, cities }} />));
    return container.textContent!;
  };
  const start: Order = { type: 'Raze', city: city.id, razing: true };
  expect(text([city, home])).toContain('+10 Food a turn');
  expect(text([city, home], [start])).toContain('+10 Food/turn');
  // Nothing left but this city, an occupied home, or one being razed or ordered to be.
  const none: [CityView[], Order[]][] = [
    [[city], []], [[city, { ...home, owner: 1, occupied_from: view.me }], []], [[city, { ...home, occupied_from: 1 }], []],
    [[city, { ...home, razing: true }], []], [[city, home], [{ type: 'Raze', city: home.id, razing: true }]],
  ];
  for (const [cities, orders] of none) {
    expect(text(cities, orders)).not.toContain('10 Food');
    expect(text(cities, [...orders, start])).not.toContain('10 Food');
  }
  text([city]);
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!.click());
  expect(container.querySelector('[data-testid="raze-confirm"]')!.textContent).toContain('You gain no Food: no other city of yours can take it.');

  const swiss = { ...home, id: 91, owner: 1, visible: true, capture_bounty: 240 } as CityView;
  const lost = { ...view, cities: [swiss, { ...home, owner: 1, occupied_from: view.me }] };
  lost.diplomacy = { ...view.diplomacy, met: view.players.map((p) => p.team) };
  act(() => root.render(<CityPanel city={swiss} view={lost} />));
  expect(container.querySelector('[data-testid="no-bounty"]')!.textContent).toBe('You gain no Food for capturing it: you have no unoccupied city.');
  expect(container.querySelector('.cp-bounty')).toBeNull();
  act(() => root.render(<TileCard view={lost} hex={swiss.pos} />));
  expect(container.textContent).not.toContain('Capture bounty');
});

it('a camp tile card promises Gold, or Food for the Inca unless Mit\u2019a is switched off', async () => {
  const { city, view } = await renderCity();
  const campPos = neighbors(city.pos)[0];
  view.barbarian_camps = [{ pos: campPos, visible: true }];
  const text = () => { act(() => root.render(<TileCard view={view} hex={campPos} />)); return container.querySelector('.barbarian-camp')!.textContent!; };
  expect(text()).toMatch(/50\s*Gold/);
  view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p));
  expect(text()).toMatch(/50\s*Food in your nearest city/);
  expect(text()).not.toContain('Gold');
  view.rule_experiments = { ...view.rule_experiments, faction_rules_off: ['inca_mita'] } as typeof view.rule_experiments;
  expect(text()).toMatch(/50\s*Gold/);
  // In sight with nobody on it: no guard to talk about. Remembered, or with a unit on it, the guard is the thing to beat.
  expect(text()).toMatch(/Nobody guards it\. Move a military unit in for 50\s*Gold\./);
  view.barbarian_camps = [{ pos: campPos, visible: false }];
  expect(text()).toMatch(/once its guard is gone/);
  view.barbarian_camps = [{ pos: campPos, visible: true }];
  view.units = [...view.units, { ...view.units[0], id: 9999, owner: 255, kind: 'Spearman', pos: campPos }];
  expect(text()).toMatch(/for 50\s*Gold once its guard is gone/);
  // The Inca get Food only while a city of theirs can take it.
  view.rule_experiments = { ...view.rule_experiments, faction_rules_off: [] } as typeof view.rule_experiments;
  expect(text()).toMatch(/for 50\s*Food in your nearest city once its guard is gone/);
  view.cities = view.cities.map((c) => ({ ...c, occupied_from: 1 }));
  for (const visible of [true, false]) {
    view.barbarian_camps = [{ pos: campPos, visible }];
    expect(text()).toContain('Clear it with a military unit once its guard is gone.');
  }
  // Rome on a legal city site sees the city-founding line both guarded and out of sight; an illegal site beside a city stays 50 Gold.
  const legalSite = view.tiles.map((_, i) => fromOffset(i % view.width, Math.floor(i / view.width)))
    .find((h) => siteBlocker(view, h) === null)!;
  const romeBase: PlayerView = {
    ...view,
    cities: view.cities.map((c) => ({ ...c, occupied_from: null })),
    players: view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Rome' } : p)),
    units: [...view.units, { ...view.units[0], id: 9998, owner: 255, kind: 'Spearman', pos: legalSite }],
  };
  for (const visible of [true, false]) {
    const v: PlayerView = { ...romeBase, barbarian_camps: [{ pos: legalSite, visible }] };
    act(() => root.render(<TileCard view={v} hex={legalSite} />));
    const card = container.querySelector('.barbarian-camp')!.textContent!;
    expect(card).toContain('Once its guard is gone, move in any military unit except a Scout to found a city there.');
    expect(card).not.toContain('50 Gold');
    const illegal: PlayerView = { ...romeBase, barbarian_camps: [{ pos: campPos, visible }] };
    act(() => root.render(<TileCard view={illegal} hex={campPos} />));
    expect(container.querySelector('.barbarian-camp')!.textContent!).toMatch(/for 50\s*Gold once its guard is gone/);
  }
  // The Celts and a teammate of the Celts get no Gold figure, guarded or out of sight.
  for (const players of [
    view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Celts' as const } : p)),
    view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Rome' as const } : p.id === 1 ? { ...p, faction: 'Celts' as const, team: view.team } : p)),
  ]) {
    for (const visible of [true, false]) {
      const v: PlayerView = { ...romeBase, players, barbarian_camps: [{ pos: legalSite, visible }] };
      act(() => root.render(<TileCard view={v} hex={legalSite} />));
      const card = container.querySelector('.barbarian-camp')!.textContent!;
      expect(card).toContain('Clear it with a military unit once its guard is gone.');
      expect(card).not.toContain('Gold');
    }
  }
});

it('shows public identity but no remembered city health or population under fog', async () => {
  const { city, view } = await renderCity();
  const fogged = { ...city, id: 90, owner: 2, name: 'Waypost Seven', visible: false, population_known: false,
    population: 7, hp: 17, strength: 99, walls: true, detail: null };
  const i = tileIndex(city.pos, view.width, view.height);
  view.tiles[i] = { ...view.tiles[i], visible: false, owner: 2 };
  view.cities = [fogged];
  act(() => root.render(<CityPanel city={fogged} view={view} />));
  expect(container.textContent).toContain('Waypost Seven');
  expect(container.querySelector('.cp-meta')).toBeNull();
  expect(container.querySelector('[data-testid="city-fire"]')).toBeNull();
  expect(container.querySelector('[data-testid="city-fog-walls"]')?.textContent).toBe('Walls I. ');
  act(() => root.render(<TileCard view={view} hex={city.pos} />));
  expect(container.textContent).toContain('Waypost Seven · Walls I · out of sight');
  expect(container.textContent).not.toContain('pop 7');
  expect(container.textContent).not.toContain('strength 99');
  expect(container.querySelector('[data-testid="city-fire"]')).toBeNull();
});

it('names a fogged rival\'s Walls with its own name on the panel and the tile card (#2176)', async () => {
  const { city, view } = await renderCity('India');
  const swiss = view.players.find((p) => p.team !== view.team)!;
  swiss.faction = 'Switzerland';
  // An empire you have not met keeps its own names hidden (unmetOwner.test.tsx).
  view.diplomacy = { ...view.diplomacy, met: [swiss.team] };
  const fogged = { ...city, id: 91, owner: swiss.id, name: 'Thun', visible: false, population_known: false, walls: true, walls_level: 2, detail: null };
  const i = tileIndex(city.pos, view.width, view.height);
  view.tiles[i] = { ...view.tiles[i], visible: false, owner: swiss.id };
  view.cities = [fogged];
  act(() => root.render(<CityPanel city={fogged} view={view} />));
  expect(container.querySelector('[data-testid="city-fog-walls"]')?.textContent).toBe('Alpine Redoubt II. ');
  act(() => root.render(<TileCard view={view} hex={city.pos} />));
  expect(container.textContent).toContain('Thun · Alpine Redoubt II · out of sight');
});

it('shows current population under fog when population_known is true without leaking health or strength', async () => {
  const { city, view } = await renderCity();
  const fogged = { ...city, id: 92, owner: 2, name: 'Pressburg', visible: false, population_known: true,
    population: 7, hp: 17, strength: 99, walls: true, detail: null };
  const i = tileIndex(city.pos, view.width, view.height);
  view.tiles[i] = { ...view.tiles[i], visible: false, owner: 2 };
  view.cities = [fogged];
  act(() => root.render(<CityPanel city={fogged} view={view} />));
  expect(container.textContent).toContain('Pressburg');
  expect(container.querySelector('.cp-population')?.textContent).toContain('7');
  expect(container.textContent).not.toContain('99');
  expect(container.querySelector('[data-testid="city-fire"]')).toBeNull();
  act(() => root.render(<TileCard view={view} hex={city.pos} />));
  expect(container.textContent).toContain('Pressburg · pop 7 · Walls I · out of sight');
  expect(container.textContent).not.toContain('strength 99');
});

it('shows teammate Printing Press fog wording on met tiles without a city and on met cities', async () => {
  const { city, view } = await renderCity('India');
  const rival = view.players.find((p) => p.team !== view.team)!;
  view.diplomacy = { ...view.diplomacy, met: [rival.team] };
  // Teammate shares Printing Press via map_expansion without knowing PrintingPress personally.
  view.research = { ...view.research, known: view.research.known.filter((t) => t !== 'PrintingPress') };
  view.map_expansion = { radius: 5, turns_to_next_ring: 4 };
  const openTileHex = neighbors(city.pos)[0]!;
  const openIdx = tileIndex(openTileHex, view.width, view.height);
  view.tiles[openIdx] = { ...view.tiles[openIdx], explored: true, visible: false, owner: rival.id };
  view.cities = [];
  act(() => root.render(<TileCard view={view} hex={openTileHex} />));
  expect(container.textContent).toContain('Out of sight: owner and improvements are current; other details may be old.');
  expect(container.textContent).not.toContain('population');

  const fogCity = { ...city, id: 93, owner: rival.id, name: 'Kazan', visible: false, population_known: true, population: 6, detail: null };
  const cityIdx = tileIndex(city.pos, view.width, view.height);
  view.tiles[cityIdx] = { ...view.tiles[cityIdx], explored: true, visible: false, owner: rival.id };
  view.cities = [fogCity];
  act(() => root.render(<TileCard view={view} hex={city.pos} />));
  expect(container.textContent).toContain('Out of sight: owner, population, improvements and Walls are current; other details may be old.');
});

it('labels the Walls bar with the owner\'s own name in the stat row (#2176)', async () => {
  const { city, view } = await renderCity('Switzerland');
  const walled = { ...city, walls: true, walls_level: 1, walls_hp: 100, walls_max_hp: 120 };
  act(() => root.render(<CityPanel city={walled} view={view} />));
  expect(container.querySelector('[data-testid="city-walls-label"]')?.textContent).toBe('Alpine Redoubt');
});

it("Egypt's upgrade line is priced in Food, and kept progress on a wonder it can't be quoted is a plain number", async () => {
  const { city, view } = await renderCity('Egypt');
  city.detail!.unavailable!.push({ item: { kind: 'Building', building: 'Mill' }, cost: 180, reason: 'Requires Granary', prerequisite_building: 'Granary', production_banked: 0 });
  const canal = { kind: 'Wonder', building: 'GrandCanal', tile: neighbors(city.pos)[1] } as const;
  city.detail!.production_banked = [{ item: canal, progress: 200 }];
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  const line = [...container.querySelectorAll('.upgrade-line')].find((x) => x.textContent!.includes('Mill'))!;
  expect([...line.querySelectorAll('[aria-label="Food"], [aria-label="Production"]')].map((x) => x.getAttribute('aria-label'))).toEqual(['Food']);
  expect(container.querySelector('[data-testid="city-banked"]')!.textContent).toMatch(/\)\u00a0200$/);

  // Queued behind another build, an unquoted wonder with kept progress explains why there is no turn count.
  const spear = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  Object.assign(city.detail!, { producing: spear.item, production_queue: [canal] });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('[data-testid="production-queue"] .queue-note')!.textContent).toBe('200 kept');
  expect(container.querySelector('[data-testid="production-queue"] .queue-turns')!.textContent).toBe("can't start here now");
});

it('shows a queued non-Grow project yield instead of no output after reordering', async () => {
  const { client, city } = await renderCity('Switzerland', undefined, 4);
  const state = client.debugState();
  const rawCity = state.cities.find((c) => c.id === city.id)!;
  for (const h of neighbors(rawCity.pos)) state.terrain[tileIndex(h, state.width, state.height)] = 'Hills';
  rawCity.buildings.push('Workshop');
  const view = client.view(0);
  const productive = view.cities.find((c) => c.id === city.id)!;
  useGame.setState({ views: [view] });
  act(() => root.render(<CityPanel city={productive} view={view} />));
  const scienceOpt = productive.detail!.options.find((o) => o.item.kind === 'Project' && o.item.project === 'Science')!;
  const expectedRate = projectRate('Science', scienceOpt.yields, 'Switzerland', productive.population, productive.detail!);
  expect(expectedRate).toMatch(/^\+[1-9]\d* Science\/turn$/);
  // Start the Science project, queue Spearman behind it, then move Spearman up so Science is queued #2.
  act(() => container.querySelector<HTMLButtonElement>('[data-item="p:Science"] button.prod')!.click());
  act(() => container.querySelector<HTMLButtonElement>('[data-item="u:Spearman"] button.queue-add')!.click());
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="Move Spearman up"]')!.click());
  const row = container.querySelector('[data-testid="production-queue"] li')!;
  expect(row.querySelector('.queue-name')!.textContent).toBe('Science project');
  const turns = row.querySelector('.queue-turns')!;
  expect(turns.textContent).toBe(expectedRate);
  expect(turns.textContent).not.toBe('no output');
  expect(turns.getAttribute('title')).toBeNull();
});

it('queues a nested building upgrade after its prerequisite', async () => {
  const { city, view } = await renderCity('Switzerland');
  const granary = { kind: 'Building', building: 'Granary' } as const;
  const mill = { kind: 'Building', building: 'Mill' } as const;
  city.detail!.unavailable!.push({ item: mill, cost: 180, reason: 'Requires Granary', prerequisite_building: 'Granary', production_banked: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-item="b:Mill"]')).toBeNull();
  expect(container.textContent).toMatch(/Leads to: Mill \(180\s*\)/);
  const queueUpgrade = container.querySelector<HTMLButtonElement>('.upgrade-queue')!;
  expect(queueUpgrade.getAttribute('aria-label')).toMatch(/^Queue Mill after /);
  act(() => queueUpgrade.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [granary, mill] }]);
});

/** The player's capital with Masonry known and, given `upgrades`, standing Walls with that many upgrades. */
const fortNames = [['India', 'Walls'], ['Switzerland', 'Alpine Redoubt'], ['Rome', 'Castrum']] as const;

async function renderWalledCity(upgrades: number | null, faction: Faction = 'India') {
  const { client, city } = await renderCity(faction);
  const state = client.debugState();
  if (!state.players[0].techs.includes('Masonry')) state.players[0].techs.push('Masonry');
  if (upgrades !== null) state.cities.find((x) => x.id === city.id)!.buildings.push('Walls');
  const view = client.view(0);
  const walled = view.cities.find((x) => x.id === city.id)!;
  // The test fixture has no upgrade count: set the one the panel reads.
  if (upgrades !== null) walled.walls_upgrades = upgrades;
  act(() => root.render(<CityPanel city={walled} view={view} />));
  return walled;
}

it('queues one Upgrade Walls per stack left, naming each queued copy by its stack', async () => {
  const city = await renderWalledCity(3);
  const upgrade = { kind: 'Building', building: 'UpgradeWalls' } as const;
  const button = () => container.querySelector<HTMLButtonElement>('[aria-label="Queue Upgrade Walls (+40%)"]')!;
  act(() => button().click());
  act(() => button().click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [upgrade, upgrade] }]);
  expect(button().disabled).toBe(true);
  expect(button().title).toBe('Every upgrade left is in the queue');
  expect(container.querySelector('[data-testid="production-queue"] li .queue-name')!.textContent).toBe('Upgrade Walls (+50%)');
  // The +50% copy is timed at its own price (560), not the next copy's.
  const rate = city.detail!.building_rate!;
  expect(rate).toBeGreaterThan(0);
  const turns = Math.ceil(upgradeWallsCost(4) / rate);
  expect(container.querySelector('[data-testid="production-queue"] li .queue-turns')!.textContent).toBe(`${turns} turn${turns === 1 ? '' : 's'}`);
});

it('prices Upgrade Walls like the core', async () => {
  const city = await renderWalledCity(0);
  const option = city.detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'UpgradeWalls')!;
  expect(option.cost).toBe(upgradeWallsCost(0));
  expect([0, 1, 2, 3, 4, 5].map(upgradeWallsCost)).toEqual([240, 320, 400, 480, 560, 560]);
});

it('queues Walls and then every Walls upgrade from the Walls card', async () => {
  const city = await renderWalledCity(null);
  const walls = { kind: 'Building', building: 'Walls' } as const;
  const upgrade = { kind: 'Building', building: 'UpgradeWalls' } as const;
  const button = () => container.querySelector<HTMLButtonElement>('.upgrade-queue[aria-label^="Queue Upgrade Walls"]')!;
  for (let i = 0; i < 6; i++) act(() => button().click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [walls, upgrade, upgrade, upgrade, upgrade, upgrade] }]);
  expect(button().disabled).toBe(true);
});

it.each(fortNames)('Queue all names the fort and adds every remaining upgrade for %s', async (faction, name) => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const city = await renderWalledCity(1, faction);
  const upgrade = { kind: 'Building', building: 'UpgradeWalls' } as const;
  const all = container.querySelector<HTMLButtonElement>('[data-item="b:UpgradeWalls"] [data-testid="queue-all"]')!;
  expect(all.textContent).toBe('Queue 4 upgrades');
  expect(all.getAttribute('aria-label')).toBe(`Queue all: 4 ${name} upgrades`);
  expect(all.title).toBe(`Add 4 ${name} upgrades to the end of the queue`);
  act(() => all.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [upgrade, upgrade, upgrade, upgrade] }]);
  // Nothing left to add: the link stays only to confirm, greyed out, then goes.
  const spent = container.querySelector<HTMLButtonElement>('[data-item="b:UpgradeWalls"] [data-testid="queue-all"]')!;
  expect(spent.textContent).toContain('Queued 4');
  expect(spent.disabled).toBe(true);
});

it('Queue all on unbuilt Walls adds the Walls and every upgrade', async () => {
  const city = await renderWalledCity(null);
  const walls = { kind: 'Building', building: 'Walls' } as const;
  const upgrade = { kind: 'Building', building: 'UpgradeWalls' } as const;
  const all = container.querySelector<HTMLButtonElement>('[data-item="b:Walls"] [data-testid="queue-all"]')!;
  expect(all.textContent).toBe('Queue Walls + 5 upgrades');
  expect(all.getAttribute('aria-label')).toBe('Queue all: Walls and 5 upgrades');
  act(() => all.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [walls, upgrade, upgrade, upgrade, upgrade, upgrade] }]);
});

it('Queue all on a terrain improvement adds every free tile, nearest first, and stops at a full queue', async () => {
  const { client, city } = await renderCity();
  const state = client.debugState();
  state.resource = state.terrain.map(() => null);
  state.players[0].techs = [...new Set([...state.players[0].techs, 'Irrigation' as const])];
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  const farms = c.detail!.options.filter((o) => o.item.kind === 'Improvement' && o.item.improvement === 'Farm' && !o.improvement?.resource && !o.improvement?.repair);
  expect(farms.length).toBeGreaterThan(1);
  act(() => root.render(<CityPanel city={c} view={view} />));
  const all = container.querySelector<HTMLButtonElement>('[data-terrain-place="Farm"] [data-testid="queue-all"]')!;
  expect(all.textContent).toBe(`Queue all ${farms.length}`);
  act(() => all.click());
  const order = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue');
  const queued = order && order.type === 'SetProductionQueue' ? order.queue : [];
  expect(queued).toHaveLength(farms.length);
  expect(new Set(queued.map((i) => JSON.stringify(i))).size).toBe(farms.length);
  expect(queued.every((i) => i.kind === 'Improvement' && i.improvement === 'Farm')).toBe(true);
  const dist = (i: (typeof queued)[number]) => i.kind === 'Improvement' ? Math.max(Math.abs(i.tile.q - c.pos.q), Math.abs(i.tile.r - c.pos.r), Math.abs(i.tile.q + i.tile.r - c.pos.q - c.pos.r)) : 0;
  expect(queued.map(dist)).toEqual([...queued.map(dist)].sort((a, b) => a - b));
  // Every Farm tile is claimed: the card stays only to confirm, with Build disabled, then goes.
  const spentCard = container.querySelector<HTMLElement>('[data-terrain-place="Farm"]')!;
  expect(spentCard.querySelector('[data-testid="queue-all"]')!.textContent).toContain(`Queued ${farms.length}`);
  expect(spentCard.querySelector<HTMLButtonElement>('button.prod')!.disabled).toBe(true);

  // With room for only two, it adds two.
  const full = Array.from({ length: 48 }, () => ({ kind: 'Unit' as const, unit: 'Scout' as const }));
  act(() => useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: full }]] }));
  act(() => root.render(<CityPanel city={c} view={view} />));
  act(() => container.querySelector<HTMLButtonElement>('[data-terrain-place="Farm"] [data-testid="queue-all"]')!.click());
  const after = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue');
  expect(after && after.type === 'SetProductionQueue' ? after.queue.length : 0).toBe(50);
});

it('Queue all on stacked Saltpetre Works renders one card and adds every Niter deposit', async () => {
  const { client, city } = await renderCity();
  const state = client.debugState();
  state.resource = state.terrain.map(() => null);
  const own = city.detail!.territory.filter((h) => h.q !== city.pos.q || h.r !== city.pos.r).slice(0, 3);
  for (const h of own) { state.terrain[idxOf(state, h)] = 'Plains'; state.resource[idxOf(state, h)] = 'Niter'; }
  state.players[0].techs = [...new Set([...state.players[0].techs, 'Gunpowder' as const])];
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  act(() => root.render(<CityPanel city={c} view={view} />));
  const group = container.querySelector('[data-testid="improvements-group"]')!;
  const niterCards = [...group.querySelectorAll('.production-choice')].filter((el) => el.textContent?.includes('Saltpetre Works'));
  expect(niterCards).toHaveLength(1);
  expect(niterCards[0]!.textContent).toContain('· 3 to improve');
  const buttons = () => [...container.querySelectorAll<HTMLButtonElement>('[data-testid="queue-all"]')].filter((b) => b.getAttribute('aria-label')!.includes('Saltpetre Works'));
  expect(buttons().map((b) => b.textContent)).toEqual(['Queue all 3']);
  act(() => buttons()[0]!.click());
  const order = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue');
  const queued = order && order.type === 'SetProductionQueue' ? order.queue : [];
  expect(queued.map((i) => i.kind === 'Improvement' && [i.improvement, i.tile.q, i.tile.r].join()).sort()).toEqual(own.map((h) => ['SaltpetreWorks', h.q, h.r].join()).sort());
});

it('stacks identical Farm, Wheat cards into one card, advances after Build/+Queue, and respects map picks', async () => {
  const { client, city } = await renderCity();
  const state = client.debugState();
  state.resource = state.terrain.map(() => null);
  const [wheatA, wheatB] = city.detail!.territory.filter((h) => h.q !== city.pos.q || h.r !== city.pos.r).slice(0, 2);
  for (const h of [wheatA!, wheatB!]) {
    state.terrain[idxOf(state, h)] = 'Plains';
    state.resource[idxOf(state, h)] = 'Wheat';
  }
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  act(() => root.render(<CityPanel city={c} view={view} />));

  const wheatCards = () => [...container.querySelectorAll<HTMLElement>('[data-testid="improvements-group"] .production-choice')]
    .filter((el) => el.textContent?.includes('Farm, Wheat'));
  expect(wheatCards()).toHaveLength(1);
  expect(wheatCards()[0]!.dataset.resourceStack).toBe('Farm:Wheat');
  expect(wheatCards()[0]!.dataset.terrainPlace).toBeUndefined();
  expect(wheatCards()[0]!.textContent).toContain('· 2 to improve');
  expect(wheatCards()[0]!.querySelector('[data-testid="queue-all"]')?.textContent).toBe('Queue all 2');

  // Picking the second Wheat tile on the map switches the stacked card to that tile.
  act(() => useGame.setState({ improve: { hover: null, pick: wheatB! } }));
  act(() => root.render(<CityPanel city={c} view={view} />));
  expect(wheatCards()).toHaveLength(1);
  expect(wheatCards()[0]!.dataset.item).toBe(`i:Farm:${wheatB!.q},${wheatB!.r}`);
  expect(wheatCards()[0]!.dataset.picked).toBe('true');

  // Clicking Build queues wheatB and advances the single card to wheatA with badge 1.
  act(() => wheatCards()[0]!.querySelector<HTMLButtonElement>('button.prod')!.click());
  act(() => useGame.setState({ improve: { hover: null, pick: null } }));
  act(() => root.render(<CityPanel city={c} view={view} />));
  expect(wheatCards()).toHaveLength(1);
  expect(wheatCards()[0]!.dataset.item).toBe(`i:Farm:${wheatA!.q},${wheatA!.r}`);
  expect(wheatCards()[0]!.textContent).not.toContain('to improve');
  expect(wheatCards()[0]!.querySelector('[data-testid="queue-all"]')).toBeNull();
  expect(wheatCards()[0]!.querySelector('.queue-badge')?.textContent).toBe('1');

  // Picking the already-queued wheatB on the map still lights the stacked card, while keeping Build aimed at free wheatA.
  act(() => useGame.setState({ improve: { hover: null, pick: wheatB! } }));
  act(() => root.render(<CityPanel city={c} view={view} />));
  expect(wheatCards()).toHaveLength(1);
  expect(wheatCards()[0]!.dataset.picked).toBe('true');
  expect(wheatCards()[0]!.dataset.item).toBe(`i:Farm:${wheatA!.q},${wheatA!.r}`);

  // Shift+clicking queues wheatA as well; card stays with ×2 and both tiles in the queue.
  act(() => wheatCards()[0]!.querySelector<HTMLButtonElement>('button.prod')!.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  act(() => root.render(<CityPanel city={c} view={view} />));
  const order = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue');
  const queued = order && order.type === 'SetProductionQueue' ? order.queue : [];
  expect(queued).toEqual([
    { kind: 'Improvement', improvement: 'Farm', tile: wheatB! },
    { kind: 'Improvement', improvement: 'Farm', tile: wheatA! },
  ]);
  expect(wheatCards()).toHaveLength(1);
  expect(wheatCards()[0]!.querySelector('.queue-badge')?.textContent).toBe('×2');
});

it('confirms queueing one tile on a stacked improvement card and keeps Queue all strictly nearest-first', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const { client, city } = await renderCity();
  const state = client.debugState();
  state.resource = state.terrain.map(() => null);
  const nearWheat = neighbors(city.pos)[0]!;
  const farWheat = { q: city.pos.q + 2, r: city.pos.r };
  const thirdWheat = { q: city.pos.q + 2, r: city.pos.r - 1 };
  for (const h of [nearWheat, farWheat, thirdWheat]) {
    const i = idxOf(state, h);
    state.owner[i] = 0;
    state.tileCity[i] = city.id;
    state.terrain[i] = 'Plains';
    state.resource[i] = 'Wheat';
  }
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  // Give the farther tile kept progress: the card shows it first, while Queue all still queues nearest-first.
  const patchedCity = {
    ...c,
    detail: {
      ...c.detail!,
      options: c.detail!.options.map((o) =>
        o.item.kind === 'Improvement' && o.item.tile.q === farWheat.q && o.item.tile.r === farWheat.r
          ? { ...o, production_banked: 12, production_stored: 12 }
          : o),
    },
  };
  act(() => root.render(<CityPanel city={patchedCity} view={view} />));
  const wheatCard = () => container.querySelector<HTMLElement>('[data-resource-stack="Farm:Wheat"]')!;
  expect(wheatCard().dataset.item).toBe(`i:Farm:${farWheat.q},${farWheat.r}`);
  expect(wheatCard().querySelector('.prod-progress')?.textContent).toMatch(/^12\/\d+ kept$/);

  // Shift+click queues farWheat and flashes "Queued #1" + screen-reader status naming farWheat even as the card advances to nearWheat.
  act(() => wheatCard().querySelector<HTMLButtonElement>('button.prod')!.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  act(() => root.render(<CityPanel city={patchedCity} view={view} />));
  expect(wheatCard().dataset.item).toBe(`i:Farm:${nearWheat.q},${nearWheat.r}`);
  expect(wheatCard().querySelector('.prod-go')?.textContent).toContain('Queued #1');
  expect(wheatCard().querySelector('.sr-only[role="status"]')?.textContent).toMatch(/Farm, Wheat · 2\u00a0tiles\u00a0.*: Queued #1 in the queue/);

  // Reset orders and verify Queue all queues strictly nearest-first (nearWheat before farWheat/thirdWheat).
  act(() => useGame.setState({ orders: [[]] }));
  act(() => root.render(<CityPanel city={patchedCity} view={view} />));
  act(() => wheatCard().querySelector<HTMLButtonElement>('[data-testid="queue-all"]')!.click());
  const order = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue');
  const queued = order && order.type === 'SetProductionQueue' ? order.queue : [];
  expect(queued).toHaveLength(3);
  expect(queued[0]).toEqual({ kind: 'Improvement', improvement: 'Farm', tile: nearWheat });

  // Non-stacked cards keep their card-specific screen-reader name on queue flash (e.g. Reinforce Walls, not Walls).
  act(() => useGame.setState({ orders: [[]] }));
  const baseOpt = c.detail!.options[0]!;
  const walledCity = {
    ...c,
    walls: true,
    walls_level: 1,
    walls_hp: 60,
    walls_max_hp: 100,
    detail: {
      ...c.detail!,
      options: [
        ...c.detail!.options.filter((o) => !(o.item.kind === 'Building' && o.item.building === 'Walls')),
        { ...baseOpt, item: { kind: 'Building' as const, building: 'Walls' as const }, cost: 100, turns: 4 },
      ],
    },
  };
  act(() => root.render(<CityPanel city={walledCity} view={view} />));
  const reinforceCard = container.querySelector<HTMLElement>('[data-item="b:Walls"]')!;
  act(() => reinforceCard.querySelector<HTMLButtonElement>('button.prod')!.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(reinforceCard.querySelector('.sr-only[role="status"]')?.textContent).toBe(`Reinforce ${itemName({ kind: 'Building', building: 'Walls' }, view.players[0]!.faction)}: Queued #1 in the queue`);
});

it('keeps distinct resource improvements separate (different resources, repairs, or yield-changing replacements)', async () => {
  const { client, city } = await renderCity();
  const state = client.debugState();
  state.resource = state.terrain.map(() => null);
  const tiles = city.detail!.territory.filter((h) => h.q !== city.pos.q || h.r !== city.pos.r).slice(0, 6);
  const [ironTile, copperTile, coalBare, coalOnFarm, wheatFresh, wheatRepair] = tiles;
  state.terrain[idxOf(state, ironTile!)] = 'Hills';
  state.resource[idxOf(state, ironTile!)] = 'Iron';
  state.terrain[idxOf(state, copperTile!)] = 'Hills';
  state.resource[idxOf(state, copperTile!)] = 'Copper';
  state.terrain[idxOf(state, coalBare!)] = 'Hills';
  state.resource[idxOf(state, coalBare!)] = 'Coal';
  state.terrain[idxOf(state, coalOnFarm!)] = 'Hills';
  state.resource[idxOf(state, coalOnFarm!)] = 'Coal';
  state.terrain[idxOf(state, wheatFresh!)] = 'Plains';
  state.resource[idxOf(state, wheatFresh!)] = 'Wheat';
  state.terrain[idxOf(state, wheatRepair!)] = 'Plains';
  state.resource[idxOf(state, wheatRepair!)] = 'Wheat';
  state.players[0].techs = [...new Set([...state.players[0].techs, 'Mining' as const, 'IronWorking' as const, 'Industrialization' as const])];
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  const zeroYields = { food: 0, production: 0, gold: 0, science: 0 };
  // Simulate coalOnFarm replacing an existing Farm (different city gain than coalBare) and wheatRepair being pillaged.
  const patchedCity = {
    ...c,
    detail: {
      ...c.detail!,
      options: c.detail!.options.map((o) => {
        if (o.item.kind !== 'Improvement') return o;
        if (o.item.tile.q === coalOnFarm!.q && o.item.tile.r === coalOnFarm!.r) {
          return { ...o, gain: { total: { ...zeroYields, food: -1, production: 3 }, shares_food: false } };
        }
        if (o.item.tile.q === coalBare!.q && o.item.tile.r === coalBare!.r) {
          return { ...o, gain: { total: { ...zeroYields, production: 3 }, shares_food: false } };
        }
        if (o.item.tile.q === wheatRepair!.q && o.item.tile.r === wheatRepair!.r && o.improvement) {
          return { ...o, cost: Math.floor(o.cost / 2), improvement: { ...o.improvement, repair: true } };
        }
        return o;
      }),
    },
  };
  act(() => root.render(<CityPanel city={patchedCity} view={view} />));
  const group = container.querySelector('[data-testid="improvements-group"]')!;
  // Iron and Copper are different resources on Mine: neither stacks with the other or gets Queue all.
  const ironCards = [...group.querySelectorAll('.production-choice')].filter((el) => el.textContent?.includes('Mine, Iron'));
  const copperCards = [...group.querySelectorAll('.production-choice')].filter((el) => el.textContent?.includes('Mine, Copper'));
  const coalCards = [...group.querySelectorAll('.production-choice')].filter((el) => el.textContent?.includes('Mine, Coal'));
  const wheatCards = [...group.querySelectorAll('.production-choice')].filter((el) => el.textContent?.includes('Farm, Wheat'));
  expect(ironCards).toHaveLength(1);
  expect(copperCards).toHaveLength(1);
  expect(ironCards[0]!.querySelector('[data-testid="queue-all"]')).toBeNull();
  expect(copperCards[0]!.querySelector('[data-testid="queue-all"]')).toBeNull();
  // Coal on bare Hills and Coal replacing a Farm have different gains: kept as two separate cards.
  expect(coalCards).toHaveLength(2);
  // A fresh Wheat Farm and a half-cost pillaged Wheat Farm repair stay separate.
  expect(wheatCards).toHaveLength(2);
});

/** The claim phrase's tooltip text ("Ring N. ... Claims the nearest ring first ..."): pinned open by a click. */
function claimRuleText(): string {
  if (!document.querySelector('[data-testid="claim-rule"]')) {
    const phrase = [...container.querySelectorAll<HTMLElement>('[data-testid="city-growth"] .tip-trigger')].find((el) => el.textContent?.startsWith('claims'))!;
    act(() => phrase.click());
  }
  return document.querySelector('[data-testid="claim-rule"]')!.textContent ?? '';
}

it('says something when the growth bar is hovered, not an empty bubble', async () => {
  await renderCity();
  const bar = container.querySelector<HTMLElement>('[data-testid="city-growth"]')!.closest<HTMLElement>('.tip-trigger')!;
  const hint = document.getElementById(bar.getAttribute('aria-describedby')!)!;
  expect(hint.textContent).toMatch(/^Grows at \d+.*Each growth claims one more tile\.$/);
});

it('shows the next claim on the territory bar, and automatic priorities without focus controls', async () => {
  const { city } = await renderCity();
  expect(claimRuleText()).toMatch(/^Ring [1-3]\. .*Claims the nearest ring first, then the best tile for your focus \(Balanced, no active build\)/);
  const next = city.detail!.next_claim!.tile;
  // Named by terrain and direction from the city, never raw coordinates, with what it adds.
  expect(container.querySelector('[data-testid="city-growth"]')!.textContent).toMatch(/Grows to 2 · claims \w+ (N|NE|E|SE|S|SW|W|NW) · unlocks Settler/);
  // The ring lives in the tooltip, never on the one-line label.
  expect(container.querySelector('[data-testid="city-growth"] .pbar-label')!.textContent).not.toMatch(/ring/);
  // What it adds sits under the bar, as icons with counts, beside the numbers.
  expect(container.querySelector('[data-testid="city-growth"] .pbar-foot-left')!.textContent).toMatch(/^Next tile\+\d+/);
  expect(container.querySelector('[data-testid="city-growth"] .pbar-foot-right')!.textContent).toMatch(/^\d+\/\d+ · \d+ turns?$/);
  expect(container.textContent).not.toContain(`q ${next.q}, r ${next.r}`);
  // The border meter is gone: territory is counted as tiles worked and owned.
  expect(container.querySelector('[data-testid="city-borders"]')).toBeNull();
  expect(container.querySelector('[data-testid="city-territory"]')!.textContent).toMatch(/^\d+ worked · \d+ owned$/);
  act(() => container.querySelector<HTMLElement>('.cp-economy summary')!.click());
  act(() => container.querySelector<HTMLElement>('.cp-territory .tip-trigger')!.click());
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain(TILE_RELEASE_RULE);
  const labels = [...container.querySelectorAll('button')].map((b) => b.textContent);
  expect(labels).not.toContain('Balanced');
  expect(labels).not.toContain('Growth');
  expect(labels).not.toContain('Production');
});

it('previews build-derived yields and explains the Settler population gate', async () => {
  const { city } = await renderCity();
  const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
  const option = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  // Population is territory: every owned tile is worked whatever the build, so the build changes
  // only which tile the next growth claims, never today's yields.
  expect(option.yields.total).toEqual(city.detail!.yields.total);
  act(() => useGame.setState({ orders: [[{ type: 'SetProduction', city: city.id, item: spearman }]] }));
  expect(claimRuleText()).toContain('(Production, from building Spearman)');
  expect(claimRuleText()).toContain('Preview after Ready');
  expect(container.querySelectorAll('.cp-yield b')[1].textContent).toBe(String(option.yields.total.production));
  expect(container.querySelectorAll('.cp-yield b')[0].textContent).toBe(signed(option.yields.total.food - 2 * city.population));
  const summary = container.querySelector('.cp-economy > summary')!;
  // The closed Tiles summary stays compact while the city's yields remain visible.
  expect(summary.textContent).toContain('Tiles');
  expect([...document.querySelectorAll('[role="tooltip"]')].some((t) => t.textContent?.includes('8 × Production'))).toBe(true);
  // At population 1 a Settler can't be chosen: its card is greyed out with the reason and the growth forecast.
  const settler = container.querySelector('.production-choice[data-item="u:Settler"]')!;
  expect(settler.getAttribute('data-unavailable')).toBe('true');
  expect(settler.querySelector('.prod-unavailable')!.textContent).toMatch(new RegExp(`^Needs 2 population · ${city.name} grows to 2 in \\d+ turns?$`));
  act(() => useGame.setState({ orders: [[]] }));
  expect(claimRuleText()).toContain('(Balanced, no active build)');
  expect(claimRuleText()).not.toContain('Preview after Ready');
});

it('drops the claim from the territory bar when there is no free tile', async () => {
  const { city, view } = await renderCity();
  city.detail!.next_claim = null;
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-growth"]')!.textContent).not.toContain('claims');
});

it('says a claim beyond the work radius only blocks rivals', async () => {
  const { city, view } = await renderCity();
  city.detail!.next_claim = { ...city.detail!.next_claim!, worked: false };
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-growth"]')!.textContent).toMatch(/claims \w+ \w+/);
  expect(claimRuleText()).toMatch(/^Ring \d\. Beyond 3 tiles from the city: claimed but not worked/);
  expect(container.querySelector('[data-testid="city-growth"] .pbar-foot-left')!.textContent).toBe('Next tile · no yield · blocks rivals');
});

it('has a Buy a tile button that opens placement, then shows the queued tile with its cost chip and a Cancel', async () => {
  const { client, city: before } = await renderCity();
  client.debugState().players[0].gold = 500;
  const view = client.view(0), city = view.cities.find((c) => c.id === before.id)!, d = city.detail!;
  const edit = vi.fn((change: (orders: any[]) => any[]) => useGame.setState({ orders: [change(useGame.getState().orders[0])] }));
  act(() => useGame.setState({ views: [view], editOrders: edit as any }));
  act(() => root.render(<CityPanel city={city} view={view} />));
  const first = d.buyable_tiles[0];
  const control = () => container.querySelector<HTMLElement>('[data-testid="city-buy-tile"]')!;
  const button = control() as HTMLButtonElement;
  expect(button.tagName).toBe('BUTTON');
  expect(button.textContent).toBe(`Buy a tile · from ${first.price} Gold`);
  expect(button.disabled).toBe(false);
  expect(useGame.getState().place).toBeNull();
  act(() => button.click());
  expect(useGame.getState().place).toMatchObject({ city: city.id, building: null, intent: 'tile' });
  expect(container.querySelector('[data-testid="city-placement"]')!.textContent).toContain(`Tap a highlighted tile to buy it for ${city.name}`);
  act(() => useGame.getState().set({ place: null }));
  act(() => useGame.setState({ orders: [[{ type: 'BuyTile', city: city.id, tile: first.tile }]] }));
  expect(control().textContent).toContain('Buying ');
  expect(control().querySelector('.cost-chip')!.textContent).toContain(`−${first.price}`);
  const cancel = [...control().querySelectorAll('button')].find((b) => b.textContent === 'Cancel')!;
  act(() => cancel.click());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(control().tagName).toBe('BUTTON');
  expect(control().textContent).toContain('Buy a tile · from');
});

it('disables Buy a tile and says why in place: short of Gold, or a core blocker', async () => {
  const { client, city: before } = await renderCity();
  client.debugState().players[0].gold = 5;
  const view = client.view(0), city = view.cities.find((c) => c.id === before.id)!;
  act(() => useGame.setState({ views: [view] }));
  act(() => root.render(<CityPanel city={city} view={view} />));
  const button = () => container.querySelector<HTMLButtonElement>('button[data-testid="city-buy-tile"]')!;
  expect(button().disabled).toBe(true);
  const reason = () => container.querySelector('.city-borders-reason')?.textContent;
  expect(button().textContent).toBe('Buy a tile');
  expect(reason()).toMatch(/^Need \d+ more Gold$/);
  const blocked = { ...city, detail: { ...city.detail!, buy_tile_blocker: `${city.name} already bought something this turn` } };
  act(() => root.render(<CityPanel city={blocked} view={view} />));
  expect(button().textContent).toBe('Buy a tile');
  expect(reason()).toBe('Already bought this turn');
  const empty = { ...city, detail: { ...city.detail!, buyable_tiles: [] } };
  act(() => root.render(<CityPanel city={empty} view={view} />));
  expect(reason()).toBe('No free tile in reach');
  const wording = { ...city, detail: { ...city.detail!, buy_tile_blocker: `${city.name} has no free tile to buy within 3 tiles of the city.` } };
  act(() => root.render(<CityPanel city={wording} view={view} />));
  expect(reason()).toBe('No free tile in reach');
  const odd = { ...city, detail: { ...city.detail!, buy_tile_blocker: 'Something unmapped and rather long that must wrap and not be clipped' } };
  act(() => root.render(<CityPanel city={odd} view={view} />));
  expect(reason()).toBe('Something unmapped and rather long that must wrap and not be clipped');
});

it('shows starvation in red with the turns until a population is lost, from the core forecast', async () => {
  const { city, view } = await renderCity();
  Object.assign(city, { population: 3 });
  Object.assign(city.detail!, { turns_to_grow: null, turns_to_starve: 4 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const growth = container.querySelector('[data-testid="city-growth"]')!;
  expect(growth.classList.contains('bad')).toBe(true);
  expect(growth.textContent).toContain('Starving');
  expect(growth.textContent).toContain('−1 population in 4');
  act(() => growth.closest<HTMLElement>('.tip-trigger')!.click());
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('Build a Farm or a Granary to add Food.');
  // Where corruption takes a share, it names what the advisor names: the building that really adds Food (#4755).
  const none = { food: 0, production: 0, gold: 0, science: 0 };
  const office = { ...city.detail!.options[0], item: { kind: 'Building' as const, building: 'Market' as const }, resource_blocker: null, gain: { total: { ...none, food: 8 }, won_back: none, after: city.detail!.yields } };
  const corruption = { distance: 15, lost: { ...none, food: 12 }, at_minimum: false, at_limit: true, shares_food: false };
  const corrupt = { ...city, detail: { ...city.detail!, corruption, options: [office] } };
  act(() => root.render(<CityPanel city={corrupt} view={view} />));
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('Build a Revenue Office to add Food.');
});

it('shows a damaged city healing 20 a turn, and says why when an enemy is adjacent', async () => {
  const { city, view } = await renderCity();
  expect(container.querySelector('[data-testid="city-heal"]')).toBeNull();
  Object.assign(city, { hp: 110 });
  Object.assign(city.detail!, { turns_to_heal: 5, heal_blocked: false });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const heal = container.querySelector('[data-testid="city-heal"]')!;
  expect(heal.textContent).toContain('Healing');
  expect(heal.textContent).toContain('Healing · +20 a turn · full in 5 turns');
  expect(heal.querySelector('[role="progressbar"]')?.getAttribute('aria-valuenow')).toBe('110');
  expect(heal.classList.contains('paused')).toBe(false);
  Object.assign(city.detail!, { heal_blocked: true });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="city-heal"]')!.textContent).toContain('Not healing: an enemy military unit is next to it');
  expect(container.querySelector('[data-testid="city-heal"]')!.classList.contains('paused')).toBe(true);
});

it('shows passive Walls repair status in the walls tooltip', async () => {
  const { city, view } = await renderCity();
  Object.assign(city, { walls: true, walls_level: 1, walls_hp: 60, walls_max_hp: 100 });
  Object.assign(city.detail!, { walls_repair_in: 3, walls_repair_blocked: false });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const wallsTip = () => container.querySelector('[data-testid="city-walls-bar"]')!.closest<HTMLElement>('.tip-trigger')!;
  act(() => wallsTip().click());
  // Bar first, qualifiers in brackets, under the faction's name for its Walls; two sentences at most (UI review of PR 2118).
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toBe('Alpine Redoubt 60 of 100 (level I, 0 of 5 upgrades). Automatic repair starts in 3 turns.');

  Object.assign(city.detail!, { walls_repair_in: 0, walls_repair_blocked: false });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('Repairing +20 a turn.');

  Object.assign(city.detail!, { walls_repair_in: 0, walls_repair_blocked: true });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('An adjacent enemy stops automatic repair.');
});

it('shows rebuild countdown and mending status for breached Walls of Constantinople without a 0/0 bar', async () => {
  const { city, view } = await renderCity();
  Object.assign(city, { walls: false, walls_level: 0, walls_hp: 0, walls_max_hp: 0, constantinople_walls: true });
  Object.assign(city.detail!, { walls_repair_in: 4, walls_repair_blocked: false });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const bar = container.querySelector('[data-testid="city-walls-bar"]')!;
  expect(bar.textContent).toBe('Breached');
  expect(bar.parentElement!.textContent).not.toContain('/0');
  const wallsTip = bar.closest<HTMLElement>('.tip-trigger')!;
  act(() => wallsTip.click());
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('Rebuild starts in 4 turns.');

  Object.assign(city.detail!, { walls_repair_in: 1 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('Rebuild starts next turn.');

  Object.assign(city.detail!, { walls_repair_in: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toContain('Rebuilding at 10% this turn.');
});

it('names what the next population unlocks on the growth bar, with a tooltip explaining why', async () => {
  const { city } = await renderCity();
  // Population 1: the core lists the Settler at 2.
  expect(city.detail!.population_unlocks).toContainEqual({ population: 2, item: { kind: 'Unit', unit: 'Settler' } });
  const growth = container.querySelector('[data-testid="city-growth"]')!;
  expect(growth.textContent).toMatch(/^Grows to 2 · claims .* · unlocks Settler/);
  expect(growth.querySelector('[role="progressbar"]')!.getAttribute('aria-valuemax')).toBe(String(city.detail!.growth_threshold));
  // The unlock note on the label itself (distinct from the growth-math breakdown that wraps the
  // whole bar) explains the rule generically: a Settler costs population, so it needs a bigger city.
  const unlockTip = [...growth.querySelectorAll<HTMLElement>('.tip-trigger')].find((el) => el.textContent?.startsWith('unlocks'))!;
  act(() => unlockTip.click());
  expect(document.querySelector('[aria-label="Breakdown"]')?.textContent)
    .toContain('Settlers cost 1 population, so a city must reach size 2 before it can build one.');
});

it('counts the tiles it works against the tiles it owns', async () => {
  const { city } = await renderCity();
  const counts = container.querySelector('[data-testid="city-territory"]')!;
  expect(counts.textContent).toBe(`${city.detail!.yields.worked.length} worked · ${city.detail!.territory.length - 1} owned`);
});

it('shows Standard growth tooltip constants', async () => {
  const { city, view } = await renderCity();
  act(() => root.render(<CityPanel city={city} view={view} />));
  // The growth breakdown is rich: it opens pinned on click rather than as a hover bubble.
  const growth = [...container.querySelectorAll<HTMLElement>('.tip-trigger')].find((el) => el.querySelector('[data-testid="city-growth"]'))!;
  act(() => growth.click());
  expect(document.querySelector('[aria-label="Breakdown"]')?.textContent).toContain(`The first growth costs ${FIRST_GROWTH} Food. After that, each growth costs 30 Food plus 16 for every population above 1`);
  expect(document.querySelector('[aria-label="Breakdown"]')?.textContent).not.toContain('Nutrient Synthesis');
});

it('shows every Buy price as a spend chip on the button, and the chosen buy against the treasury (G16)', async () => {
  const { city, view } = await renderCity();
  const buy = container.querySelector<HTMLButtonElement>('.production-choice[data-item="u:Spearman"] .btn-buy')!;
  const price = Number(buy.getAttribute('aria-label')!.match(/for (\d+) Gold/)![1]);
  expect(buy.querySelector('.cost-chip .sr-only')!.textContent).toBe(`Costs ${price} Gold`);
  act(() => {
    useGame.setState({ orders: [[{ type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }]] });
    root.render(<CityPanel city={city} view={view} />);
  });
  expect(container.querySelector('.production-choice[data-item="u:Spearman"] .btn-buy')!.getAttribute('aria-label')).toBe('Cancel buying Spearman');
  const chosen = container.querySelector('.production-choice[data-item="u:Spearman"] .btn-buy.active .cost-chip .sr-only')!;
  // This fixture's treasury is short: the chosen card shows the spend against the treasury.
  const after = view.economy.gold - price;
  expect(chosen.textContent).toBe(`Costs ${price} Gold (${view.economy.gold} → ${after < 0 ? `−${-after}, debt` : after})`);
});

it('a queued Buy is named under Now producing with its price and when it arrives, and Cancel takes it back', async () => {
  const { city } = await renderCity('Switzerland', 5000);
  expect(container.querySelector('[data-testid="pending-purchase"]')).toBeNull();
  const buy = container.querySelector<HTMLButtonElement>('.production-choice[data-item="u:Spearman"] .btn-buy')!;
  const price = Number(buy.getAttribute('aria-label')!.match(/for (\d+) Gold/)![1]);
  act(() => buy.click());
  const line = container.querySelector('[data-testid="pending-purchase"]')!;
  expect(line.textContent).toContain(`Buying Spearman for ${price} Gold. It arrives when the turn ends.`);
  act(() => line.querySelector('button')!.click());
  expect(useGame.getState().orders[0].some((o) => o.type === 'BuyItem' && o.city === city.id)).toBe(false);
  expect(container.querySelector('[data-testid="pending-purchase"]')).toBeNull();
});

it('a Buy names every material it takes, but not those the build in progress already set aside', async () => {
  const { client, city, view } = await renderCity('Switzerland', 5000);
  // The host accepts these staged purchases at the prices in the view. The local game lacks the required technology.
  useGame.setState({ client: Object.create(client, { kind: { value: 'remote' }, validate: { value: () => [] } }) });
  const spearman = city.detail!.options.find((o) => sameItem(o.item, { kind: 'Unit', unit: 'Spearman' }))!;
  const show = (item: ProductionItem, producing = false) => {
    useGame.setState({ notice: null });
    const next = structuredClone(view), c = next.cities.find((x) => x.id === city.id)!;
    next.rule_experiments = { ...next.rule_experiments, industry: true };
    next.stockpiles = [stockRow('Microchips', 40), stockRow('Munitions', 40), stockRow('Oil', 40), stockRow('Iron', 60)];
    c.detail!.options = [{ ...spearman, item }];
    c.detail!.unavailable = [];
    if (producing) c.detail!.producing = item;
    useGame.setState({ views: [next], orders: [[]] });
    act(() => root.render(<CityPanel city={c} view={next} />));
    act(() => container.querySelector<HTMLButtonElement>('.production-choice .btn-buy')!.click());
    return useGame.getState().notice?.text;
  };
  expect(show({ kind: 'Unit', unit: 'JetBomber' })).toMatch(/ for \d+ Gold, 30 Microchips, 30 Munitions and 10 Oil\.$/);
  expect(container.querySelector('[data-testid="pending-purchase"]')!.textContent).toMatch(/ Gold, 30 Microchips, 30 Munitions and 10 Oil\. It arrives when the turn ends\./);
  const forge: ProductionItem = { kind: 'Building', building: 'Forge' };
  expect(show(forge)).toMatch(/ for \d+ Gold, 40 Iron and 20 Coal\.$/);
  expect(show(forge, true)).toMatch(/ for \d+ Gold\.$/);
  show({ kind: 'Unit', unit: 'JetBomber' });
  // The materials stand side by side with no dot, which would end a line when they wrap.
  expect(container.querySelector('.prod-supply-need')!.textContent).toBe('30 Microchips 30 Munitions 10 Oil');
});

it('a Buy names the city in a notice with Undo, and Undo takes the purchase back (misclick guard)', async () => {
  const { city } = await renderCity('Switzerland', 5000);
  const buy = container.querySelector<HTMLButtonElement>('.production-choice[data-item="u:Spearman"] .btn-buy')!;
  act(() => buy.click());
  const s = useGame.getState();
  expect(s.orders[0]).toContainEqual({ type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } });
  expect(s.notice?.text).toMatch(new RegExp(`^Buying Spearman in ${city.name} for \\d+ Gold\\.$`));
  const { undoNotice } = await import('../notice');
  act(() => undoNotice());
  expect(useGame.getState().orders[0].some((o) => o.type === 'BuyItem')).toBe(false);
});

it.each([false, true])('disables production and Buy after the game ends, including a pending purchase (%s)', async (buying) => {
  const { city, view } = await renderCity();
  city.detail!.producing = city.detail!.options[0].item;
  city.detail!.buy_cost = 0;
  const edit = vi.fn();
  act(() => {
    useGame.setState({ editOrders: edit, orders: [buying ? [{ type: 'BuyItem', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }] : []] });
    root.render(<CityPanel city={city} view={{ ...view, finished: true }} />);
  });
  const controls = [...container.querySelectorAll<HTMLButtonElement>('.prod, .btn-buy')];
  expect(controls.length).toBeGreaterThan(1);
  controls.forEach((button) => {
    expect(button.disabled).toBe(true);
    act(() => button.click());
  });
  expect(edit).not.toHaveBeenCalled();
});

it('a building’s details show only the yields and sources it changes (A14, #5015)', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  client.debugState().players[0].techs.push('BronzeWorking');
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === 0)!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const row = [...container.querySelectorAll<HTMLElement>('.prod-list .tip-trigger')].find((el) => el.textContent?.includes('Workshop'))!;
  const info = row.querySelector<HTMLButtonElement>('[data-tip-info]');
  expect(info, 'a building with a forecast offers its breakdown from an ⓘ').not.toBeNull();
  act(() => info!.click());
  const pinned = document.querySelector<HTMLElement>('[aria-label="Breakdown"]')!;
  expect(pinned.textContent).toContain('After completion');
  expect(pinned.textContent).not.toMatch(/When the city grows|Build time|Citizens|City center/);
  const rows = [...pinned.querySelectorAll('.yields-after .bd-row')].map((r) => r.textContent!.trim());
  expect(rows).toHaveLength(2);
  expect(rows[0]).toMatch(/^Production\d+ → \d+$/);
  expect(rows[1]).toBe('Workshop+2');
});

it('the focus note says an Egyptian city claims for Food, whatever it builds', () => {
  const as = (faction: string) => {
    useGame.setState({ seat: 0, views: [{ me: 0, players: [{ id: 0, faction }] }] as never });
    act(() => root.render(<TileFocusNote yields={{ focus: 'Production' } as never} />));
    return container.textContent;
  };
  expect(as('Sparta')).toContain('Its Production focus favours Production far above anything else.');
  expect(as('Egypt')).toContain('Egyptian cities pick mostly for Food, whatever they build.');
  act(() => root.render(null));
});

it('Build replaces the current item; Queue and Shift+click append without spending earned Production', async () => {
  const { client, city } = await renderCity();
  const before = client.debugState().cities[0].prod;
  const button = (label: string) => container.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`)!;
  act(() => button('Build Spearman').click());
  act(() => button('Queue Scout').click());
  act(() => button('Build Archer').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [
    { kind: 'Unit', unit: 'Archer' }, { kind: 'Unit', unit: 'Scout' },
  ] }]);
  act(() => button('Build Spearman').dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(useGame.getState().orders[0][0]).toMatchObject({ queue: [
    { kind: 'Unit', unit: 'Archer' }, { kind: 'Unit', unit: 'Scout' }, { kind: 'Unit', unit: 'Spearman' },
  ] });
  expect(client.debugState().cities[0].prod).toBe(before);
});

it('queueing keeps the card under the pointer in place, however slow the computer', async () => {
  await renderCity();
  const button = (label: string) => container.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`)!;
  act(() => button('Build Scout').click());
  // The queue list above the cards grows by 135 px, and every look at the clock takes a second.
  let now = 0;
  onTestFinished(() => { vi.restoreAllMocks(); });
  vi.spyOn(Date, 'now').mockImplementation(() => now += 1000);
  vi.spyOn(HTMLElement.prototype, 'getBoundingClientRect').mockImplementation(() => new DOMRect(0, (useGame.getState().orders[0][0] as { queue: unknown[] }).queue.length > 1 ? 335 : 200, 300, 80));
  const panel = container.querySelector<HTMLElement>('.city-panel')!, before = panel.scrollTop;
  act(() => button('Build Spearman').dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(panel.scrollTop - before).toBe(135);
});

it('with a mouse, Shift+click Build queues: no + Queue buttons, a heading hint, and the card says Queued', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const { city } = await renderCity();
  expect(container.querySelector('button.queue-add')).toBeNull();
  // Nothing to queue behind yet: the hint waits for a build.
  expect(container.querySelector('[data-testid="queue-hint"]')).toBeNull();
  const shift = (label: string) => act(() => container.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`)!
    .dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="Build Spearman"]')!.click());
  expect(container.querySelector('[data-testid="queue-hint"]')?.textContent).toBe('Shift+click to queue');
  shift('Build Scout');
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [
    { kind: 'Unit', unit: 'Spearman' }, { kind: 'Unit', unit: 'Scout' },
  ] }]);
  expect(container.querySelector('[data-item="u:Scout"] .prod-go')?.textContent).toContain('Queued #2');
});

it('memoizes speculative validation and keeps the city head to its Gold line', async () => {
  const { client, city, view } = await renderCity();
  const validate = vi.spyOn(client, 'validate');
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(validate).not.toHaveBeenCalled();
  const status = container.querySelector('.purchase-status')!.textContent!;
  expect(status).toMatch(/^\d+ Gold to spend$/);
  act(() => container.querySelector<HTMLElement>('.purchase-status .tip-trigger')!.click());
  expect(document.querySelector('.tip-bubble:not([hidden])')?.textContent).toMatch(/Gold available for purchases this turn\. Gold\/turn: [+−]\d+\./);
  expect(status).not.toMatch(/need more Gold|Settler needs population 2/);
  expect(container.querySelectorAll('.production-choice .buy-need, .production-choice .hint')).toHaveLength(0);
});

it('keeps worked and owned counts in the closed economy disclosure and growth as a bar', async () => {
  const { city } = await renderCity();
  const disclosure = container.querySelector<HTMLDetailsElement>('.cp-economy')!;
  expect(disclosure.open).toBe(false);
  expect(disclosure.querySelector('summary')!.textContent).toBe(`Tiles ${city.detail!.yields.worked.length} worked · ${city.detail!.territory.length - 1} owned`);
  // The counts sit inside the disclosure; Growth (the territory bar) stays outside it as a bar.
  expect(disclosure.querySelector('[data-testid="city-territory"]')).not.toBeNull();
  expect(disclosure.querySelector('[data-testid="city-growth"]')).toBeNull();
  // Growth sits outside the disclosure, as a bar with turns.
  expect(container.querySelector('[data-testid="city-growth"]')!.textContent).toContain(`${city.detail!.turns_to_grow} turn`);
});

it('shows all four city yields outside Tiles, keeps their source tips, and opens city comparison', async () => {
  const { city } = await renderCity();
  const disclosure = container.querySelector<HTMLDetailsElement>('.cp-economy')!;
  const row = container.querySelector<HTMLElement>('[data-testid="city-yields"]')!;
  expect(disclosure.open).toBe(false);
  expect(disclosure.contains(row)).toBe(false);
  expect(row.getAttribute('aria-label')).toBe('City yields per turn');
  expect([...row.querySelectorAll('.cp-yield-l')].map((el) => el.textContent)).toEqual(['Food', 'Production', 'Gold', 'Science']);
  const totals = city.detail!.yields.total;
  const net = totals.food - 2 * city.population;
  expect([...row.querySelectorAll('.cp-yield b')].map((el) => el.textContent)).toEqual(
    [net > 0 ? `+${net}` : net < 0 ? `−${-net}` : '0', ...(['production', 'gold', 'science'] as const).map((k) => String(totals[k]))]);
  expect(row.querySelectorAll('.tip-trigger')).toHaveLength(4);
  expect(container.querySelector('[data-testid="city-growth"] .pbar-foot-left')!.textContent).toContain('Next tile');
  act(() => container.querySelector<HTMLButtonElement>('.cp-compare')!.click());
  expect(useEmpirePanel.getState()).toMatchObject({ beside: true, section: 'Cities' });
});

it('offers Compare cities for your own city only, with its key only where the key works', async () => {
  const { view } = await renderCity();
  const link = () => container.querySelector('.cp-compare')?.textContent ?? null, { observer, spectator } = useGame.getState();
  expect(link()).toBe('Compare cities C');
  // Nobody's list is open to someone who sees the whole map.
  act(() => useGame.setState({ observer: { ...observer, active: true, perspective: 'god' } }));
  expect(link()).toBeNull();
  act(() => useGame.setState({ observer, spectator: { ...spectator, unlocked: true, watching: true, perspective: 'god', seatPlayer: view.me } }));
  expect(link()).toBeNull();
  act(() => useGame.setState({ spectator, observer: { ...observer, active: true, perspective: view.me } }));
  expect(link()).toBe('Compare cities');
});

it('a city that neither eats nor makes Food shows 0 and no meal: in resistance, or occupied by any empire', async () => {
  const { city, view } = await renderCity('Switzerland', undefined, 3);
  const zero = { food: 0, production: 0, gold: 0, science: 0 };
  const show = (owner: number, change: Partial<NonNullable<CityView['detail']>>, occupied_from?: number) => {
    const detail = { ...city.detail!, ...change, yields: { ...city.detail!.yields, total: zero, sources: [] } };
    act(() => root.render(<CityPanel city={{ ...city, owner, detail, occupied_from }} view={view} />));
    act(() => container.querySelector<HTMLElement>('.cp-yield')!.click());
    const table = [...document.querySelectorAll('.bd-row')].map((e) => e.textContent!);
    act(() => { document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
    expect(table.length).toBeGreaterThan(0);
    return [container.querySelector('[data-testid="city-food-net"]')!.textContent, table.some((r) => r.startsWith('Eaten by 3 population'))];
  };
  expect(show(0, { resistance: 2 })).toEqual(['0', false]);
  // The observer sees every empire's cities in full, beside one seat's view.
  expect(show(1, {}, 0)).toEqual(['0', false]);
  // Once resistance ends the people eat again.
  expect(show(0, { resistance: 0 })).toEqual(['−6', true]);
});

it('shows the actual Production per turn beside stored progress', async () => {
  const { city, view } = await renderCity();
  const option = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  Object.assign(city.detail!, { producing: option.item, production_stored: 10, production_cost: option.cost, turns_to_complete: 5 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-now-turns')!.textContent).toContain(`10/${option.cost} so far · +${city.detail!.yields.total.production} Production/turn · 5 turns`);
});

it('names the real reason a waiting queue head waits, and keeps it when choosing another build', async () => {
  const { city, view } = await renderCity();
  const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
  const cost = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!.cost;
  // A queued unit with no free spawn tile: the only waiting state besides a resource shortage.
  city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!.no_room = true;
  Object.assign(city.detail!, { producing: null, production_queue: [spearman], production_stored: 28, idle_production_cap: cost, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-now-name')!.textContent).toBe('Spearman');
  expect(container.querySelector('.cp-now-tag')!.textContent).toBe('waiting for room to appear');
  // Production is held up to the waiting item's cost, and the panel shows that cap.
  expect(container.querySelector('.cp-now-turns')!.textContent).toBe(`28/${cost} kept`);
  // The waiting item is shown once, in Now producing: the queue below lists only what follows it.
  expect(container.querySelector('.queue-name')).toBeNull();
  const warning = container.querySelector('.production-warning')!.textContent!;
  expect(warning).toContain(`Spearman is waiting: no free tile in or beside ${city.name} for the new unit`);
  expect(warning).toContain('28 Production is kept for it. Start something else to use it now.');
  expect(warning).not.toContain('Queued items are blocked');
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="Build Archer"]')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [
    { kind: 'Unit', unit: 'Archer' }, spearman,
  ] }]);
  expect(container.querySelector('.production-warning')).toBeNull();
});

it('a queued aircraft with a full hangar waits for a hangar slot, not for a tile (#2838)', async () => {
  // A fresh view, as a new turn brings: the panel's purchases are worked out once per view.
  const view = structuredClone((await renderCity()).view);
  const city = view.cities.find((c) => c.owner === view.me && c.detail)!;
  const bomber = { kind: 'Unit', unit: 'Bomber' } as const;
  city.detail!.options.push({ ...city.detail!.options[0], item: bomber, resource_blocker: null, no_room: true });
  Object.assign(city.detail!, { producing: null, production_queue: [bomber], production_stored: 28, idle_production_cap: 300, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-now-tag')!.textContent).toBe('waiting for a hangar slot');
  expect(container.querySelector('.production-warning')!.textContent).toContain(
    `Bomber is waiting: the hangar in ${city.name} is full. Move or disband an aircraft and it starts once there is room. 28 Production is kept for it.`);
});

it('a waiting item short of a strategic resource says how long, and that it starts by itself', async () => {
  const { city, view } = await renderCity();
  const archer = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Archer')!;
  archer.resource_blocker = 'Needs 10 Iron: you have 4, +2 per turn → 3 turns';
  Object.assign(city.detail!, { producing: null, production_queue: [archer.item], production_stored: 12, idle_production_cap: archer.cost, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-now-tag')!.textContent).toBe('waiting for Iron');
  expect(container.querySelector('.production-warning')!.textContent).toBe(
    `Archer is waiting: Needs 10 Iron: you have 4, +2 per turn → 3 turns. It starts by itself once the resource is there. 12 Production is kept for it. Start something else to use it now.`);
});

it('a queued build nothing blocks starts when the turn ends: the panel and the list do not call it waiting (#2051)', async () => {
  const { city, view } = await renderCity();
  const spearman = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  const listed = () => {
    act(() => root.render(<CityList view={{ ...view }} />));
    return [...container.querySelectorAll('.city-list-items button')].find((b) => b.textContent!.includes(city.name))!.querySelector('.city-list-production')!.textContent;
  };
  // Room beside the city and no resource needed: nothing blocks the unit.
  Object.assign(city.detail!, { producing: null, production_queue: [spearman.item], production_stored: 28, idle_production_cap: spearman.cost, idle_production_waste: 3 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-now-name')!.textContent).toBe('Spearman');
  expect(container.querySelector('.cp-now-tag')!.textContent).toBe('starts when the turn ends');
  expect(container.querySelector('.cp-now-tag')!.className).toContain('starts');
  expect(container.querySelector('.production-warning')).toBeNull();
  expect(container.querySelector('.production-switch')!.textContent).toBe('Spearman starts by itself when the turn ends.');
  // The map's card says it in the same neutral colour, and in red once something is missing.
  const onCard = () => {
    act(() => root.render(<TileCard view={{ ...view }} hex={city.pos} />));
    return [...container.querySelectorAll('.tilecard-row')].find((row) => /^Spearman (starts by itself|is waiting)/.test(row.textContent!))!.classList.contains('production-warning');
  };
  expect(onCard()).toBe(false);
  spearman.resource_blocker = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';
  expect(onCard()).toBe(true);
  spearman.resource_blocker = null;
  expect(listed()).toBe('Next: Spearman');
  // The other three states keep their own words in the list.
  spearman.no_room = true;
  expect(listed()).toBe('Waiting: Spearman');
  spearman.no_room = undefined;
  spearman.resource_blocker = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';
  expect(listed()).toBe('Waiting: Spearman');
  city.detail!.production_queue = [{ kind: 'Building', building: 'StockExchange' }];
  expect(listed()).toBe("Can't build: Stock Exchange");
});

it('a waiting build you buy gives way to the one behind it, or to the choice of another (#5098)', async () => {
  const { city, view } = await renderCity('Switzerland', 5000, 4);
  const d = city.detail!, find = (name: string) => d.options.find((o) => ('unit' in o.item ? o.item.unit : 'building' in o.item ? o.item.building : '') === name)!;
  const granary = find('Granary'), spearman = find('Spearman'), scout = find('Scout');
  granary.resource_blocker = spearman.resource_blocker = null;
  const show = (queue: ProductionItem[], bought: boolean) => {
    Object.assign(d, { producing: null, production_queue: queue, production_stored: 0, idle_production_waste: 3 });
    act(() => useGame.setState({ orders: [bought ? [{ type: 'BuyItem', city: city.id, item: granary.item }] : []] }));
    act(() => root.render(<><CityPanel city={{ ...city }} view={{ ...view }} /><CityList view={{ ...view }} /></>));
    const row = [...container.querySelectorAll('.city-list-items button')].find((b) => b.textContent!.includes(city.name))!;
    return { now: container.querySelector('.cp-now-name')?.textContent ?? null, listed: row.querySelector('.city-list-production')!.textContent, behind: [...container.querySelectorAll('.production-queue ol > li')].length,
      warning: container.querySelector('.production-warning')?.textContent ?? null };
  };
  expect(show([granary.item, spearman.item], false)).toMatchObject({ now: 'Granary', listed: 'Next: Granary', behind: 1 });
  expect(show([granary.item, spearman.item], true)).toEqual({ now: 'Spearman', listed: 'Next: Spearman', behind: 0, warning: null });
  expect(show([granary.item, spearman.item, scout.item], true)).toMatchObject({ now: 'Spearman', behind: 1 });
  spearman.no_room = true;
  expect(show([granary.item, spearman.item], true)).toMatchObject({ now: 'Spearman', listed: 'Waiting: Spearman', warning: expect.stringMatching(/^Spearman is waiting: no free tile .* Start something else to build now\.$/) });
  // Nothing behind it: the city asks for a build, and the bought one is no longer shown as under way.
  expect(show([granary.item], true)).toEqual({ now: null, listed: 'No production', behind: 0, warning: null });
});

it('a queued build the city can no longer build asks for another choice', async () => {
  const { city, view } = await renderCity();
  const exchange = { kind: 'Building', building: 'StockExchange' } as const;
  expect(city.detail!.options.some((o) => o.item.kind === 'Building' && o.item.building === 'StockExchange')).toBe(false);
  Object.assign(city.detail!, { producing: null, production_queue: [exchange], production_stored: 12, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-now-tag')!.textContent).toBe("can't be built");
  expect(container.querySelector('.production-warning')!.textContent).toBe(`${city.name} can't build Stock Exchange. Choose another build.`);
  city.detail!.idle_production_waste = 4;
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.production-warning')!.textContent).toBe(`${city.name} can't build Stock Exchange. Choose another build. Otherwise 4 Production is wasted next turn.`);
});

it('greys out an unavailable Settler: clicking Build or + Queue adds no order and says why on the card', async () => {
  const { city } = await renderCity();
  const edit = vi.fn();
  act(() => useGame.setState({ editOrders: edit }));
  const card = container.querySelector('.production-choice[data-item="u:Settler"]')!;
  const build = card.querySelector<HTMLButtonElement>('[aria-label="Build Settler"]')!;
  // Looks disabled before hover: aria-disabled, no Build chevron, Buy disabled.
  expect(build.getAttribute('aria-disabled')).toBe('true');
  expect(card.querySelector('.prod-go')!.textContent).toBe('Not yet');
  expect(card.querySelector<HTMLButtonElement>('.btn-buy')!.disabled).toBe(true);
  act(() => build.click());
  act(() => card.querySelector<HTMLButtonElement>('[aria-label="Queue Settler"]')!.click());
  expect(edit).not.toHaveBeenCalled();
  const turns = city.detail!.turns_to_grow!;
  expect(card.querySelector('.production-notice.bad')!.textContent).toBe(
    `Can't build Settler yet: needs 2 population. ${city.name} grows to 2 in ${turns} turn${turns === 1 ? '' : 's'}.`);
});

it('hides faction exclusions in one rule note while population blockers remain Not yet', async () => {
  const { city, view } = await renderCity('Mongols');
  // These historical reason strings intentionally differ from the current core wording. The
  // permanent label should follow faction eligibility, not a display string comparison.
  city.detail!.unavailable.push(
    { item: { kind: 'Building', building: 'RiceStorehouse' }, cost: 60, reason: 'Mongols keeps its cities open and cannot build the Rice Storehouse', production_banked: 0 },
  );
  act(() => root.render(<CityPanel city={city} view={view} />));
  for (const key of ['b:RiceStorehouse']) {
    expect(container.querySelector(`.production-choice[data-item="${key}"]`)).toBeNull();
  }
  expect([...container.querySelectorAll('.prod-faction-rule')].filter((line) => line.textContent?.includes('Mongols keeps its cities open'))).toHaveLength(1);
  const settler = container.querySelector('.production-choice[data-item="u:Settler"]')!;
  expect(settler.querySelector('.prod-go')!.textContent).toBe('Not yet');
  expect(settler.querySelector('.prod-unavailable')!.textContent).toMatch(/Needs 2 population/);
});

it('says a non-growing city must work more Food before a Settler', async () => {
  const { city, view } = await renderCity();
  city.detail!.turns_to_grow = null;
  city.detail!.yields.total.food = 2;
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.production-choice[data-item="u:Settler"] .prod-unavailable')!.textContent)
    .toBe(`Needs 2 population · ${city.name} is not growing: work more Food or build something else first`);
});

it('shows banked progress on cards and in the city, and what is kept when switching', async () => {
  const { city, view } = await renderCity();
  const d = city.detail!;
  const walls = { kind: 'Building', building: 'Granary' } as const;
  const granary = d.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
  const archer = d.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Archer')!;
  const spearman = d.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  // Building a Spearman (12 so far); the Granary has 20 banked from an earlier switch.
  Object.assign(d, { producing: spearman.item, production_stored: 12, production_cost: spearman.cost, production_banked: [{ item: walls, progress: 20 }] });
  Object.assign(granary, { production_banked: 20, production_stored: 20 });
  Object.assign(archer, { production_banked: 0, production_stored: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const cost = (key: string) => container.querySelector(`.production-choice[data-item="${key}"] .prod-cost`)!.textContent;
  expect(cost('u:Spearman')).toBe(`12/${spearman.cost} so far`);
  expect(cost('b:Granary')).toBe(`20/${granary.cost} kept`);
  expect(cost('u:Archer')).toContain(String(archer.cost));
  expect(container.querySelector('[data-testid="city-banked"]')!.textContent).toBe(`Kept Granary\u00a020/${granary.cost}`);
  expect(container.querySelector('[data-testid="production-switch"]')).toBeNull();
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="Build Archer"]')!.click());
  expect(container.querySelector('[data-testid="production-switch"]')!.textContent)
    .toBe(`${city.name} keeps the 12 Production already put into the Spearman; Archer starts at 0/${archer.cost}.`);
  expect(cost('u:Spearman')).toBe(`12/${spearman.cost} kept`);
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="Build Granary"]')!.click());
  expect(container.querySelector('[data-testid="production-switch"]')!.textContent)
    .toBe(`${city.name} keeps the 12 Production already put into the Spearman; Granary resumes at 20/${granary.cost}.`);
  // Once chosen, its card and the meter above say the same word.
  expect(cost('b:Granary')).toBe(`20/${granary.cost} so far`);
  expect(container.querySelector('.cp-now-turns')!.textContent).toContain(`20/${granary.cost} so far`);
  // The resumed item leaves the Banked line while it is the pending build.
  expect(container.querySelector('[data-testid="city-banked"]')).toBeNull();
  // The rule is one hover away on the picker title.
  expect(document.body.textContent).toContain('Build replaces the current item. Shift+click Build to queue it, or tap + Queue.');
});

it('shows a newer queued unit using its own bank, then carries progress only when it becomes the head', async () => {
  const { city, view } = await renderCity('India');
  const d = city.detail!;
  const spear = d.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  const pike = { ...spear, item: { kind: 'Unit', unit: 'Pikeman' } as const, cost: 100,
    production_banked: 5, production_stored: 45, turns: 6,
    yields: { ...spear.yields, total: { ...spear.yields.total, production: 10 } } };
  d.options.push(pike);
  Object.assign(d, { producing: spear.item, production_stored: 40, production_cost: spear.cost,
    production_queue: [pike.item], production_banked: [{ item: pike.item, progress: 5 }] });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('.queue-turns')!.textContent).toBe('10 turns');
  expect(container.querySelector('.queue-note')!.textContent).toBe('5/100 kept');
  expect(document.body.textContent).toContain('Pikeman starts with 40 Production from this build');

  act(() => useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [pike.item] }]] }));
  expect(container.querySelector('[data-testid="production-switch"]')!.textContent)
    .toBe('40 Production from the Spearman carries to the Pikeman; Pikeman resumes at 45/100.');
  expect(container.querySelector('[data-testid="city-production"]')!.textContent).toContain('45/100 so far');
  expect(container.querySelector('[data-testid="production-stop"]')!.getAttribute('aria-label')).toBe('Cancel pending build of Pikeman');
  expect(container.querySelector('[data-item="u:Spearman"] .prod-cost')!.textContent).not.toContain('kept');
  expect(container.querySelector('[data-testid="city-banked"]')).toBeNull();
});

it('does not fund a waiting newer unit with active progress when its own production rate is zero', async () => {
  const { city, view } = await renderCity('India');
  const d = city.detail!;
  const spear = d.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  const pike = { ...spear, item: { kind: 'Unit', unit: 'Pikeman' } as const, cost: 100,
    production_banked: 0, production_stored: 100, turns: 1,
    yields: { ...spear.yields, total: { ...spear.yields.total, production: 0 } } };
  d.options.push(pike);
  Object.assign(d, { producing: spear.item, production_stored: 100, production_queue: [pike.item] });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('.queue-turns')!.textContent).toBe('no output');
});

describe('production stored before choosing a build', () => {
  async function idle(stored: number, faction: Faction = 'Mongols') {
    const { city, view } = await renderCity(faction);
    const d = city.detail!;
    Object.assign(d, { producing: null, production_stored: stored, production_queue: [], production_banked: [] });
    const spear = d.options.find((o) => sameItem(o.item, { kind: 'Unit', unit: 'Spearman' }))!;
    const archer = d.options.find((o) => sameItem(o.item, { kind: 'Unit', unit: 'Archer' }))!;
    const library = { ...spear, item: { kind: 'Building', building: 'Library' } as const };
    d.options = [spear, archer, library];
    for (const o of d.options) {
      const cost = o === archer ? 132 : 80;
      Object.assign(o, { cost, production_banked: 0, production_stored: stored, turns: Math.ceil((cost - stored) / 7),
        yields: { ...o.yields, total: { ...o.yields.total, production: 7 } } });
    }
    const show = (...queue: ProductionItem[]) => act(() => {
      const orders: Order[] = queue.length ? [{ type: 'SetProductionQueue', city: city.id, queue }] : [];
      useGame.setState({ orders: [orders] });
      root.render(<CityPanel city={{ ...city }} view={view} />);
    });
    return { d, show, spear, archer, library };
  }
  const times = () => [...container.querySelectorAll('.queue-turns')].map((row) => row.textContent);
  const card = (name: string) => container.querySelector(`[aria-label="Build ${name}"]`)!;

  it('gives the store to the first build after reordering and keeps later estimates after resolution', async () => {
    const { d, show, spear, library } = await idle(7);
    show(library.item, spear.item, spear.item);
    expect(container.querySelector('.cp-now-left')!.textContent).toBe('11 turns');
    expect(times()).toEqual(['12 turns', '12 turns']);
    show(spear.item, library.item, spear.item);
    expect(times()).toEqual(['12 turns', '12 turns']);
    Object.assign(d, { producing: library.item, production_stored: 14, production_queue: [spear.item, spear.item] });
    Object.assign(spear, { production_stored: 0, turns: 12 });
    show();
    expect(times()).toEqual(['12 turns', '12 turns']);
  });

  it('shows start-now estimates for Build and Chosen, and only the queue time for a waiting item', async () => {
    const { show, spear, archer } = await idle(14);
    show(archer.item, spear.item);
    expect(times()).toEqual(['12 turns']);
    expect(card('Archer').textContent).toContain('Chosen');
    expect(card('Archer').textContent).toContain('17 turns');
    expect(card('Spearman').textContent).toContain('Queued');
    expect(card('Spearman').querySelector('.prod-turns')).toBeNull();
    show(archer.item);
    expect(card('Spearman').textContent).toContain('10 turns');
  });

  it('counts the waiting item’s bank, and leaves the store available after Grow', async () => {
    const { d, show, spear, archer } = await idle(14);
    d.production_banked = [{ item: spear.item, progress: 7 }];
    Object.assign(spear, { production_banked: 7, production_stored: 21, turns: 9 });
    show(archer.item, spear.item);
    expect(times()).toEqual(['11 turns']);
    expect(container.querySelector('.queue-note')!.textContent).toBe('7/80 kept');
    show({ kind: 'Project', project: 'Grow' }, spear.item);
    expect(times()).toEqual(['9 turns']);
  });

  it('keeps the Food estimate for an Egyptian building', async () => {
    const { show, spear, library } = await idle(14, 'Egypt');
    Object.assign(library, { production_stored: 0, turns: 5 });
    show(spear.item, library.item);
    expect(times()).toEqual(['5 turns']);
  });

  it.each([0, 2])('keeps no output with %i turns of resistance', async (resistance) => {
    const { d, show, spear, archer } = await idle(14);
    d.resistance = resistance;
    spear.turns = -1;
    if (!resistance) spear.yields.total.production = 0;
    show(archer.item, spear.item);
    expect(times()).toEqual(['no output']);
  });
});

describe('repeated units in the production queue', () => {
  const hoplite = { kind: 'Unit', unit: 'Spearman' } as const;
  const scout = { kind: 'Unit', unit: 'Scout' } as const;
  const times = () => [...container.querySelectorAll('.queue-turns')].map((row) => row.textContent);

  async function sparta() {
    const { city, view } = await renderCity('Sparta');
    const d = city.detail!;
    const option = d.options.find((o) => sameItem(o.item, hoplite))!;
    Object.assign(option, { cost: 80, production_stored: 77, production_banked: 0, turns: 1,
      yields: { ...option.yields, total: { ...option.yields.total, production: 11 } } });
    Object.assign(d, { producing: hoplite, production_cost: 80, production_stored: 77, turns_to_complete: 1, yields: option.yields });
    const show = (queue?: ProductionItem[]) => act(() => {
      if (queue) useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue }]] });
      root.render(<CityPanel city={{ ...city }} view={view} />);
    });
    return { d, option, show };
  }

  it.each(['pending', 'saved'])('uses active progress once in a %s queue', async (source) => {
    const { d, show } = await sparta();
    if (source === 'saved') d.production_queue = [{ ...hoplite }, { ...hoplite }];
    show(source === 'pending' ? [hoplite, hoplite, hoplite] : undefined);
    expect(container.querySelector('.cp-now-left')!.textContent).toBe('1 turn');
    expect(times()).toEqual(['8 turns', '8 turns']);
  });

  it('resumes the first Hoplite when a Scout is ordered ahead of it', async () => {
    const { show } = await sparta();
    show([scout, hoplite, hoplite]);
    expect(times()).toEqual(['1 turn', '8 turns']);
  });

  it('uses banked progress only on the first copy even with another build in between', async () => {
    const { d, option, show } = await sparta();
    Object.assign(d, { producing: scout, production_stored: 0, production_banked: [{ item: hoplite, progress: 77 }],
      production_queue: [hoplite, scout, hoplite] });
    option.production_banked = 77;
    show();
    const rows = container.querySelectorAll('.production-queue li');
    expect(rows[0]!.querySelector('.queue-note')!.textContent).toBe('77/80 kept');
    expect(times()[0]).toBe('1 turn');
    expect(rows[2]!.querySelector('.queue-note')).toBeNull();
    expect(times()[2]).toBe('8 turns');
  });

  it.each([{ production: 0, resistance: 0 }, { production: 11, resistance: 2 }])(
    'keeps no output at $production Production and $resistance turns of resistance', async ({ production, resistance }) => {
      const { d, option, show } = await sparta();
      d.resistance = resistance;
      option.yields.total.production = production;
      option.turns = -1;
      show([hoplite, hoplite]);
      expect(times()).toEqual(['no output']);
    });
});

it('an idle city is one heading with what is stored, and gets its build and queue back once something is ordered', async () => {
  const { city, view } = await renderCity();
  Object.assign(city.detail!, { producing: null, production_queue: [], production_stored: 28, idle_production_cap: 60, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('[data-testid="city-stored"]')!.textContent).toBe('28/60 stored');
  expect(container.querySelector('.cp-now')!.childElementCount).toBe(0);
  expect(container.querySelector('[data-testid="production-queue"]')).toBeNull();
  act(() => container.querySelector<HTMLButtonElement>('[aria-label="Build Spearman"]')!.click());
  expect(container.querySelector('.cp-now')!.childElementCount).toBeGreaterThan(0);
  expect(container.querySelector('[data-testid="production-queue"]')).not.toBeNull();
});

it('an occupied city with nothing in production never asks for a build, though your own idle city does', async () => {
  const { city, view } = await renderCity();
  Object.assign(city.detail!, { producing: null, production_queue: [], production_stored: 28, idle_production_cap: 60, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('[data-testid="city-stored"]')).not.toBeNull();
  expect(container.querySelector('.cp-choose-title')).not.toBeNull();
  act(() => root.render(<CityPanel city={{ ...city, occupied_from: 1 }} view={view} />));
  expect(container.querySelector('[data-testid="occupied-city-card"]')).not.toBeNull();
  expect(container.querySelector('[data-testid="city-stored"]')).toBeNull();
  expect(container.querySelector('.cp-choose-title')).toBeNull();
});

it('a build row keeps its class and action, and its ⓘ holds what the class beats and the upkeep', async () => {
  await renderCity();
  const card = container.querySelector('.production-choice[data-item="u:Spearman"]')!;
  expect(card.querySelector('.class-label')!.textContent).toBe('Melee line');
  expect(card.querySelector('.prod-go')!.textContent).toContain('Build');
  expect(card.textContent).not.toMatch(/beats/i);
  const details = openDetails('Spearman');
  expect(details).toMatch(/beats mounted units/i);
  expect(details).toMatch(/upkeep/i);
});

it("a unit's details leave out the line its row already shows", async () => {
  await renderCity('Switzerland', undefined, 2);
  expect(container.querySelector('.production-choice[data-item="u:Settler"] .prod-effect')!.textContent).toBe('Founds a city. Costs 1 population.');
  const details = openDetails('Settler');
  expect(details).toContain('Founds a new city.');
  expect(details).not.toContain('Founds a city.');
});

it('counts repeats on the Queue button and the queue list, inserting no line and stacking no badges', async () => {
  const { city } = await renderCity();
  vi.useFakeTimers();
  try {
    const queue = () => container.querySelector<HTMLButtonElement>('[aria-label="Queue Scout"]')!;
    const card = () => container.querySelector('.production-choice[data-item="u:Scout"]')!;
    // An idle city with nothing queued draws no empty queue.
    expect(container.querySelector('[data-testid="production-queue"]')).toBeNull();
    act(() => queue().click());
    expect(queue().textContent).toBe(' Queued #1');
    expect(card().querySelector('.production-notice')).toBeNull();
    act(() => queue().click());
    act(() => queue().click());
    expect(queue().textContent).toBe(' Queued ×3');
    expect(card().querySelectorAll('.queue-badge')).toHaveLength(1);
    expect(card().querySelector('.queue-badge')!.textContent).toBe('×3');
    expect(container.querySelectorAll('[data-testid="production-queue"] li')).toHaveLength(2);
    act(() => { vi.advanceTimersByTime(1600); });
    expect(queue().textContent).toBe('+ Queue');
  } finally { vi.useRealTimers(); }
  void city;
});

it('asks for a new build when the city banked an item it can no longer make', async () => {
  const { city, view } = await renderCity();
  const d = city.detail!;
  d.production_banked = [{ item: { kind: 'Unit', unit: 'Settler' }, progress: 38 }];
  d.unavailable = d.unavailable.map((u) => u.item.kind === 'Unit' && u.item.unit === 'Settler' ? { ...u, production_banked: 38 } : u);
  act(() => root.render(<CityPanel city={city} view={view} />));
  const turns = d.turns_to_grow!;
  expect(container.querySelector('[data-testid="production-choose"]')!.textContent)
    .toBe(`Choose a new build. ${city.name} keeps the 38 Production already put into the Settler until ${city.name} grows to 2 in ${turns} turn${turns === 1 ? '' : 's'}.`);
  expect(container.querySelector('.production-choice[data-item="u:Settler"] .prod-cost')!.textContent).toMatch(/^38\/\d+ kept$/);
  // Stated once: the choose message names the parked Settler, so the Banked line leaves it out.
  expect(container.querySelector('[data-testid="city-banked"]')).toBeNull();
});

it('says an Egyptian city grows on Food it stored earlier, even while it builds, and only then', async () => {
  const { client, city: c } = await renderCity('Egypt', undefined, 2);
  const granary = { kind: 'Building', building: 'Granary' } as const;
  const grow = { kind: 'Project', project: 'Grow' } as const;
  // Food over the threshold, as after a Settler left; then one short of it.
  for (const [producing, over] of [[granary, 0], [granary, -1], [grow, 0], [grow, -1]] as const) {
    const state = client.debugState().cities.find((x) => x.id === c.id)!;
    state.producing = producing;
    state.food = c.detail!.growth_threshold + over;
    const view = client.view(0);
    const city = view.cities.find((x) => x.id === c.id)!;
    expect(city.detail!.food_stored + (city.detail!.yields.total.food - 2 * city.population) >= city.detail!.growth_threshold)
      .toBe(producing === grow || over === 0);
    // Once with the build already running, and once planned this turn.
    const plan = producing === grow ? [{ type: 'SetProduction', city: city.id, item: granary } as const] : [];
    useGame.setState({ client, views: [view], orders: [plan] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    const bar = container.querySelector('[data-testid="city-growth"]')!.textContent!;
    const note = container.querySelector('[data-testid="egypt-construction"]')!.textContent!;
    expect(note).toContain('surplus Food goes into the Royal Granary this turn');
    if (over === 0) {
      expect(bar).toContain('1 turn');
      expect(note).not.toContain("doesn't grow");
    } else {
      expect(bar).toContain('Food builds instead');
      expect(note).toContain(`so ${city.name} doesn't grow.`);
    }
  }
});

it('says when a building Egyptian city starves, or has no surplus Food', async () => {
  const { city, view } = await renderCity('Egypt', undefined, 2);
  city.detail!.producing = { kind: 'Building', building: 'Granary' };
  Object.assign(city.detail!, { turns_to_grow: null, turns_to_starve: 3 });
  city.detail!.yields = { ...city.detail!.yields, sources: city.detail!.yields.sources.filter((x) => !x.label.startsWith('The Nile: surplus')) };
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="egypt-construction"]')!.textContent).toContain('has no surplus Food to build with this turn.');
  expect(container.querySelector('[data-testid="egypt-grow-instead"]')).toBeNull();
  const bar = container.querySelector('[data-testid="city-growth"]')!.textContent!;
  expect(bar).toContain('−1 population in 3 turns');
  expect(bar).not.toContain('Food builds instead');
  // Food exactly at what its people eat: nothing goes into the build, so nothing says it does.
  Object.assign(city.detail!, { turns_to_starve: null });
  city.detail!.yields = { ...city.detail!.yields, total: { ...city.detail!.yields.total, food: 2 * city.population } };
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('[data-testid="city-growth"]')!.textContent).toContain('Not growing');
  expect(container.textContent).not.toContain('surplus Food goes into');
});

it('tells an Egyptian city with no surplus Food to buy the Royal Granary, not to build one', async () => {
  const { city, view } = await renderCity('Egypt', undefined, 2);
  city.detail!.producing = { kind: 'Unit', unit: 'Scout' };
  Object.assign(city.detail!, { turns_to_grow: null, turns_to_starve: null });
  city.detail!.yields = { ...city.detail!.yields, total: { ...city.detail!.yields.total, food: 2 * city.population }, sources: city.detail!.yields.sources.filter((x) => !x.label.startsWith('The Nile: surplus')) };
  const growthText = () => {
    act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
    const bar = container.querySelector('[data-testid="city-growth"]')!;
    act(() => { bar.dispatchEvent(new MouseEvent('mouseover', { bubbles: true })); bar.dispatchEvent(new FocusEvent('focusin', { bubbles: true })); });
    return document.body.textContent!;
  };
  expect(growthText()).toContain(`${city.name} has no surplus Food, so it can't build or grow. Buy a Royal Granary to add Food.`);
  expect(document.body.textContent).not.toContain('Build a Farm or a Granary');
  expect(document.body.textContent).not.toContain('Goes into the');
  // With the Granary built there is none to buy.
  city.detail!.options = city.detail!.options.filter((o) => !(o.item.kind === 'Building' && o.item.building === 'Granary'));
  expect(growthText()).not.toContain('Buy a Royal Granary');
});

it('says a city working on the Royal Tomb still grows on Food it stored, and still starves', async () => {
  const { client, city: c } = await renderCity('Egypt', undefined, 2);
  beginGreatDeed(client.debugState(), 0);
  const show = (food: number) => {
    const state = client.debugState();
    state.players[0].tombWork = true;
    state.cities.find((x) => x.id === c.id)!.food = food;
    const view = client.view(0);
    const city = view.cities.find((x) => x.id === c.id)!;
    act(() => root.render(<CityPanel city={city} view={view} />));
    return city;
  };
  const text = (id: string) => container.querySelector(`[data-testid="${id}"]`)!.textContent!;
  show(c.detail!.growth_threshold - 1);
  expect(text('city-growth')).toContain('Paused');
  expect(text('city-tomb-work')).toBe('Working on the Royal Tomb: this city does not build or grow.');
  // With nothing queued the breakdown still names the tomb and the Food it takes.
  client.debugState().cities.find((x) => x.id === c.id)!.producing = null;
  show(0);
  const trigger = container.querySelector<HTMLElement>('[data-testid="city-growth"]')!.closest<HTMLElement>('.tip-trigger') ?? container.querySelector<HTMLElement>('[data-testid="city-growth"] .tip-trigger')!;
  act(() => trigger.click());
  expect(document.body.textContent).toContain('Goes into the Royal Tomb');
  const starving = show(0);
  Object.assign(starving.detail!, { turns_to_starve: 1 });
  act(() => root.render(<CityPanel city={{ ...starving }} view={useGame.getState().client!.view(0)} />));
  expect(text('city-growth')).toContain('−1 population in 1 turn');
  show(c.detail!.growth_threshold);
  expect(text('city-growth')).toContain('1 turn');
  expect(text('city-growth')).not.toContain('Paused');
  expect(text('city-tomb-work')).toBe('Working on the Royal Tomb: this city does not build.');
  // The engine agrees: it grows at the turn's end.
  client.endTurn({});
  expect(client.view(0).cities.find((x) => x.id === c.id)!.population).toBe(3);
});

it('lists the Improvements group by tile and lights the hovered tile on the map', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const state = client.debugState();
  const city = state.cities.find((c) => c.owner === 0)!;
  const wheat = neighbors(city.pos)[0], iron = neighbors(city.pos)[2];
  state.resource = state.terrain.map(() => null);
  state.resource[tileIndex(wheat, state.width, state.height)] = 'Wheat';
  state.resource[tileIndex(iron, state.width, state.height)] = 'Iron';
  const view = client.view(0);
  const c = view.cities.find((c) => c.id === city.id)!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<CityPanel city={c} view={view} />));
  const group = container.querySelector('[data-testid="improvements-group"]')!;
  // Only the Wheat: the Iron is hidden until IronWorking, so it can't be targeted.
  expect(group.querySelectorAll('.production-choice').length).toBe(1);
  expect(group.textContent).toMatch(/Farm, Wheat1\u00a0tile\u00a0(N|NE|E|SE|S|SW|W|NW)/);
  // The row says what it adds, not a generic sentence (user, 2026-11-01); the rest is behind its ⓘ.
  expect(group.querySelector('.prod-effect')!.textContent).toMatch(/^\+2\s?Food$/);
  expect(group.querySelector('.prod-effect')!.hasAttribute('title')).toBe(false);
  expect(group.textContent).not.toContain('Food · unlocks');
  expect(group.textContent).not.toContain('No upkeep');
  const details = openDetails('Farm');
  expect(details).toContain('+2 Food when built');
  expect(details).toContain('Later: Irrigated Farm with Crop Rotation, +1 Food');
  expect(details).toContain('No upkeep');
  expect(group.textContent).toContain('1 tile to improve');
  expect(group.textContent).not.toMatch(/\(-?\d+, ?-?\d+\)/);
  // Hovering the row sets the map highlight, leaving clears it.
  const row = group.querySelector<HTMLElement>('.production-choice')!;
  act(() => { row.dispatchEvent(new Event('pointerover', { bubbles: true })); row.dispatchEvent(new PointerEvent('pointerenter')); });
  act(() => { row.dispatchEvent(new FocusEvent('focusin', { bubbles: true })); });
  expect(useGame.getState().improve.hover).toEqual(wheat);
});

it('auto-selects the nearest unclaimed tile for non-resource terrain improvements in one click', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const state = client.debugState();
  const city = state.cities.find((c) => c.owner === 0)!;
  const nearGrass = neighbors(city.pos)[0];
  const farGrass = { q: city.pos.q + 2, r: city.pos.r };
  state.resource = state.terrain.map(() => null);
  for (const n of neighbors(city.pos)) {
    state.terrain[tileIndex(n, state.width, state.height)] = 'Hills';
  }
  state.terrain[tileIndex(nearGrass, state.width, state.height)] = 'Grassland';
  state.terrain[tileIndex(farGrass, state.width, state.height)] = 'Grassland';
  state.owner[tileIndex(farGrass, state.width, state.height)] = 0;
  state.tileCity[tileIndex(farGrass, state.width, state.height)] = city.id;
  state.players[0].techs = [...new Set([...state.players[0].techs, 'Irrigation' as const])];
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'city', id: city.id } });
  act(() => root.render(<CityPanel city={c} view={view} />));

  // Bare terrain clicks are ignored (no manual map-picker mode).
  expect(pickerClick(nearGrass)).toBe(false);
  expect(useGame.getState().improve.pick).toBeNull();

  // Farm card auto-picks the nearest eligible tile without opening map placement.
  const farmCard = container.querySelector<HTMLElement>('[data-terrain-place="Farm"]')!;
  expect(farmCard).not.toBeNull();
  expect(farmCard.textContent).not.toContain('Choose its tile on the map');
  expect(farmCard.textContent).toMatch(/· \d+ to improve/);
  expect(farmCard.querySelector('.prod-effect')!.textContent).toBe('+1 Food');
  expect(openDetails('Farm')).toContain('This tile: Food 2 → 3');
  act(() => { farmCard.dispatchEvent(new FocusEvent('focusin', { bubbles: true })); });
  expect(useGame.getState().improve.hover).toEqual(nearGrass);

  // Clicking Build queues the nearest tile directly (place stays null).
  act(() => farmCard.querySelector<HTMLButtonElement>('button.prod')!.click());
  expect(useGame.getState().place).toBeNull();
  expect(useGame.getState().orders[0]).toContainEqual({
    type: 'SetProductionQueue',
    city: city.id,
    queue: [{ kind: 'Improvement', improvement: 'Farm', tile: nearGrass }],
  });

  // With the first Farm being made, the card stands for the next tile: that tile's progress is kept, not the running build's.
  const far = c.detail!.options.find((o) => o.item.kind === 'Improvement' && o.item.improvement === 'Farm' && o.item.tile.q === farGrass.q && o.item.tile.r === farGrass.r)!;
  const own = { banked: far.production_banked, stored: far.production_stored };
  Object.assign(far, { production_banked: 12, production_stored: 12 });
  act(() => root.render(<CityPanel city={{ ...c }} view={view} />));
  expect(container.querySelector('[data-terrain-place="Farm"] .prod-progress')!.textContent).toBe(`12/${far.cost} kept`);
  Object.assign(far, { production_banked: own.banked, production_stored: own.stored });

  // Re-rendering with the first Farm queued lets + Queue pick the next unclaimed eligible tile.
  act(() => useGame.setState({ selection: { kind: 'city', id: city.id } }));
  act(() => root.render(<CityPanel city={c} view={view} />));
  const queueBtn = container.querySelector<HTMLButtonElement>('[data-terrain-place="Farm"] button.queue-add')!;
  expect(queueBtn).not.toBeNull();
  act(() => queueBtn.click());
  const queued = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue' && o.city === city.id);
  expect(queued && queued.type === 'SetProductionQueue' ? queued.queue.length : 0).toBe(2);
  if (queued && queued.type === 'SetProductionQueue') {
    expect(queued.queue[0]).toEqual({ kind: 'Improvement', improvement: 'Farm', tile: nearGrass });
    expect(queued.queue[1]).not.toEqual(queued.queue[0]);
  }
});

it('a Shift+click on an unplaced wonder with a full queue says Queue full and never opens the map', async () => {
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  const { client, city } = await greatWorkCity('India');
  const view = client.view(0);
  const wonderOpt = city.detail!.options.find((o) => o.item.kind === 'Wonder')!;
  if (wonderOpt.item.kind !== 'Wonder') return;
  const full = Array.from({ length: 50 }, () => ({ kind: 'Unit' as const, unit: 'Scout' as const }));
  act(() => useGame.setState({ selection: { kind: 'city', id: city.id }, orders: [[{ type: 'SetProductionQueue', city: city.id, queue: full }]] }));
  act(() => root.render(<CityPanel city={city} view={view} />));
  const card = container.querySelector<HTMLElement>(`.cp-great-works .production-choice[data-item^="w:${wonderOpt.item.building}:"]`)!;
  act(() => card.querySelector<HTMLButtonElement>('button.prod')!.dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true })));
  expect(useGame.getState().place ?? null).toBeNull();
  expect(card.querySelector('.prod-go')!.textContent).toContain('Queue full');
});

it('says Egypt keeps Food, not Production, when it switches away from a world wonder', async () => {
  const { client, city } = await greatWorkCity('Egypt');
  const view = client.view(0);
  const wonder = city.detail!.options.find((o) => o.item.kind === 'Wonder')!;
  const unit = city.detail!.options.find((o) => o.item.kind === 'Unit')!;
  Object.assign(city.detail!, { producing: wonder.item, production_stored: 12, production_cost: wonder.cost });
  act(() => useGame.setState({ selection: { kind: 'city', id: city.id }, orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [unit.item] }]] }));
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="production-switch"]')!.textContent).toMatch(new RegExp(`^${city.name} keeps the 12 Food already put into `));
});

it('says what an Egyptian build keeps and passes on in Food', async () => {
  const { client, city } = await greatWorkCity('Egypt');
  const view = client.view(0), d = city.detail!;
  const unit = d.options.find((o) => o.item.kind === 'Unit' && o.item.unit !== 'Settler')!;
  Object.assign(unit, { no_room: true });
  Object.assign(d, { producing: null, production_queue: [unit.item], production_stored: 28, idle_production_cap: unit.cost, idle_production_waste: 0 });
  act(() => root.render(<CityPanel city={{ ...city }} view={{ ...view, cities: view.cities.map((c) => (c.id === city.id ? city : c)) }} />));
  expect(container.querySelector('.production-warning')!.textContent).toContain('28 Food is kept for it.');
  const newer = d.options.find((o) => o.item.kind === 'Unit' && o.item.unit !== 'Settler' && o !== unit)!;
  Object.assign(newer, { no_room: false, resource_blocker: null, production_banked: 0, production_stored: 28 });
  Object.assign(d, { producing: unit.item, production_cost: unit.cost, production_queue: [newer.item] });
  act(() => root.render(<CityPanel city={{ ...city }} view={{ ...view, cities: view.cities.map((c) => (c.id === city.id ? city : c)) }} />));
  expect(document.body.textContent).toContain('starts with 28 Food from this build');
});

it('says an Egyptian city gives up a tile\'s Food for a wonder, never Production', async () => {
  const { client, city } = await greatWorkCity('Egypt');
  const wonder = city.detail!.options.find((o) => o.item.kind === 'Wonder')!;
  wonder.wonder!.lost = { food: 2, production: 1, gold: 0, science: 0 };
  Object.assign(city.detail!, { producing: wonder.item, production_queue: [], production_stored: 0, production_cost: wonder.cost });
  act(() => root.render(<CityPanel city={{ ...city }} view={client.view(0)} />));
  const cards = container.querySelector('.cp-great-works')!.textContent!;
  expect(cards).toContain('gives up 3 Food');
  expect(cards).not.toContain('gives up 2 Food, 1 Production');
});

it('puts a wonder\'s place in brackets when a sentence names it', async () => {
  const { client, city } = await greatWorkCity('India');
  const view = client.view(0);
  const wonder = city.detail!.options.find((o) => o.item.kind === 'Wonder')!;
  const unit = city.detail!.options.find((o) => o.item.kind === 'Unit')!;
  Object.assign(city.detail!, { producing: wonder.item, production_stored: 12, production_cost: wonder.cost });
  act(() => useGame.setState({ selection: { kind: 'city', id: city.id }, orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [unit.item] }]] }));
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="production-switch"]')!.textContent).toMatch(/already put into [^·]+ \(\d+\u00a0tiles?\u00a0[NESW]+\);/);
});

it('shows a world wonder on the tile that holds its progress, and names that tile until one is chosen', async () => {
  const { client, city } = await greatWorkCity('India');
  const view = client.view(0);
  const first = city.detail!.options.find((o) => o.item.kind === 'Wonder')!.item;
  if (first.kind !== 'Wonder') throw new Error('no wonder to build');
  const sites = city.detail!.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === first.building);
  const kept = sites.at(-1)!;
  expect(sites.length).toBeGreaterThan(1);
  // 20 unassigned Production joins the 60 banked: the card and the prompt give the same total.
  Object.assign(kept, { production_banked: 60, production_stored: 80 });
  const cards = () => [...container.querySelectorAll<HTMLElement>(`.cp-great-works .production-choice[data-item^="w:${first.building}:"]`)];
  act(() => useGame.setState({ selection: { kind: 'city', id: city.id } }));
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(cards()).toHaveLength(1);
  expect(cards()[0]!.querySelector('.prod-progress')!.textContent).toBe(`80/${kept.cost} kept`);
  // One line: the progress and its tile.
  expect(cards()[0]!.querySelector('.prod-cost')!.textContent).toMatch(new RegExp(`^80/${kept.cost} kept on .*\\d\u00a0tiles?\u00a0[NESW]+$`));
  // The city's Kept line sets the tile in brackets, so its dots only part one item from the next.
  Object.assign(city.detail!, { production_banked: [{ item: kept.item, progress: 60 }, { item: { kind: 'Improvement', improvement: 'Farm', tile: neighbors(city.pos)[0]! }, progress: 9 }] });
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  expect(container.querySelector('[data-testid="city-banked"]')!.textContent).toMatch(/^Kept [^·(]+ \(\d\u00a0tiles?\u00a0[NESW]+\)\u00a060\/\d+ · Farm[^·(]* \(1\u00a0tile\u00a0[NESW]+\)\u00a09\//);
  // The card steps aside while the tile is chosen, so the prompt names the tile.
  act(() => cards()[0]!.querySelector<HTMLButtonElement>('button.prod')!.click());
  expect(container.querySelector('[data-testid="placement-banked"]')!.textContent).toMatch(new RegExp(`^80/${kept.cost} is kept on .*\\d\u00a0tiles?\u00a0[NESW]+\\.$`));
  act(() => useGame.getState().set({ place: null }));
  // Choosing another tile shows that one, without the progress it would not get.
  act(() => useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [first] }]] }));
  expect(cards()).toHaveLength(1);
  expect(cards()[0]!.textContent).not.toMatch(/kept/i);
});

it('keeps the city selected after placing a world wonder so Great Works stays visible', async () => {
  const { client, city } = await greatWorkCity('India');
  const view = client.view(0);
  const wonderOpt = city.detail!.options.find((o) => o.item.kind === 'Wonder')!;
  expect(wonderOpt).toBeDefined();
  if (wonderOpt.item.kind !== 'Wonder') return;
  const { building, tile } = wonderOpt.item;
  act(() => useGame.setState({ selection: { kind: 'city', id: city.id } }));
  act(() => root.render(<CityPanel city={city} view={view} />));

  const card = container.querySelector<HTMLElement>(`.cp-great-works .production-choice[data-item^="w:${building}:"]`)!;
  expect(card).not.toBeNull();
  act(() => card.querySelector<HTMLButtonElement>('button.prod')!.click());
  expect(useGame.getState().place).toEqual({ city: city.id, building, intent: 'build', pick: null });
  act(() => root.render(<CityPanel city={city} view={view} />));

  expect(pickerClick(tile)).toBe(true);
  expect(useGame.getState().place?.pick).toEqual(tile);
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(useGame.getState().place).toBeNull();
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
  expect(useGame.getState().orders[0]).toContainEqual({
    type: 'SetProductionQueue',
    city: city.id,
    queue: [{ kind: 'Wonder', building, tile }],
  });
  expect(container.querySelector('.cp-great-works')).not.toBeNull();
});

async function greatWorkCity(faction: 'Switzerland' | 'India' | 'Egypt') {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', faction, 'Byzantium', 'Ada', 'Bo'));
  client.endTurn({});
  const state = client.debugState();
  const city = state.cities.find((c) => c.owner === 0)!;
  city.population = 8;
  city.buildings = ['Factory'];
  // Egypt's mission asks for the Suez Canal, which needs a Bank in two cities.
  if (faction === 'Egypt') {
    city.buildings.push('Bank');
    keepAliveCity(state, 0, fromOffset(0, 0)).buildings = ['Bank'];
  }
  state.players[0].techs = [...TECHS];
  state.players[0].gold = 100_000;
  beginWonder(state, 0, city.id);
  const view = client.view(0);
  const c = view.cities.find((x) => x.id === city.id)!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<CityPanel city={c} view={view} />));
  return { client, city: c };
}

it.each([
  ['Switzerland'],
  ['India'],
  ['Egypt'],
] as const)('%s sees its world wonders to build, never to buy', async (faction) => {
  await greatWorkCity(faction);
  const section = container.querySelector('.cp-great-works')!;
  expect(section.querySelector(':scope > summary')).toBeNull();
  expect(section.querySelector('.cp-great-works-head')?.textContent).toContain('World wonders');
  const buildableCount = section.querySelectorAll('.production-choice.wonder-site').length;
  expect(buildableCount).toBeGreaterThan(0);
  expect(section.querySelectorAll('.production-choice')).toHaveLength(buildableCount);
  expect(section.querySelectorAll('.hint')).toHaveLength(1);
  for (const card of section.querySelectorAll('.production-choice')) expect(card.textContent).not.toContain('one in the world');
  expect(section.querySelectorAll('.btn-buy')).toHaveLength(0);
  expect(section.querySelectorAll('.prod-buy-why')).toHaveLength(0);
  expect(section.querySelectorAll('.queue-add').length).toBe(buildableCount);
});

it('offers another wonder after the first is built, never the same one', async () => {
  const { client, city } = await greatWorkCity('India');
  const base = client.view(0);
  const own = base.cities.find((c) => c.id === city.id)!;
  const builtOne: CityView = { ...own, detail: { ...own.detail!, options: own.detail!.options.filter((o) => !(o.item.kind === 'Wonder' && o.item.building === 'MaribDam')) } };
  const view: PlayerView = {
    ...base, cities: [builtOne],
    great_works: [...(base.great_works ?? []).filter((w) => w.player !== 0), { player: 0, built: ['MaribDam'], building: null, city: null, progress: 0, cost: 0, production_per_turn: 0, turns: null, blocker: null }],
  };
  act(() => useGame.setState({ views: [view] }));
  act(() => root.render(<CityPanel city={builtOne} view={view} />));
  const wonders = new Set(builtOne.detail!.options.flatMap((o) => o.item.kind === 'Wonder' && o.item.building !== 'YamRelayStation' ? [o.item.building] : []));
  expect(wonders.size).toBeGreaterThan(0);
  const cards = [...container.querySelectorAll('.cp-great-works .production-choice')];
  expect(cards).toHaveLength(wonders.size);
  expect(cards.some((c) => c.textContent!.includes('Marib Dam'))).toBe(false);
});

it.each(fortNames)('names the %s fort in the queue and disabled Buy controls', async (faction, name) => {
  const { client, city } = await renderCity(faction);
  const state = client.debugState();
  state.players[0].techs.push('Masonry');
  const view = client.view(0);
  const updated = view.cities.find((c) => c.id === city.id)!;
  act(() => useGame.setState({ views: [view] }));
  act(() => root.render(<CityPanel city={updated} view={view} />));

  const card = container.querySelector('.production-choice[data-item="b:Walls"]')!;
  const buy = card.querySelector<HTMLButtonElement>('.btn-buy')!;
  expect(buy.disabled).toBe(true);
  expect(card.querySelector('[data-testid="queue-all"]')?.textContent).toBe(`Queue ${name} + 5 upgrades`);
  expect(card.querySelector('.production-refusal')?.textContent).toBe(`${name} can't be bought.`);
  expect(container.querySelector('.purchase-status')?.textContent).not.toContain(`${name} can't be bought.`);
  expect(card.querySelector<HTMLButtonElement>('.prod')?.disabled).toBe(false);
  act(() => buy.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('the Raze confirm of a city holding a world wonder lists what burns', async () => {
  const { city, view } = await renderCity();
  city.original_capital = false;
  city.detail!.captured = true;
  city.detail!.raze_blocker = undefined;
  city.detail!.buildings = ['Granary', 'Workshop'];
  const site = tileIndex(neighbors(city.pos)[1], view.width, view.height);
  view.tiles[site] = { ...view.tiles[site], landmark: { building: 'MaribDam', city: city.id, of: 0 } };
  act(() => root.render(<CityPanel city={city} view={view} />));
  // The row stays one short line: the confirm lists what burns, once.
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).not.toContain('Marib Dam');
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!.click());
  const confirm = container.querySelector('[data-testid="raze-confirm"]')!;
  expect([...confirm.querySelectorAll('li')].map((li) => li.textContent)).toEqual(['the Marib Dam', '2 buildings: Granary, Workshop']);
  const confirmButton = confirm.querySelector('[data-testid="raze-confirm-go"]')!;
  expect(confirmButton.textContent).toBe(`Raze ${city.name}`);
  expect(confirmButton.className).toContain('danger');
  expect(confirmButton.className).not.toBe(confirm.querySelector('[data-testid="raze-keep"]')!.className);
});

it('stops the active build in one click, starting the next queued item', async () => {
  const { city, view } = await renderCity();
  const d = city.detail!;
  const first = d.options[0].item, second = d.options[1].item;
  useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [first, second] }]] });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const stop = container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!;
  expect(stop.getAttribute('title')).toBeNull();
  expect(stop.closest('.tip-trigger')).not.toBeNull();
  act(() => stop.click());
  const set = useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue');
  expect(set).toEqual({ type: 'SetProductionQueue', city: city.id, queue: [second] });
});

it('leads the unit list with the best unit the city can build, the one short of Iron beneath it', async () => {
  const { city, view } = await renderCity();
  const spear = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  const pike = { ...spear, item: { kind: 'Unit' as const, unit: 'Pikeman' as const }, cost: spear.cost * 2, resource_blocker: 'Needs 10 Iron: you have 0. Bring an Iron deposit inside your borders.', supply_need: 'Iron' as const };
  city.detail!.options.push(pike);
  act(() => root.render(<CityPanel city={city} view={view} />));
  const card = container.querySelector('.production-choice[data-item="u:Spearman"]')!;
  expect(card.closest('details')).toBeNull();
  const better = card.parentElement!.querySelector('.unit-better[data-better="u:Pikeman"]')!;
  expect(better.textContent).toContain('Reisläufer needs 10 Iron'); // the Swiss Pikeman
  expect(container.querySelector('.production-choice[data-item="u:Pikeman"]')).toBeNull();
  // Nothing queued: it can't be queued yet, so the button is off.
  expect(better.querySelector<HTMLButtonElement>('[aria-label="Queue Reisläufer"]')!.disabled).toBe(true);
  // Queued behind a build, its queue row says what it waits for instead of a turn count.
  Object.assign(city.detail!, { producing: spear.item, production_queue: [pike.item] });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('[data-testid="production-queue"] li .queue-turns')!.textContent).toBe('needs 10 Iron');
});

it('a build that cannot start shows its reason and no turns (#2650)', async () => {
  const { city, view } = await renderCity();
  const base = city.detail!.options.find((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman')!;
  const factory = { ...base, item: { kind: 'Building' as const, building: 'Factory' as const }, cost: 400, turns: 36, supply_need: 'Oil' as const, resource_blocker: 'Needs 10 Oil: you have 0. Bring an Oil deposit inside your borders.' };
  city.detail!.options.push(factory);
  const show = () => act(() => root.render(<CityPanel city={{ ...city }} view={{ ...view }} />));
  const card = () => container.querySelector('.production-choice[data-item="b:Factory"]')!;
  show();
  expect(card().querySelector('.prod-turns')).toBeNull();
  expect(card().querySelector('.prod-blocked')!.textContent).toBe('Needs 10 Oil: you have 0. Bring an Oil deposit inside your borders.');
  expect(container.querySelector('.production-choice[data-item="u:Spearman"] .prod-turns')!.textContent).toMatch(/turn/);
  Object.assign(city.detail!, { producing: base.item, production_queue: [factory.item] });
  show();
  expect(container.querySelector('[data-testid="production-queue"] li .queue-turns')!.textContent).toBe('needs 10 Oil');
});

it('while the Royal Tomb stops the city, build cards do not say "No output" (#2650)', async () => {
  const { client, city: c } = await renderCity('Egypt', undefined, 2);
  const show = () => {
    const view = client.view(0), city = view.cities.find((x) => x.id === c.id)!;
    for (const o of city.detail!.options) o.turns = 0;
    act(() => root.render(<CityPanel city={city} view={view} />));
  };
  const turns = () => [...container.querySelectorAll('.production-choice .prod-turns')].map((x) => x.textContent);
  show();
  expect(turns()).toContain('No output');
  beginGreatDeed(client.debugState(), 0);
  client.debugState().players[0].tombWork = true;
  show();
  expect(container.querySelector('.cp-choose-title')!.textContent).toBe('Queue for after the Royal Tomb');
  expect(turns()).not.toContain('No output');

  const mine = client.debugState().cities.find((x) => x.id === c.id)!;
  mine.producing = { kind: 'Building', building: 'Granary' };
  mine.productionQueue = [{ kind: 'Unit', unit: 'Scout' }];
  show();
  expect(container.querySelector('.queue-turns')!.textContent).toBe('waits for the Royal\u00a0Tomb');
});

it('labels each military unit in the production list with its class, and Scouts and Settlers with none', async () => {
  await renderCity();
  const label = (unit: string) => container.querySelector(`[aria-label="Build ${unit}"] [data-testid="class-label"]`)?.textContent ?? null;
  expect(label('Spearman')).toBe('Melee line');
  expect(label('Archer')).toBe('Ranged');
  expect(label('Scout')).toBeNull();
});

it('replaces the Now producing turn count with a blocked state when a Walls upgrade is under attack, and restores it once clear', async () => {
  const cases: { faction: Faction; building: 'Walls' | 'UpgradeWalls'; stored: number; cost: number; label: string }[] = [
    { faction: 'India', building: 'UpgradeWalls', stored: 250, cost: 240, label: 'Upgrade Walls (+10%)' },
  ];
  for (const c of cases) {
    const { client, city } = await renderCity(c.faction);
    const state = client.debugState();
    if (!state.players[0].techs.includes('Masonry')) state.players[0].techs.push('Masonry');
    if (c.building === 'UpgradeWalls') state.cities.find((x) => x.id === city.id)!.buildings.push('Walls');
    const view = client.view(0);
    const active = view.cities.find((x) => x.id === city.id)!;
    const item = { kind: 'Building' as const, building: c.building };
    Object.assign(active.detail!, {
      producing: item,
      production_stored: c.stored,
      production_cost: c.cost,
      turns_to_complete: 1,
      walls_blocked: true,
    });
    act(() => root.render(<CityPanel city={active} view={view} />));
    expect(container.querySelector('.cp-now-name')!.textContent).toBe(c.label);
    const turns = container.querySelector('.cp-now-turns')!.textContent!;
    expect(turns).toContain(`${c.stored}/${c.cost} so far`);
    expect(turns).toContain('Blocked');
    expect(turns).not.toContain('1 turn');
    expect(container.querySelector('[data-testid="city-production"]')!.classList.contains('paused')).toBe(true);
    expect(container.querySelector('[data-testid="now-walls-under-attack"]')!.textContent).toBe(WALLS_UNDER_ATTACK_NOTE);


    // Once clear of attack, the forecast returns to normal.
    active.detail!.walls_blocked = false;
    act(() => root.render(<CityPanel city={active} view={view} />));
    const cleared = container.querySelector('.cp-now-turns')!.textContent!;
    expect(cleared).toContain(`${c.stored}/${c.cost} so far`);
    expect(cleared).toContain('1 turn');
    expect(cleared).not.toContain('Blocked');
    expect(container.querySelector('[data-testid="city-production"]')!.classList.contains('paused')).toBe(false);
    expect(container.querySelector('[data-testid="now-walls-under-attack"]')).toBeNull();
  }
});

it('a siege delays only the queued upgrade', async () => {
  const { client, city } = await renderCity('Switzerland');
  const state = client.debugState();
  if (!state.players[0].techs.includes('Masonry')) state.players[0].techs.push('Masonry');
  const view = client.view(0);
  const besieged = view.cities.find((x) => x.id === city.id)!;
  const spear = { kind: 'Unit' as const, unit: 'Spearman' as const };
  const queue = [spear, { kind: 'Building' as const, building: 'Walls' as const }, { kind: 'Building' as const, building: 'UpgradeWalls' as const }, spear];
  useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue }]] });
  const rows = () => [...container.querySelectorAll('[aria-label="Production queue"] .queue-turns')].map((el) => el.textContent);
  besieged.detail!.walls_blocked = true;
  act(() => root.render(<CityPanel city={besieged} view={view} />));
  expect(rows()).toEqual([expect.stringMatching(/^\d+ turns?$/), 'under attack', expect.stringMatching(/^\d+ turns?$/)]);
  besieged.detail!.walls_blocked = false;
  act(() => root.render(<CityPanel city={besieged} view={view} />));
  expect(rows()).toEqual([1, 2, 3].map(() => expect.stringMatching(/^\d+ turns?$/)));
});

it('offers the Redoubt first under attack and keeps the build running', async () => {
  const { client, city } = await renderCity('Switzerland');
  const state = client.debugState();
  if (!state.players[0].techs.includes('Masonry')) state.players[0].techs.push('Masonry');
  const view = client.view(0);
  const besieged = view.cities.find((x) => x.id === city.id)!;
  besieged.detail!.walls_blocked = true;
  const walls = { kind: 'Building' as const, building: 'Walls' as const };
  const spear = { kind: 'Unit' as const, unit: 'Spearman' as const };

  act(() => root.render(<CityPanel city={besieged} view={view} />));
  expect(container.querySelector('[data-testid="defend-walls"]')?.textContent).toContain('Build Alpine Redoubt');
  // Pending switch to Alpine Redoubt while besieged.
  useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [walls] }]] });
  act(() => root.render(<CityPanel city={besieged} view={view} />));
  const pendingTurns = container.querySelector('.cp-now-turns')!.textContent!;
  expect(pendingTurns).not.toContain('Blocked');
  expect(container.querySelector('[data-testid="now-walls-under-attack"]')).toBeNull();

  // Active non-Walls build while besieged still shows its turn forecast.
  useGame.setState({ orders: [[]] });
  Object.assign(besieged.detail!, { producing: spear, production_stored: 10, production_cost: 40, turns_to_complete: 3 });
  act(() => root.render(<CityPanel city={besieged} view={view} />));
  const unitTurns = container.querySelector('.cp-now-turns')!.textContent!;
  expect(unitTurns).toContain('10/40 so far');
  expect(unitTurns).toContain('3 turns');
  expect(unitTurns).not.toContain('Blocked');
  expect(container.querySelector('[data-testid="now-walls-under-attack"]')).toBeNull();
});

it('scopes razeConfirm and placementReturnScroll by city.id so switching cities never leaks them (#3256)', async () => {
  const { city, view } = await renderCity('Switzerland', 400, 3);
  const cityA: CityView = {
    ...structuredClone(city),
    id: 101,
    name: 'Alpha',
    original_capital: false,
    detail: { ...structuredClone(city.detail!), captured: true, raze_blocker: undefined },
  };
  const cityB: CityView = {
    ...structuredClone(city),
    id: 202,
    name: 'Beta',
    original_capital: false,
    detail: { ...structuredClone(city.detail!), captured: true, raze_blocker: undefined },
  };
  const view2: PlayerView = { ...view, cities: [cityA, cityB] };
  useGame.setState({ views: [view2], orders: [[]], errors: [[]] });

  // Open Confirm Raze on City A.
  act(() => root.render(<CityPanel city={cityA} view={view2} />));
  const razeBtnA = container.querySelector<HTMLButtonElement>('[data-testid="city-raze"] button')!;
  act(() => razeBtnA.click());
  expect(container.querySelector('[data-testid="raze-confirm"]')?.textContent).toContain('Raze Alpha?');

  // Switching directly to City B must NOT open City B into Confirm Raze.
  act(() => root.render(<CityPanel city={cityB} view={view2} />));
  expect(container.querySelector('[data-testid="raze-confirm"]')).toBeNull();
  expect(container.querySelector('[data-testid="city-raze"] button')?.textContent).toBe('Raze city');

  // Switching back to City A must also stay closed (not resurrect stale confirm).
  act(() => root.render(<CityPanel city={cityA} view={view2} />));
  expect(container.querySelector('[data-testid="raze-confirm"]')).toBeNull();

  // placementReturnScroll: enter placement mode from a scrolled City A, then switch to City B and clear place.
  const panelA = container.querySelector<HTMLDivElement>('.city-panel')!;
  panelA.scrollTop = 240;
  const buyTileBtn = container.querySelector<HTMLButtonElement>('button[data-testid="city-buy-tile"]');
  expect(buyTileBtn).not.toBeNull();
  expect(buyTileBtn!.disabled).toBe(false);
  act(() => buyTileBtn!.click());
  expect(useGame.getState().place?.city).toBe(cityA.id);

  // Switch to City B while clearing place: City B's scrollTop must NOT be overwritten with City A's 240.
  act(() => {
    useGame.setState({ place: null });
    root.render(<CityPanel city={cityB} view={view2} />);
  });
  const panelB = container.querySelector<HTMLDivElement>('.city-panel')!;
  expect(panelB.scrollTop).not.toBe(240);
});


it('checks supply for an upgrade chain only when its first missing building starts now', async () => {
  const { city, view } = await renderCity('Switzerland');
  const granary = city.detail!.options.find(o => o.item.kind === 'Building' && o.item.building === 'Granary')!;
  granary.resource_blocker = 'Needs 1 Iron';
  const mill = { kind: 'Building', building: 'Mill' } as const;
  city.detail!.unavailable.push({ item: mill, cost: 180, reason: 'Requires Granary', prerequisite_building: 'Granary', production_banked: 0 });
  act(() => root.render(<CityPanel city={city} view={view} />));
  const action = () => container.querySelector<HTMLButtonElement>('.upgrade-queue')!;
  expect(action().getAttribute('aria-disabled')).toBe('true');
  act(() => action().click());
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => container.querySelector<HTMLButtonElement>('[data-item="u:Spearman"] button.prod')!.click());
  expect(action().getAttribute('aria-disabled')).toBeNull();
  act(() => action().click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id,
    queue: [{ kind: 'Unit', unit: 'Spearman' }, granary.item, mill] }]);
});

it('names the blocked ancestor and rechecks it when a continuing build is moved', async () => {
  const { city, view } = await renderCity('India', 0, 3);
  const forge = { kind: 'Building', building: 'Forge' } as const;
  const factory = { kind: 'Building', building: 'Factory' } as const;
  const reason = 'Requires population 4 (currently 3)';
  const detail = city.detail!;
  detail.unavailable.push(
    { item: forge, cost: 320, reason, production_banked: 0 },
    { item: factory, cost: 440, reason: 'Requires Forge', prerequisite_building: 'Forge', production_banked: 0,
      queue_blocker: { item: forge, reason } });
  const button = () => container.querySelector<HTMLButtonElement>('[aria-label="Queue Factory after Forge"]')!;
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.upgrade-reason')!.textContent).toContain('Forge · Requires population 4');
  act(() => button().click());
  expect(useGame.getState().orders[0]).toEqual([]);
  detail.producing = forge;
  detail.unavailable.at(-1)!.queue_blocker = { item: factory, reason: 'Requires population 6 (currently 3)' };
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.upgrade-reason')!.textContent).toContain('Factory · Requires population 6');
  // Clearing and re-adding the Forge in one turn still continues the standing build.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [] }]);
  expect(container.querySelector('.upgrade-reason')!.textContent).toContain('Factory · Requires population 6');
  act(() => container.querySelector<HTMLButtonElement>('[data-item="u:Spearman"] button.prod')!.click());
  expect(container.querySelector('.upgrade-reason')!.textContent).toContain('Forge · Requires population 4');
});

it('guards blocked desktop queue moves and removes in place while preserving legal reordering', async () => {
  const { city, view } = await renderCity('India', 0, 6);
  const spear = { kind: 'Unit', unit: 'Spearman' } as const;
  const scout = { kind: 'Unit', unit: 'Scout' } as const;
  const mill = { kind: 'Building', building: 'Mill' } as const;
  const works = { kind: 'Building', building: 'FertilizerWorks' } as const;
  const baseOpt = city.detail!.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Granary')!;
  city.detail!.options.push({ ...baseOpt, item: mill, cost: 180 });
  city.detail!.unavailable.push({ item: works, cost: 220, reason: 'Requires Mill', prerequisite_building: 'Mill', production_banked: 0 });
  const initialQueue = [spear, mill, works];
  useGame.setState({ orders: [[{ type: 'SetProductionQueue', city: city.id, queue: initialQueue }]] });
  act(() => root.render(<CityPanel city={city} view={view} />));

  const btn = (label: string) => container.querySelector<HTMLButtonElement>(`[aria-label="${label}"]`)!;
  const currentQueue = () => (useGame.getState().orders[0].find((o) => o.type === 'SetProductionQueue') as { queue: unknown[] } | undefined)?.queue;

  // Blocked edits carry aria-disabled, aria-description, a Tip wrapper, and refuse clicks with an in-place notice.
  for (const [label, expected] of [
    ['Move Mill down', 'Fertilizer Works needs Mill first.'],
    ['Move Fertilizer Works up', 'Fertilizer Works needs Mill first.'],
    ['Remove Mill from queue', 'Fertilizer Works needs Mill. Remove Fertilizer Works first.'],
  ] as const) {
    const el = btn(label);
    expect(el.getAttribute('aria-disabled')).toBe('true');
    expect(el.getAttribute('aria-description')).toBe(expected);
    expect(el.getAttribute('title')).toBeNull();
    expect(el.closest('.tip-trigger')).not.toBeNull();
    act(() => el.click());
    expect(currentQueue()).toEqual(initialQueue);
    expect(container.querySelector('[data-testid="queue-edit-notice"]')?.textContent).toContain(expected);
  }

  // Legal reorder: moving Mill up ahead of Spearman succeeds and clears the notice.
  expect(btn('Move Mill up').getAttribute('aria-disabled')).toBeNull();
  act(() => btn('Move Mill up').click());
  expect(currentQueue()).toEqual([mill, spear, works]);
  expect(container.querySelector('[data-testid="queue-edit-notice"]')).toBeNull();

  // Moving Spearman down behind Fertilizer Works is also legal (Mill stays first), then stopping Mill is blocked.
  act(() => btn('Move Spearman down').click());
  expect(currentQueue()).toEqual([mill, works, spear]);
  const stopMill = container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!;
  expect(stopMill.getAttribute('aria-disabled')).toBe('true');
  expect(stopMill.getAttribute('aria-description')).toBe('Fertilizer Works needs Mill. Remove Fertilizer Works first.');
  act(() => stopMill.click());
  expect(currentQueue()).toEqual([mill, works, spear]);
  expect(container.querySelector('[data-testid="queue-edit-notice"]')?.textContent)
    .toContain('Fertilizer Works needs Mill. Remove Fertilizer Works first.');

  // Removing Fertilizer Works unblocks stopping Mill.
  act(() => btn('Remove Fertilizer Works from queue').click());
  expect(currentQueue()).toEqual([mill, spear]);
  expect(container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!.getAttribute('aria-disabled')).toBeNull();
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!.click());
  expect(currentQueue()).toEqual([spear]);

  // Also works in online play without invoking client.validate.
  const validate = vi.fn(() => []);
  const remote = { ...useGame.getState().client!, kind: 'remote' as const, validate };
  useGame.setState({ client: remote, orders: [[{ type: 'SetProductionQueue', city: city.id, queue: [scout, mill, works] }]] });
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(btn('Remove Mill from queue').getAttribute('aria-disabled')).toBe('true');
  expect(validate).not.toHaveBeenCalled();
});

describe('a province city', () => {
  const FORGE = { kind: 'Building', building: 'Forge' } as const;
  async function governed() {
    const made = await renderCity('Switzerland', undefined, 3);
    const pick = { kind: 'Building', building: 'Granary' } as const;
    const detail = { ...made.city.detail!, producing: pick, production_queue: [], province: 4, governed: true, governor_next: { kind: 'Building', building: 'Library' } as const };
    const city = { ...made.city, detail };
    const view = { ...made.view, cities: made.view.cities.map((c) => (c.id === city.id ? city : c)),
      provinces: { hand_run: [], provinces: [{ id: 4, name: 'Raetia', focus: 'Balanced' as const, cities: [city.id] }], next_name: null, replacements: [], offer: false } };
    useGame.setState({ views: [view], orders: [[]] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    return { city, view, pick };
  }

  it('names its province, says who chose the build and what comes next, and offers no Automate', async () => {
    await governed();
    const text = container.textContent!;
    expect(text).toContain('Raetia');
    expect(text).toContain('The governor chose this: +10% Production.');
    expect(text).toContain('Library');
    expect(container.querySelector('[data-advisor-target="automate"]')).toBeNull();
  });

  it('explains why the governor chose Walls with the faction’s fort name', async () => {
    const made = await renderCity('Switzerland', undefined, 3);
    const walls = { kind: 'Building', building: 'Walls' } as const;
    const rival = { ...made.view.players[0]!, id: 1, name: 'Rome', faction: 'Rome' as const, team: 1, alive: true };
    const detail = { ...made.city.detail!, producing: walls, production_queue: [], province: 4, governed: true, governor_walls_neighbour: 1 };
    const city = { ...made.city, detail };
    const view = {
      ...made.view,
      players: [made.view.players[0]!, rival],
      cities: made.view.cities.map((c) => (c.id === city.id ? city : c)),
      provinces: { hand_run: [], provinces: [{ id: 4, name: 'Raetia', focus: 'Balanced' as const, cities: [city.id] }], next_name: null, replacements: [], offer: false },
    };
    useGame.setState({ views: [view], orders: [[]] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    expect(container.querySelector('[data-testid="now-governed-reason"]')?.textContent).toBe('Alpine Redoubt: Rome’s land is within 4 tiles.');
  });

  it('joins a province or comes back once a province exists, and either can be undone', async () => {
    const { city, view } = await governed();
    const show = (own: object) => {
      const next = { ...view, provinces: { ...view.provinces, ...own } };
      useGame.setState({ views: [next], orders: [[]] });
      act(() => root.render(<CityPanel city={city} view={next} />));
    };
    const press = (text: string) => act(() => [...container.querySelectorAll('button')].find((b) => b.textContent === text)!.click());
    expect(container.textContent).not.toContain('Run this city yourself');
    show({ free_choice: true });
    press('Run this city yourself');
    expect(useGame.getState().orders[0]).toEqual([{ type: 'RunByHand', city: city.id }]);
    // The city is yours at once: only the choice and its Undo are left of the province.
    expect(container.querySelector('[data-testid="city-province"]')).toBeNull();
    // Another city taken after it changes nothing here.
    act(() => useGame.setState({ orders: [[{ type: 'RunByHand', city: city.id }, { type: 'RunByHand', city: 99 }]] }));
    expect(container.querySelector('[data-testid="city-province"]')).toBeNull();
    press('Undo');
    expect(useGame.getState().orders[0]).toEqual([{ type: 'RunByHand', city: 99 }]);
    expect(container.querySelector('[data-testid="city-province"]')).not.toBeNull();
    show({ free_choice: true, provinces: [], hand_run: [city.id] });
    press('Join a province');
    expect(useGame.getState().orders[0]).toEqual([{ type: 'JoinProvince', city: city.id }]);
    expect(container.textContent).toContain('A governor runs this city from next turn.');
    // A project ordered first stays ahead of the move, which ends it; a city coming back this turn changes nothing.
    show({ free_choice: true, provinces: [], hand_run: [city.id] });
    const before = [{ type: 'RunByHand' as const, city: 99 }, { type: 'SetProductionQueue' as const, city: city.id, queue: [{ kind: 'Project' as const, project: 'Gold' as const }] }];
    act(() => useGame.setState({ orders: [before] }));
    press('Join a province');
    expect(useGame.getState().orders[0]).toEqual([...before, { type: 'JoinProvince', city: city.id }]);
    show({ free_choice: false, provinces: [], hand_run: [city.id] });
    expect(container.textContent).not.toContain('Join a province');
  });

  it('orders a focus, and takes the order back when the old one is chosen again', async () => {
    await governed();
    const pick = (name: string) => act(() => [...container.querySelectorAll<HTMLButtonElement>('[data-testid="province-focus"] button')].find((b) => b.textContent === name)!.click());
    pick('Industry');
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProvinceFocus', province: 4, focus: 'Industry' }]);
    pick('Balanced');
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it.each([['Inca', 'Gold'], ['Egypt', 'Industry']] as const)('leaves out what the governors of %s can do nothing with: %s', async (faction, missing) => {
    const { city, view } = await governed();
    const players = view.players.map((p) => (p.id === city.owner ? { ...p, faction } : p));
    act(() => root.render(<CityPanel city={city} view={{ ...view, players }} />));
    const offered = [...container.querySelectorAll('[data-testid="province-focus"] button')].map((b) => b.textContent);
    expect(offered).toHaveLength(4);
    expect(offered).not.toContain(missing);
  });

  it('shows normal speed once the player runs the city or a mission takes the build', async () => {
    const { city, view, pick } = await governed();
    const y = city.detail.yields, plain = { ...y, total: { ...y.total, production: 1 } };
    const detail = { ...city.detail, turns_to_complete: 3, normal_speed: { yields: plain, turns: 9 } }, slow = { ...city, detail };
    const mission = { player: view.me, chapter: 1, route: 1, status: 'available' as const, cities: [{ city: city.id, next: pick }] };
    const v = { ...view, cities: view.cities.map((c) => (c.id === city.id ? slow : c)), missions: [mission] } as unknown as typeof view;
    const shows = (order: Order | null) => {
      useGame.setState({ views: [v], orders: [order ? [order] : []] });
      act(() => root.render(<CityPanel city={slow} view={v} />));
      return [!!container.querySelector('[data-testid="now-governed"]'), container.querySelector('.cp-now-left')?.textContent];
    };
    expect(shows(null)).toEqual([true, '3 turns']);
    expect(shows({ type: 'PursueMission', chapter: 1, route: 1, city: city.id })).toEqual([false, '9 turns']);
    expect(shows({ type: 'RunByHand', city: city.id })).toEqual([false, '9 turns']);
    // It has left its province, so nothing speaks of a governor.
    expect(container.querySelector('[data-testid="city-province"], [data-testid="own-pick-note"]')).toBeNull();
    expect(container.textContent).not.toMatch(/governor/i);
    expect(shows(null)).toEqual([true, '3 turns']);
  });

  it('never sends the governor’s build back as the player’s order once something goes ahead of it', async () => {
    const { city, pick } = await governed();
    expect(playerQueue(city, [pick], [FORGE, pick])).toEqual([FORGE]);
    // Work behind it leaves it first, where it keeps its boost.
    expect(playerQueue(city, [pick], [pick, FORGE])).toEqual([pick, FORGE]);
  });
});

it('calls a city held under Limited wars occupied, and offers to impose Peace once it can', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Rome', 'Germany', 'Ada', 'Bo'));
  const view = structuredClone(client.view(0)), city = view.cities.find((c) => c.owner === view.me)!;
  city.detail!.producing = null;
  city.detail!.resistance = 3;
  act(() => root.render(<CityPanel city={city} view={view} />));
  expect(container.querySelector('.cp-resist')).not.toBeNull();
  city.occupied_from = 1;
  act(() => root.render(<CityPanel city={{ ...city }} view={view} />));
  // It makes nothing until Peace, so a bar counting six turns would mislead (#4547).
  expect(container.querySelector('.cp-resist')).toBeNull();
  expect(container.querySelector('.cp-kicker')!.textContent).toBe('Occupied city');
  expect(container.querySelector('[data-testid="occupied-peace"]')!.textContent).toBe('Settle it at Peace');
  const tired = { total: 0, turns: 0, units: 0, cities: 0 };
  view.diplomacy.limited = { target: 1200, memory: 20, gold_percent: 0, wars: [{ enemy: view.players.find((p) => p.id === 1)!.team, mine: tired, theirs: tired, impose: true, cities: [] }] };
  act(() => root.render(<CityPanel city={city} view={{ ...view }} />));
  expect(container.querySelector('[data-testid="occupied-peace"]')!.textContent).toBe('Impose Peace');
  expect(bannerMeters(city, 'Germany')).toEqual([expect.objectContaining({ text: 'Occupied', fraction: null })]);
  act(() => root.render(<CityList view={view} />));
  expect(container.querySelector('.city-list-production')!.textContent).toBe('Occupied');
});

it('says what razing an occupied city costs before the click, and lets it be stopped', async () => {
  const { view, city } = await renderCity('Germany');
  view.diplomacy.limited = { target: 1200, memory: 20, gold_percent: 0, conquests: [], wars: [] } as never;
  Object.assign(city, { is_capital: false, original_capital: false, founder: 1, population: 3, occupied_from: 1, occupation_lock: 1 });
  Object.assign(city.detail!, { captured: true, producing: null, raze_blocker: undefined });
  const render = () => act(() => root.render(<CityPanel city={city} view={view} />));
  render();
  const button = (name: string) => [...container.querySelectorAll('button')].find((b) => b.textContent === name)!;
  expect(container.querySelector('[data-testid="occupied-city-card"]')!.textContent).toContain('If the garrison dies, replace it with your own military unit by the end of movement or lose the city.');
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('counts as a conquest');
  expect(container.textContent).not.toContain('Food, Gold and Science continue');
  act(() => { button('Raze city').click(); });
  const confirm = container.querySelector('[data-testid="raze-confirm"]')!.textContent!;
  for (const said of ['destroyed in 3 turns', 'Your army must hold it', 'sign Peace first', 'no land and no VP', 'Neighbours count it as a conquest', 'Your conquest points: 0 → 4']) {
    expect(confirm).toContain(said);
  }
  expect(confirm).not.toContain('Growth stops');
  render();
  act(() => { container.querySelector<HTMLButtonElement>('[data-testid="raze-confirm-go"]')!.click(); });
  expect(useGame.getState().orders[0]).toEqual([{ type: 'Raze', city: city.id, razing: true }]);
  city.razing = true;
  useGame.setState({ orders: [[]] });
  render();
  expect(container.querySelector('[data-testid="city-raze"]')!.textContent).toContain('your army must stay');
  const occupied = () => container.querySelector('[data-testid="occupied-city-card"]')!.textContent;
  expect(occupied()).not.toContain('Peace before the fire ends');
  city.raze_progress = [2, 5];
  render();
  expect(occupied()).toContain('Peace before the fire ends costs you credit for 5 population.');
  act(() => { button('Stop razing').click(); });
  expect(useGame.getState().orders[0]).toEqual([{ type: 'Raze', city: city.id, razing: false }]);
});
