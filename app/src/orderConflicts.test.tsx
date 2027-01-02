// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  buyCityMissionConflict,
  cityInfiniteProjectStall,
  infiniteProjectStall,
  missionCityProjectNotice,
  preReadyOrderWarnings,
  queueAfterMovingProjectToEnd,
  queueAfterStoppingProject,
} from './orderConflicts';
import { useGame } from './store';
import { FixtureClient } from './test/fixtureEngine';
import { CityBuy } from './ui/CityBuy';
import { CityPanel } from './ui/CityPanel';
import { SeatBar } from './ui/SeatBar';
import { UnitPanel } from './ui/UnitPanel';
import { MissionCardBody } from './missions/MissionCard';
import { MissionPicker } from './missions/MissionPicker';
import { missionNode } from './missions/model';
import { missionText, missionTree } from './missions/catalog';
import { useMissionsUi } from './missions/state';
import { useAdvisor } from './ui/advisorModel';
import { distance, hexAt, neighbors, tileIndex } from './hex';
import { Game } from './wasm-pkg/legatum.js';
import type { CityView, Faction, Order, PlayerView, ProductionItem, UnitView } from './types';

let host: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  useAdvisor.setState({ showing: null, quiet: false });
  useMissionsUi.setState({ picking: null, city: null, tapped: null, keys: false, live: false });
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

async function makeFixture(f0: Faction = 'Byzantium', f1: Faction = 'Sparta') {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', f0, f1, 'Ada', 'Bo'));
  const view = structuredClone(client.view(0)) as PlayerView;
  return { client, view };
}

