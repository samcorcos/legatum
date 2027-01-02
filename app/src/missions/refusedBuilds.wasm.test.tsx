// @vitest-environment happy-dom
// #5193: the card forecasts accepted work, but the refused order still occupies its place in the city.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { isDeedBuild } from '../data';
import { fromOffset, within } from '../hex';
import { setProductionQueue, toggleBuy } from '../orders';
import { useGame } from '../store';
import { beginGreatDeed, beginWonder, blankMap, createState, FixtureClient, idxOf, keepAliveCity, makeStandardSetup, meetAll, refreshVision } from '../test/fixtureEngine';
import type { Faction, Order, OrderError, PlayerView, ProductionItem } from '../types';
import { CityPanel } from '../ui/CityPanel';
import { missionTree } from './catalog';
import { MissionsPage } from './MissionsPage';
import { SidebarMissions } from './SidebarMissions';
import { openMissions } from './state';

const musket: ProductionItem = { kind: 'Unit', unit: 'Musketman' }, bank: ProductionItem = { kind: 'Building', building: 'Bank' };

// Zürich's Bank holds the only 10 Niter. Stopping it lets Thun train a Musketman.
function position(faction: Faction = 'Mongols', automatic?: 'wonder' | 'landmark') {
  const setup = makeStandardSetup('171', faction, 'Sparta', 'Ada', 'Rival');
  setup.width = 36; setup.height = 22;
  setup.players = [{ ...setup.players[0], faction, team: 0, is_human: true }];
  for (const other of ['Athens', 'India', 'Rome', 'Sparta', 'Byzantium'] as const) {
    setup.players.push({ name: other, faction: other, team: setup.players.length, is_human: false, difficulty: 'Hard' });
  }
  const s = createState(setup);
  s.turn = 65; s.world_age = 3; s.units = []; s.cities = []; s.nextCityId = 0;
  blankMap(s, 'Grassland'); s.ruin.fill(0); s.owner.fill(-1); s.tileCity.fill(-1); s.wonder = undefined;
  for (const p of s.players.slice(1)) keepAliveCity(s, p.id, fromOffset(6 * p.id, 17));
  const home = keepAliveCity(s, 0, fromOffset(9, 7)), other = keepAliveCity(s, 0, fromOffset(15, 7));
  home.name = 'Zürich'; home.isCapital = true; home.producing = bank;
  other.name = 'Thun'; other.originalCapital = false;
  for (const c of [home, other]) {
    c.population = 6; c.buildings = ['Market'];
    for (const h of within(c.pos, 2)) { const i = idxOf(s, h); s.owner[i] = 0; s.tileCity[i] = c.id; }
  }
  const p = s.players[0];
  p.techs = ['Currency', 'Banking', 'Gunpowder', 'BronzeWorking', 'Engineering', 'Masonry'];
  p.gold = 1200; p.stock = { Niter: 10 }; p.explored.fill(1);
  if (faction === 'Mongols') beginGreatDeed(s, 0, home.id);
  if (faction === 'Byzantium') beginWonder(s, 0, home.id);
  if (automatic) {
    home.producing = null;
    p.stock = { Iron: 200, Coal: 200 };
    if (automatic === 'wonder') beginWonder(s, 0, home.id);
    else beginGreatDeed(s, 0, home.id);
    for (const mission of Object.values(p.missions!)) Object.assign(mission, { auto: true });
  }
  if (faction === 'Russia') {
    // Win the fur trade automatically builds a Market in its city.
    other.buildings = [];
    const mission = { city: other.id, city_name: other.name, started: 60, base_population: 6, active: true, auto: true, counts: [0, 0] };
    p.missions = { 2: mission };
  }
  meetAll(s); refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  const view = client.view(0), zurich = view.cities.find((c) => c.id === home.id)!, thun = view.cities.find((c) => c.id === other.id)!;
  return { client, view, zurich, thun };
}

afterEach(() => {
  cleanup();
  useGame.setState(useGame.getInitialState(), true);
});

const work = () => screen.getByTestId('mission-work').textContent!;
function show(client: FixtureClient, view: PlayerView, orders: Order[], errors: OrderError[], city: number) {
  useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [orders], errors: [errors] });
  const slot = orders.find((o) => o.type === 'PursueMission') ?? view.missions!.find((m) => m.player === 0 && m.status === 'active')!;
  openMissions({ slot });
  render(<><MissionsPage view={view} close={() => {}} closeRef={{ current: null }} ledger={null} />
    <CityPanel city={view.cities.find((c) => c.id === city)!} view={view} /></>);
}

function openCity(name: string, id: number) {
  const button = screen.getByTestId('mission-card').querySelector<HTMLButtonElement>('.ms-foot .primary')!;
  expect(button.textContent).toBe(`Open ${name}`);
  fireEvent.click(button);
  expect(useGame.getState().selection).toEqual({ kind: 'city', id });
}

it.each(['accepted', 'refused', 'station alone', 'cancelled', 'Niter freed again'])('Thun’s queue is %s', (step) => {
  const { client, view, zurich, thun } = position();
  const yam = thun.detail!.options.find((o) => isDeedBuild(o.item))!.item;
  const accepted = setProductionQueue(setProductionQueue([], zurich.id, []), thun.id, [musket, yam]);
  const refused = setProductionQueue(accepted, zurich.id, [bank]);
  const orders = step === 'accepted' ? accepted : step === 'station alone' ? setProductionQueue(refused, thun.id, [yam])
    : step === 'cancelled' ? setProductionQueue(refused, thun.id, [], []) : step === 'Niter freed again' ? setProductionQueue(refused, zurich.id, []) : refused;
  const errors = client.validate(0, orders);
  expect(errors).toEqual(step === 'refused' ? [{ index: 1, message: expect.stringContaining('Needs 10 Niter') }] : []);
  show(client, view, orders, errors, thun.id);
  const training = step === 'accepted' || step === 'Niter freed again';
  expect(screen.getByTestId('mission-work').classList.contains('order-error')).toBe(step === 'refused');
  if (step === 'refused') {
    expect(work()).toBe("Can’t queue the Yam Relay Station in Thun. Musketman can't start: Needs 10 Niter.");
    expect(work()).not.toMatch(/finishes|starts|in its queue/);
    expect(screen.getByTestId('production-refused').textContent).toContain(errors[0].message);
  } else {
    expect(screen.queryByTestId('production-refused')).toBeNull();
    expect(work()).toBe(training ? 'Thun finishes Musketman first. Also in its queue: Yam Relay Station.'
      : step === 'cancelled' ? 'Open Zürich and choose the Yam Relay Station to start building it.' : 'Thun starts the Yam Relay Station when the turn ends.');
    const now = document.querySelector('.cp-now-name')?.textContent;
    if (step === 'cancelled') expect(now).toBeUndefined();
    else expect(now).toContain(training ? 'Musketman' : 'Yam Relay Station');
  }
  const target = step === 'cancelled' ? zurich : thun;
  openCity(target.name, target.id);
  client.endTurn({ 0: orders });
  const after = client.view(0).cities.find((c) => c.id === thun.id)!.detail!;
  expect(after.producing).toEqual(training ? musket : step === 'station alone' ? yam : null);
  expect(after.production_queue ?? []).toEqual(training ? [yam] : []);
});