describe('pre-Ready order-conflict helpers', () => {
  it('allows BuyCity on an active buyable Take mission started earlier, and warns on same-turn start, non-buyable terms, or unclosed Ring (#5420)', async () => {
    const { view } = await makeFixture('Byzantium', 'Sparta');
    view.turn = 15;
    const targetCity = {
      id: 99,
      owner: 1,
      name: 'Pylos',
      pos: { q: 5, r: 5 },
      is_capital: false,
      visible: true,
      population: 3,
      hp: 100,
      max_hp: 100,
      strength: 10,
      walls: false,
      detail: null,
    } as unknown as CityView;
    view.cities.push(targetCity);

    // 1. Active buyable Take mission ("Drive out your hireling", chapter 2 route 2, Hold(3)) started on an earlier turn:
    // under #5420, buying Pylos counts toward the mission -> NO warning.
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 2,
        status: 'active',
        since: 12,
        city: view.cities[0]!.id,
        targets: [{ city: 99, name: 'Pylos', owner: 1, done: false }],
        deeds: [{ have: 0, need: 1, done: false }, { have: 0, need: 1, done: false }],
      } as never,
    ];
    expect(buyCityMissionConflict(view, 99, [])).toBeNull();

    // 2. Queued-this-turn PursueMission for the same buyable Take mission (since === view.turn):
    // core's begun_now rule drops the target -> WARNS to wait a turn.
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 2,
        status: 'available',
        cities: [
          {
            city: view.cities[0]!.id,
            deeds: [{ have: 0, need: 1, done: false }, { have: 0, need: 1, done: false }],
            targets: [{ city: 99, name: 'Pylos', owner: 1, done: false }],
          },
        ],
      } as never,
    ];
    const queued: Order[] = [{ type: 'PursueMission', chapter: 2, route: 2, city: view.cities[0]!.id }];
    const sameTurnConflict = buyCityMissionConflict(view, 99, queued);
    expect(sameTurnConflict).not.toBeNull();
    expect(sameTurnConflict?.cityName).toBe('Pylos');
    expect(sameTurnConflict?.text).toContain('wait a turn');

    // 3. Non-buyable terms (Terms::Triumph — Rome chapter 1 route 1 "Walk home in triumph"):
    // even when active from an earlier turn, BuyCity does not satisfy Triumph -> WARNS.
    const rome = await makeFixture('Rome', 'Sparta');
    rome.view.turn = 15;
    rome.view.cities.push(structuredClone(targetCity));
    rome.view.missions = [
      {
        player: 0,
        chapter: 1,
        route: 1,
        status: 'active',
        since: 12,
        city: rome.view.cities[0]!.id,
        targets: [{ city: 99, name: 'Pylos', owner: 1, done: false }],
        deeds: [{ have: 0, need: 1, done: false }],
      } as never,
    ];
    const triumphConflict = buyCityMissionConflict(rome.view, 99, []);
    expect(triumphConflict).not.toBeNull();
    expect(triumphConflict?.text).toContain('Buying Pylos does not count as taking it');

    // Once the target is already done, no conflict.
    (rome.view.missions[0] as { targets: { done: boolean }[] }).targets[0]!.done = true;
    expect(buyCityMissionConflict(rome.view, 99, [])).toBeNull();

    // 4. Unclosed Deed::Ring (Mongols chapter 1 route 1) warns until ringed is true.
    const mongols = await makeFixture('Mongols', 'Sparta');
    mongols.view.turn = 15;
    mongols.view.cities.push(structuredClone(targetCity));
    mongols.view.missions = [
      {
        player: 0,
        chapter: 1,
        route: 1,
        status: 'active',
        since: 12,
        city: mongols.view.cities[0]!.id,
        targets: [{ city: 99, name: 'Pylos', owner: 1, ringed: false, done: false }],
        deeds: [{ have: 0, need: 3, done: false }, { have: 0, need: 1, done: false }],
      } as never,
    ];
    expect(buyCityMissionConflict(mongols.view, 99, [])?.text).toContain('closing the ring');
    (mongols.view.missions[0] as { targets: { ringed: boolean }[] }).targets[0]!.ringed = true;
    expect(buyCityMissionConflict(mongols.view, 99, [])).toBeNull();
  });

  it('detects infinite Projects ahead of queued builds, while allowing Egypt Grow and tail Projects', () => {
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    const science: ProductionItem = { kind: 'Project', project: 'Science' };
    const grow: ProductionItem = { kind: 'Project', project: 'Grow' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    const spear: ProductionItem = { kind: 'Unit', unit: 'Spearman' };

    const headStall = infiniteProjectStall([gold, granary, spear]);
    expect(headStall).not.toBeNull();
    expect(headStall?.projectIndex).toBe(0);
    expect(headStall?.blockedCount).toBe(2);
    expect(headStall?.text).toContain('2 queued builds behind it will not start');

    const midStall = infiniteProjectStall([granary, science, spear]);
    expect(midStall?.projectIndex).toBe(1);
    expect(midStall?.blockedCount).toBe(1);

    const fixed = queueAfterMovingProjectToEnd([gold, granary, spear], 0);
    expect(fixed).toEqual([granary, spear, gold]);
    expect(infiniteProjectStall(fixed)).toBeNull();

    expect(infiniteProjectStall([grow, granary], 'Egypt')).toBeNull();
    expect(infiniteProjectStall([granary, gold])).toBeNull();
  });

  it('skips stall warning and MissionPicker notice for a mission own project', async () => {
    const { view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    city.detail!.producing = gold;
    city.detail!.production_queue = [granary];
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 1,
        status: 'active',
        city: city.id,
        next: gold,
        deeds: [{ have: 0, need: 3, done: false }],
      } as never,
    ];

    // Gold project IS the mission's own `next` step -> core ends it automatically; no stall warning.
    expect(cityInfiniteProjectStall(view, city, [], 'Byzantium')).toBeNull();
    expect(preReadyOrderWarnings(view, [], [])).toEqual([]);
    // MissionPicker never says "replaces it with Gold project" when the city already runs Gold project.
    expect(missionCityProjectNotice(view, city.id, [], gold, false)).toBeNull();
  });

  it('skips stall warning and MissionPicker notice for a governor project pick', async () => {
    const { view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    city.detail!.governed = true;
    city.detail!.producing = gold;
    city.detail!.production_queue = [];

    // Player queues Granary behind the governor's Gold project: core drops the governor's pick at turn end.
    const orders: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [gold, granary] }];
    expect(cityInfiniteProjectStall(view, city, orders, 'Byzantium')).toBeNull();
    expect(preReadyOrderWarnings(view, orders, [])).toEqual([]);
    expect(missionCityProjectNotice(view, city.id, [], undefined, false)).toBeNull();
    expect(missionCityProjectNotice(view, city.id, [], granary, false)).toBeNull();
  });

  it('deduplicates when a city triggers both mission-hold and queue-stall warnings', async () => {
    const { view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    const library: ProductionItem = { kind: 'Building', building: 'Library' };
    city.detail!.producing = granary;
    city.detail!.production_queue = [];
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 1,
        status: 'active',
        city: city.id,
        next: library,
        deeds: [{ have: 0, need: 1, done: false }],
      } as never,
    ];
    const orders: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [gold, granary] }];
    const warnings = preReadyOrderWarnings(view, orders, []);
    expect(warnings.map((w) => w.kind)).toEqual(['mission_infinite_project']);
  });

  it('computes MissionPicker project notices and one-click project stop queues', async () => {
    const { view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    city.detail!.producing = { kind: 'Project', project: 'Gold' };
    city.detail!.production_queue = [{ kind: 'Building', building: 'Granary' }];

    const replaces = missionCityProjectNotice(view, city.id, [], { kind: 'Building', building: 'Library' }, false);
    expect(replaces?.replaces).toBe(true);
    expect(replaces?.text).toContain('replaces it with Library');

    const manual = missionCityProjectNotice(view, city.id, [], undefined, false);
    expect(manual?.replaces).toBe(false);
    expect(manual?.text).toContain('stop it');

    const stopped = queueAfterStoppingProject(city, []);
    expect(stopped?.queue).toEqual([{ kind: 'Building', building: 'Granary' }]);
  });
});