it('keeps the real time left when a refused queue would replace the Station', () => {
  const { client, thun } = position();
  const yam = thun.detail!.options.find((o) => isDeedBuild(o.item))!.item;
  client.endTurn({ 0: setProductionQueue([], thun.id, [yam]) });
  const view = client.view(0), d = view.cities.find((c) => c.id === thun.id)!.detail!;
  const orders = setProductionQueue([], thun.id, [musket]);
  const errors = client.validate(0, orders);
  expect(errors[0].message).toContain('Needs 10 Niter');
  show(client, view, orders, errors, thun.id);
  expect(d.turns_to_complete).toBeGreaterThan(1);
  expect(work()).toBe(`Thun is building the Yam Relay Station: ${d.turns_to_complete} turns left.`);
  openCity(thun.name, thun.id);
  client.endTurn({ 0: orders });
  expect(client.view(0).cities.find((c) => c.id === thun.id)!.detail!.producing).toEqual(yam);
});

it.each([
  ['India', 'wonder', 'zurich', 'Zürich finishes Marib Dam first, then Workshop for this mission.'],
  ['Sparta', 'wonder', 'zurich', 'Zürich finishes Marib Dam first, then Walls for this mission.'],
  ['India', 'landmark', 'zurich', 'Zürich finishes Imperial Diwan first, then Roadworks for this mission.'],
  ['India', 'landmark', 'thun', 'Zürich works on: Roadworks.'],
] as const)('%s keeps its %s in %s alongside automatic work after a refused switch', (faction, kind, where, forecast) => {
  const game = position(faction, kind), { client, zurich } = game, host = game[where];
  const item = host.detail!.options.find(({ item }) => kind === 'landmark' ? isDeedBuild(item) : item.kind === 'Wonder' && item.building === 'MaribDam')!.item;
  const start = setProductionQueue([], host.id, [item]);
  expect(client.validate(0, start)).toEqual([]);
  client.endTurn({ 0: start });
  const view = client.view(0), orders = setProductionQueue([], host.id, [musket]), errors = client.validate(0, orders);
  expect(view.cities.find((c) => c.id === host.id)!.detail!.producing).toEqual(item);
  expect(view.missions!.find((m) => m.player === 0 && m.status === 'active')!.next).toBeDefined();
  expect(errors).toEqual([{ index: 0, message: expect.stringContaining('Needs 10 Niter') }]);
  show(client, view, [], [], host.id);
  render(<SidebarMissions view={view} />);
  expect(work()).toBe(forecast);
  expect(screen.getByTestId('mission-show').textContent).toBe('Show city');
  act(() => useGame.setState({ orders: [orders], errors: [errors] }));
  expect(work()).toBe(forecast);
  for (const id of ['mission-card', 'mission-todo', 'mission-tree', 'sidebar-missions']) {
    expect(screen.getByTestId(id).textContent).not.toContain('Start the wonder');
  }
  fireEvent.click(screen.getByTestId('mission-show'));
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: zurich.id });
  client.endTurn({ 0: orders });
  expect(client.view(0).cities.find((c) => c.id === host.id)!.detail!.producing).toEqual(item);
});

it('shows a later accepted order after a refusal in the same city', () => {
  const { client, view, thun } = position();
  const yam = thun.detail!.options.find((o) => isDeedBuild(o.item))!.item;
  const orders = [...setProductionQueue([], thun.id, [musket]), ...setProductionQueue([], thun.id, [yam])];
  const errors = client.validate(0, orders);
  expect(errors).toEqual([{ index: 0, message: expect.stringContaining('Needs 10 Niter') }]);
  show(client, view, orders, errors, thun.id);
  expect(work()).toBe('Thun starts the Yam Relay Station when the turn ends.');
  client.endTurn({ 0: orders });
  expect(client.view(0).cities.find((c) => c.id === thun.id)!.detail!.producing).toEqual(yam);
});

it('forecasts the automatic build when a hand-picked build is refused', () => {
  const { client, view, thun } = position('Russia');
  const orders = setProductionQueue([], thun.id, [musket]), errors = client.validate(0, orders);
  expect(errors[0].message).toContain('Needs 20 Niter');
  show(client, view, orders, errors, thun.id);
  expect(work()).toBe('Thun works on: Market.');
  client.endTurn({ 0: orders });
  expect(client.view(0).cities.find((c) => c.id === thun.id)!.detail!.producing).toEqual({ kind: 'Building', building: 'Market' });
});