describe('UI integration for #5402 warnings', () => {
  it('shows inline capture-on-found warning on UnitPanel and clears when escorted', async () => {
    const { client, view } = await makeFixture('Switzerland', 'Germany');
    const ownCity = view.cities.find((c) => c.owner === 0)!;
    let pos = hexAt(0, view.width);
    let enemyPos = hexAt(1, view.width);
    for (let i = 0; i < view.tiles.length; i++) {
      const h = hexAt(i, view.width);
      if (view.cities.some((c) => distance(c.pos, h) < 4)) continue;
      const adj = neighbors(h).find((n) => tileIndex(n, view.width, view.height) >= 0);
      if (!adj) continue;
      pos = h;
      enemyPos = adj;
      break;
    }
    for (const h of [pos, enemyPos]) {
      const tile = view.tiles[tileIndex(h, view.width, view.height)]!;
      tile.terrain = 'Plains';
      tile.explored = true;
      tile.visible = true;
      tile.owner = null;
      tile.wonder = null;
    }
    const templateUnit = view.units[0]!;
    const settler: UnitView = {
      ...structuredClone(templateUnit),
      id: 700,
      owner: 0,
      kind: 'Settler',
      pos,
      hp: 100,
      max_moves: 2,
      moves_left: 2,
      military: false,
      ranged: 0,
      range: 0,
      strength: 0,
      fortify: 0,
      occupation_lock: null,
      goto: null,
      path: [],
      automation: null,
      standing_order: null,
    };
    const rival = view.players.find((p) => p.team !== view.team)!;
    const enemy: UnitView = {
      ...structuredClone(templateUnit),
      id: 701,
      owner: rival.id,
      kind: 'Spearman',
      pos: enemyPos,
      hp: 100,
      max_moves: 2,
      moves_left: 2,
      military: true,
      ranged: 0,
      range: 0,
      strength: 10,
      fortify: 0,
      occupation_lock: null,
      goto: null,
      path: [],
      automation: null,
      standing_order: null,
    };
    const rel = view.diplomacy.relations.find(
      (r) => (r.a === view.team && r.b === rival.team) || (r.a === rival.team && r.b === view.team),
    );
    if (rel) rel.state = 'War';
    else view.diplomacy.relations.push({ a: view.team, b: rival.team, state: 'War', effective_turn: view.turn, guarantee_until: 0, version: 0, war_id: 1, declarers: [view.team] });
    view.units = [...view.units, settler, enemy];
    expect(distance(ownCity.pos, pos)).toBeGreaterThanOrEqual(4);

    useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [[]], errors: [[]] });
    act(() => root.render(<UnitPanel unit={settler} view={view} />));
    expect(host.querySelector('[data-testid="settler-capture-warning"]')?.textContent).toContain(
      'capture this Settler before it founds the city',
    );

    const escort: UnitView = { ...enemy, id: 702, owner: 0, pos };
    const escortedView = { ...view, units: [...view.units, escort] };
    act(() => {
      useGame.setState({ views: [escortedView] });
      root.render(<UnitPanel unit={settler} view={escortedView} />);
    });
    expect(host.querySelector('[data-testid="settler-capture-warning"]')).toBeNull();
  });

  it('shows Take-mission conflict warning on CityBuy when queued on the mission start turn', async () => {
    const { client, view } = await makeFixture('Byzantium', 'Sparta');
    const targetCity = {
      id: 88,
      owner: 1,
      name: 'Pylos',
      pos: { q: 5, r: 5 },
      is_capital: false,
      visible: true,
      population: 3,
      hp: 100,
      max_hp: 100,
      strength: 10,
      walls: false,
      detail: null,
    } as unknown as CityView;
    view.cities.push(targetCity);
    view.economy.gold = 1000;
    view.city_buys = [
      { city: 88, buyer: 0, price: 400, breakdown: { total: 400, parts: [['Starting price', 400]] } },
    ];
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 2,
        status: 'available',
        cities: [
          {
            city: view.cities[0]!.id,
            deeds: [{ have: 0, need: 1, done: false }, { have: 0, need: 1, done: false }],
            targets: [{ city: 88, name: 'Pylos', owner: 1, done: false }],
          },
        ],
      } as never,
    ];
    const orders: Order[] = [{ type: 'PursueMission', chapter: 2, route: 2, city: view.cities[0]!.id }];
    useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [orders], errors: [[]] });
    act(() => root.render(<CityBuy view={view} city={targetCity} />));
    expect(host.querySelector('[data-testid="buy-city-mission-warning"]')?.textContent).toContain(
      'wait a turn',
    );
  });

  it('shows infinite-project queue stall warning with one-click Move to end on CityPanel and deduplicates with mission hold', async () => {
    const { client, view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    city.detail!.producing = gold;
    city.detail!.production_queue = [granary];

    useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [[]], errors: [[]] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    expect(host.querySelector('[data-testid="infinite-project-stall"]')?.textContent).toContain('never finishes');

    const moveBtn = host.querySelector<HTMLButtonElement>('[data-testid="infinite-project-move-end"]');
    expect(moveBtn).not.toBeNull();
    act(() => moveBtn!.click());
    const prodOrder = useGame.getState().orders[0]!.find((o) => o.type === 'SetProductionQueue');
    expect(prodOrder).toMatchObject({ type: 'SetProductionQueue', city: city.id, queue: [granary, gold] });

    // With an active mission held up by the same head project, only the mission warning ("Stop project") shows.
    const missionView = structuredClone(view);
    missionView.missions = [
      {
        player: 0,
        chapter: 2,
        route: 1,
        status: 'active',
        city: city.id,
        next: { kind: 'Building', building: 'Library' },
        deeds: [{ have: 0, need: 1, done: false }],
      } as never,
    ];
    act(() => {
      useGame.setState({ views: [missionView], orders: [[]] });
      root.render(<CityPanel city={missionView.cities.find((c) => c.id === city.id)!} view={missionView} />);
    });
    expect(host.querySelector('[data-testid="mission-stop-project"]')?.textContent).toBe('Stop project');
    expect(host.querySelector('[data-testid="infinite-project-stall"]')).toBeNull();
  });

  it('shows one-click Stop project on MissionCard and MissionPicker project notice', async () => {
    const { client, view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    city.detail!.producing = gold;
    city.detail!.production_queue = [];
    const tree = missionTree('Byzantium')!;
    const text = missionText('Byzantium', 2, 1)!;
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 1,
        status: 'active',
        city: city.id,
        next: { kind: 'Building', building: 'Granary' },
        deeds: [{ have: 0, need: 1, done: false }],
      } as never,
    ];
    useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [[]], errors: [[]] });
    const node = missionNode(view, 0, text, []);
    act(() => root.render(<MissionCardBody view={view} node={node} tree={tree} mine orders={[]} />));
    const stopBtn = host.querySelector<HTMLButtonElement>('[data-testid="mission-stop-project"]');
    expect(stopBtn?.textContent).toBe('Stop project');
    act(() => stopBtn!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [] }]);

    // MissionPicker notice when picking a city running an infinite project.
    const availView = structuredClone(view);
    availView.missions = [
      {
        player: 0,
        chapter: 2,
        route: 1,
        status: 'available',
        cities: [{ city: city.id, deeds: [{ have: 0, need: 1, done: false }] }],
      } as never,
    ];
    useGame.setState({ views: [availView], orders: [[]] });
    useMissionsUi.setState({ picking: { chapter: 2, route: 1 }, city: null, tapped: null, keys: false, live: false });
    act(() => root.render(<MissionPicker view={availView} />));
    expect(host.querySelector(`[data-testid="mission-city-project-${city.id}"]`)?.textContent).toContain('stop it');
  });

  it('surfaces Settler capture and order-conflict warnings in SeatBar without duplicating full text in PendingOrderList', async () => {
    const { client, view } = await makeFixture('Byzantium', 'Sparta');
    const ownCity = view.cities.find((c) => c.owner === 0)!;
    let pos = hexAt(0, view.width);
    let enemyPos = hexAt(1, view.width);
    for (let i = 0; i < view.tiles.length; i++) {
      const h = hexAt(i, view.width);
      if (view.cities.some((c) => distance(c.pos, h) < 4)) continue;
      const adj = neighbors(h).find((n) => tileIndex(n, view.width, view.height) >= 0);
      if (!adj) continue;
      pos = h;
      enemyPos = adj;
      break;
    }
    for (const h of [pos, enemyPos]) {
      const tile = view.tiles[tileIndex(h, view.width, view.height)]!;
      tile.terrain = 'Plains';
      tile.explored = true;
      tile.visible = true;
      tile.owner = null;
    }
    const templateUnit = view.units[0]!;
    const settler: UnitView = {
      ...structuredClone(templateUnit),
      id: 710,
      owner: 0,
      kind: 'Settler',
      pos,
      hp: 100,
      max_moves: 2,
      moves_left: 2,
      military: false,
      ranged: 0,
      range: 0,
      strength: 0,
      fortify: 0,
      occupation_lock: null,
      goto: null,
      path: [],
      automation: null,
      standing_order: null,
    };
    const rival = view.players.find((p) => p.team !== view.team)!;
    const enemy: UnitView = {
      ...structuredClone(templateUnit),
      id: 711,
      owner: rival.id,
      kind: 'Spearman',
      pos: enemyPos,
      hp: 100,
      max_moves: 2,
      moves_left: 2,
      military: true,
      ranged: 0,
      range: 0,
      strength: 10,
      fortify: 0,
      occupation_lock: null,
      goto: null,
      path: [],
      automation: null,
      standing_order: null,
    };
    const targetCity = {
      id: 88,
      owner: rival.id,
      name: 'Pylos',
      pos: { q: 1, r: 1 },
      is_capital: false,
      visible: true,
      population: 3,
      hp: 100,
      max_hp: 100,
      strength: 10,
      walls: false,
      detail: null,
    } as unknown as CityView;
    const rel = view.diplomacy.relations.find(
      (r) => (r.a === view.team && r.b === rival.team) || (r.a === rival.team && r.b === view.team),
    );
    if (rel) rel.state = 'War';
    else view.diplomacy.relations.push({ a: view.team, b: rival.team, state: 'War', effective_turn: view.turn, guarantee_until: 0, version: 0, war_id: 1, declarers: [view.team] });
    view.units = [...view.units, settler, enemy];
    view.cities.push(targetCity);
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 2,
        status: 'available',
        cities: [
          {
            city: ownCity.id,
            deeds: [{ have: 0, need: 1, done: false }, { have: 0, need: 1, done: false }],
            targets: [{ city: 88, name: 'Pylos', owner: rival.id, done: false }],
          },
        ],
      } as never,
    ];
    const orders: Order[] = [
      { type: 'FoundCity', unit: 710 },
      { type: 'PursueMission', chapter: 2, route: 2, city: ownCity.id },
      { type: 'BuyCity', city: 88 },
      {
        type: 'SetProductionQueue',
        city: ownCity.id,
        queue: [{ kind: 'Project', project: 'Gold' }, { kind: 'Building', building: 'Granary' }],
      },
    ];
    const warnings = preReadyOrderWarnings(view, orders, []);
    expect(warnings.map((w) => w.kind)).toEqual(['settler', 'buy_city_mission', 'infinite_project_queue']);

    useGame.setState({ screen: 'game', client, views: [view], humans: [0], seat: 0, ready: [false], orders: [orders], errors: [[]] });
    act(() => root.render(<SeatBar />));
    expect(host.querySelector('[data-testid="order-conflict-alerts"]')).not.toBeNull();
    expect(host.querySelector('[data-testid="order-warning-settler"]')?.textContent).toContain('Settler can be captured');
    expect(host.querySelector('[data-testid="order-warning-buy_city_mission"]')?.textContent).toContain('Buying Pylos');
    expect(host.querySelector('[data-testid="order-warning-infinite_project_queue"]')?.textContent).toContain('project stalls queue');

    // PendingOrderList rows show concise tags rather than repeating the alert card's full sentence verbatim.
    const rowWarnings = [...host.querySelectorAll('[data-testid="order-warning"]')].map((el) => el.textContent?.trim());
    expect(rowWarnings).toEqual([
      'Enemy in capture reach',
      expect.stringContaining('Conflicts with'),
      'Project stalls queued builds',
    ]);
  });

  it('keeps units_can_reach cached across SeatBar re-renders and selection changes', async () => {
    const { client, view } = await makeFixture('Byzantium', 'Sparta');
    const ownCity = view.cities.find((c) => c.owner === 0)!;
    let pos = hexAt(0, view.width);
    let enemyPos = hexAt(1, view.width);
    for (let i = 0; i < view.tiles.length; i++) {
      const h = hexAt(i, view.width);
      if (view.cities.some((c) => distance(c.pos, h) < 4)) continue;
      const adj = neighbors(h).find((n) => tileIndex(n, view.width, view.height) >= 0);
      if (!adj) continue;
      pos = h;
      enemyPos = adj;
      break;
    }
    for (const h of [pos, enemyPos]) {
      const tile = view.tiles[tileIndex(h, view.width, view.height)]!;
      tile.terrain = 'Plains';
      tile.explored = true;
      tile.visible = true;
      tile.owner = null;
    }
    const templateUnit = view.units[0]!;
    const settler: UnitView = {
      ...structuredClone(templateUnit),
      id: 720,
      owner: 0,
      kind: 'Settler',
      pos,
      hp: 100,
      max_moves: 2,
      moves_left: 2,
      military: false,
      ranged: 0,
      range: 0,
      strength: 0,
      fortify: 0,
      occupation_lock: null,
      goto: null,
      path: [],
      automation: null,
      standing_order: null,
    };
    const rival = view.players.find((p) => p.team !== view.team)!;
    const enemy: UnitView = {
      ...structuredClone(templateUnit),
      id: 721,
      owner: rival.id,
      kind: 'Spearman',
      pos: enemyPos,
      hp: 100,
      max_moves: 2,
      moves_left: 2,
      military: true,
      ranged: 0,
      range: 0,
      strength: 10,
      fortify: 0,
      occupation_lock: null,
      goto: null,
      path: [],
      automation: null,
      standing_order: null,
    };
    const rel = view.diplomacy.relations.find(
      (r) => (r.a === view.team && r.b === rival.team) || (r.a === rival.team && r.b === view.team),
    );
    if (rel) rel.state = 'War';
    else view.diplomacy.relations.push({ a: view.team, b: rival.team, state: 'War', effective_turn: view.turn, guarantee_until: 0, version: 0, war_id: 1, declarers: [view.team] });
    view.units = [...view.units, settler, enemy];

    const orders: Order[] = [{ type: 'FoundCity', unit: 720 }];
    const spy = vi.spyOn(Game, 'units_can_reach');
    useGame.setState({ screen: 'game', client, views: [view], humans: [0], seat: 0, ready: [false], orders: [orders], errors: [[]] });
    act(() => root.render(<SeatBar />));
    expect(spy).toHaveBeenCalledTimes(1);

    // Selection changes and re-renders reuse the cached view identity instead of re-sending the view to WASM.
    act(() => {
      useGame.setState({ selection: { kind: 'city', id: ownCity.id } });
      root.render(<SeatBar />);
    });
    act(() => {
      useGame.setState({ selection: { kind: 'unit', id: settler.id } });
      root.render(<SeatBar />);
    });
    expect(spy).toHaveBeenCalledTimes(1);
  });

  it('excludes a governor project pick from mission-hold warnings in CityPanel and MissionCard', async () => {
    const { client, view } = await makeFixture('Byzantium', 'Sparta');
    const city = view.cities.find((c) => c.owner === 0)!;
    const gold: ProductionItem = { kind: 'Project', project: 'Gold' };
    const granary: ProductionItem = { kind: 'Building', building: 'Granary' };
    const library: ProductionItem = { kind: 'Building', building: 'Library' };
    city.detail!.governed = true;
    city.detail!.producing = gold;
    city.detail!.production_queue = [];
    view.missions = [
      {
        player: 0,
        chapter: 2,
        route: 1,
        status: 'active',
        city: city.id,
        next: library,
        deeds: [{ have: 0, need: 1, done: false }],
      } as never,
    ];
    // Player queues Granary behind the governor's Gold project: core keeps governor_pick and drops Gold at turn end.
    const orders: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [gold, granary] }];

    useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [orders], errors: [[]] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    expect(host.querySelector('[data-testid="mission-stop-project"]')).toBeNull();
    expect(host.querySelector('[data-testid="infinite-project-stall"]')).toBeNull();
    expect(host.textContent).not.toContain('Holds up');

    const tree = missionTree('Byzantium')!;
    const text = missionText('Byzantium', 2, 1)!;
    const node = missionNode(view, 0, text, orders);
    act(() => root.render(<MissionCardBody view={view} node={node} tree={tree} mine orders={orders} />));
    expect(host.querySelector('[data-testid="mission-stop-project"]')).toBeNull();
    expect(host.textContent).not.toContain('This mission waits');

    // RunByHand alone ends the governor's Gold project in core (`provinces::take_over`), so an active
    // mission + RunByHand has no project hold warning or Stop project button.
    const runByHandActive: Order[] = [{ type: 'RunByHand', city: city.id }];
    expect(preReadyOrderWarnings(view, runByHandActive, [])).toEqual([]);
    expect(missionCityProjectNotice(view, city.id, runByHandActive, library, false)).toBeNull();
    useGame.setState({ orders: [runByHandActive] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    expect(host.querySelector('[data-testid="mission-stop-project"]')).toBeNull();
    expect(host.textContent).not.toContain('Holds up');
    act(() => root.render(<MissionCardBody view={view} node={missionNode(view, 0, text, runByHandActive)} tree={tree} mine orders={runByHandActive} />));
    expect(host.querySelector('[data-testid="mission-stop-project"]')).toBeNull();
    expect(host.textContent).not.toContain('This mission waits');

    // Beginning a wonder mission (wonder not chosen yet) + RunByHand on a governed city running a
    // governor's Gold project also emits no false warning or Stop project button.
    const wonderText = tree.missions.find((m) => m.wonder !== undefined)!;
    const wonderView = structuredClone(view);
    wonderView.missions = [
      {
        player: 0,
        chapter: wonderText.chapter,
        route: wonderText.route,
        status: 'available',
        cities: [{ city: city.id, deeds: wonderText.deeds.map(() => ({ have: 0, need: 1, done: false })) }],
      } as never,
    ];
    const wonderOrders: Order[] = [
      { type: 'RunByHand', city: city.id },
      { type: 'PursueMission', chapter: wonderText.chapter, route: wonderText.route, city: city.id },
    ];
    expect(preReadyOrderWarnings(wonderView, wonderOrders, [])).toEqual([]);
    expect(missionCityProjectNotice(wonderView, city.id, wonderOrders, undefined, false)).toBeNull();
    useGame.setState({ views: [wonderView], orders: [wonderOrders] });
    act(() => root.render(<CityPanel city={wonderView.cities.find((c) => c.id === city.id)!} view={wonderView} />));
    expect(host.querySelector('[data-testid="mission-stop-project"]')).toBeNull();
    act(() => root.render(<MissionCardBody view={wonderView} node={missionNode(wonderView, 0, wonderText, wonderOrders)} tree={tree} mine orders={wonderOrders} />));
    expect(host.querySelector('[data-testid="mission-stop-project"]')).toBeNull();

    // Contrast: RunByHand + explicit SetProduction of Gold project IS player-ordered and DOES warn.
    const handOrderedGold: Order[] = [
      { type: 'RunByHand', city: city.id },
      { type: 'SetProduction', city: city.id, item: gold },
    ];
    expect(preReadyOrderWarnings(view, handOrderedGold, []).map((w) => w.kind)).toEqual(['mission_infinite_project']);
  });
});