it.each(['zurich', 'thun'] as const)('keeps a refused purchase in %s visible for cancellation and replacement', (where) => {
  const game = position(), { client, view } = game, city = game[where];
  const yam = city.detail!.options.find((o) => isDeedBuild(o.item))!.item;
  const orders = toggleBuy([], city.id, yam), message = 'Not enough Gold.';
  show(client, view, orders, [], city.id);
  expect(work()).toBe(`You are buying the Yam Relay Station in ${city.name}.`);
  expect(screen.getByTestId('pending-purchase').textContent).toContain('It arrives when the turn ends.');
  act(() => useGame.setState({ errors: [[{ index: 0, message }]] }));
  expect(work()).toContain(city.name);
  expect(work()).toContain(message);
  expect(work()).not.toMatch(/buying|starts|finishes/);
  openCity(city.name, city.id);
  const line = screen.getByTestId('pending-purchase');
  expect(line.classList.contains('production-refused')).toBe(true);
  expect(line.textContent).toContain("Can't buy Yam Relay Station");
  expect(line.textContent).toContain(message);
  expect(line.textContent).not.toContain('arrives');
  expect(document.querySelector('.city-panel')!.textContent!.split(message)).toHaveLength(2);
  fireEvent.click(line.querySelector('button')!);
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(screen.queryByTestId('pending-purchase')).toBeNull();
  expect(work()).toContain('Open Zürich');
  act(() => useGame.setState({ orders: [orders], errors: [[{ index: 0, message }]] }));
  act(() => useGame.getState().editOrders((all) => toggleBuy(all, city.id, { kind: 'Building', building: 'Granary' })));
  expect(screen.getByTestId('pending-purchase').textContent).toContain('Buying Granary');
  expect(work()).toContain('Open Zürich');
});

it.each([false, true])('shows why the last production order cannot build the wonder (automatic work also due: %s)', (automatic) => {
  const { client, view, zurich } = position('Byzantium');
  if (automatic) view.missions!.find((m) => m.player === 0 && m.status === 'active')!.next = { kind: 'Building', building: 'Roadworks' };
  const wonder: ProductionItem = { kind: 'Wonder', building: 'GreatLibrary', tile: zurich.pos };
  const orders = [...setProductionQueue([], zurich.id, [bank]), ...setProductionQueue([], zurich.id, [wonder])];
  show(client, view, orders, [{ index: 1, message: 'Choose a different site.' }], zurich.id);
  expect(work()).toContain('Choose a different site.');
  expect(work()).toContain('Zürich');
  expect(work()).not.toContain('starts');
  openCity(zurich.name, zurich.id);
});

it('keeps Cancel on a mission refused a move and reads a later gift at its original index', () => {
  const { client, view, zurich, thun } = position('Switzerland');
  const { chapter, route, deeds } = missionTree('Switzerland')!.missions.find((m) => m.gift !== undefined && !m.subsidy)!;
  const slot = { chapter, route };
  view.diplomacy.deals = true;
  const progress = deeds.map(() => ({ have: 0, need: 100, done: false }));
  view.missions = [{ player: 0, ...slot, status: 'active', city: zurich.id, deeds: progress, cities: [{ city: thun.id, deeds: progress }] }];
  const orders: Order[] = [{ type: 'PursueMission', ...slot, city: thun.id }, { type: 'GiveGold', amount: 50, to: 1 }];
  show(client, { ...view, world_age: 8 }, orders, [{ index: 0, message: 'Mission refused.' }], thun.id);
  expect(screen.getByTestId('mission-cancel').textContent).toBe('Cancel move');
  expect(screen.getByTestId('gift-queued').textContent).toContain('when you end the turn');
  expect(screen.getByTestId('gift-queued').textContent).not.toContain('Mission refused');
});
