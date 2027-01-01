// @vitest-environment happy-dom
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { fromOffset } from '../hex';
import { useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient, idxOf, keepAliveCity, refreshVision } from '../test/fixtureEngine';
import { turnFlowFixture } from '../test/turnFlowFixture';
import { nextDecision, pendingDecisions, queueOrder } from '../turnFlow';
import { confirmEndTurn, requestReady } from '../turnReady';
import type { Order, OrderError, PlayerView } from '../types';
import { advisorSuggestion } from '../ui/advisorModel';
import { DecisionNotice } from '../ui/DecisionNotice';
import { SeatBar } from '../ui/SeatBar';
import { beginMission } from './actions';
import { beginIn, stopIn, withoutMission } from './plan';
import { missionNode } from './model';
import { missionText } from './catalog';
import { SidebarMissions } from './SidebarMissions';
import { useMissionsUi } from './state';

const road = { chapter: 1, route: 1 }, defence = { chapter: 1, route: 2 };
const choice = (v: PlayerView, orders: Order[] = [], errors: OrderError[] = []) =>
  pendingDecisions(v, orders, errors).find((d) => d.kind === 'mission');

// The Inca can take the road mission in a distant town or defend their capital.
// Athens, the other human seat, can only send a ship from its coastal city.
function position() {
  const s = turnFlowFixture();
  s.world_age = 2;
  s.players[0].faction = s.setup.players[0].faction = 'Inca';
  s.players[1].faction = s.setup.players[1].faction = 'Athens';
  const home = s.cities.find((c) => c.owner === 0)!.id;
  const town = keepAliveCity(s, 0, fromOffset(10, 4));
  town.originalCapital = false;
  refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  const view = client.view(0), other = client.view(1);
  useGame.setState({ screen: 'game', client, views: [view, other], humans: [0, 1], seat: 0,
    ready: [false, false], orders: [[], []], errors: [[], []] });
  return { client, view, other, home, town: town.id };
}

afterEach(() => {
  cleanup();
  useGame.setState(useGame.getInitialState(), true);
  useMissionsUi.setState(useMissionsUi.getInitialState(), true);
});

it('asks after units and before production, and asks again on undo', () => {
  const { client, view, home } = position();
  const list = pendingDecisions(view, []);
  const kinds = queueOrder(list, view).map((d) => d.kind);
  expect(kinds).toContain('unit');
  expect(kinds.lastIndexOf('unit')).toBeLessThan(kinds.indexOf('mission'));
  expect(kinds.indexOf('mission')).toBeLessThan(kinds.indexOf('city'));
  expect(nextDecision(list.filter((d) => d.kind === 'mission' || d.kind === 'city'), null, view)?.kind).toBe('mission');
  const orders = beginIn([], view, defence, home);
  expect(client.validate(0, orders)).toEqual([]);
  expect(choice(view, orders)).toBeUndefined();
  expect(choice(view, withoutMission(orders, view, defence))).toMatchObject({ slot: road });
  expect(choice({ ...view, continued_after_victory: true })).toBeUndefined();
});

it('the advisor points at the turn button and leaves the route to the player', () => {
  const view = { ...position().view, units: [] };
  const tip = advisorSuggestion({ view, orders: [], selection: null, plan: [], humans: 1, touch: false, turnLabel: 'Choose a mission' },
    ['welcome', 'report', 'howToWin', 'garrisonLock', 'promotion', 'rivers'], []);
  expect(tip).toMatchObject({ id: 'answer:mission:', why: 'Choose a mission for the Classical Age',
    steps: [{ target: { kind: 'control', name: 'turn' } }] });
});

it('offers the other route after a refusal and never demands an impossible start', () => {
  const { client, view, home, town } = position();
  // Both cities are wrong for the routes below. Use the actual indexed engine errors.
  const refused: Order[] = [{ type: 'PursueMission', ...road, city: home }];
  expect(choice(view, refused, client.validate(0, refused))).toMatchObject({ slot: defence });
  refused.push({ type: 'PursueMission', ...defence, city: town });
  const errors = client.validate(0, refused);
  expect(errors).toHaveLength(2);
  expect(choice(view, refused, errors)).toBeUndefined();
  expect(choice(view)).toMatchObject({ slot: road });
});

it('waits for a free slot and a fitting city, even when a stop is only planned', () => {
  const { client, home, town } = position();
  const s = client.debugState();
  // Chapter 2 opens one Age late. Its mountain wonder needs the distant town by the hills.
  s.world_age = 4;
  s.terrain[idxOf(s, fromOffset(11, 4))] = 'Hills';
  const spare = keepAliveCity(s, 0, fromOffset(14, 4));
  spare.originalCapital = false;
  s.terrain[idxOf(s, fromOffset(15, 4))] = 'Hills';
  refreshVision(s);
  const starts: Order[] = [{ type: 'PursueMission', ...road, city: town }, { type: 'PursueMission', ...defence, city: home }];
  expect(client.validate(0, starts)).toEqual([]);
  client.endTurn({ 0: starts, 1: [] });
  const full = client.view(0);
  expect(full.mission_choice).toBe(2);
  expect(choice(full)).toBeUndefined();
  expect(choice(full, stopIn([], full, defence))).toMatchObject({ slot: { chapter: 2, route: 2 } });
  // When the spare town cannot host, only releasing the town doing the road makes room.
  client.debugState().cities.find((c) => c.id === spare.id)!.resistance = 1;
  const v = client.view(0);
  expect(choice(v, stopIn([], v, defence))).toBeUndefined();
  expect(choice(v, stopIn([], v, road))).toMatchObject({ slot: { chapter: 2, route: 2 } });
});

it('a later stop survives saving and reloading without asking for a replacement', () => {
  const { client, view, home } = position();
  client.endTurn({ 0: beginIn([], view, defence, home), 1: [] });
  const v = client.view(0);
  const stop = stopIn([], v, defence);
  expect(stop).toContainEqual({ type: 'PursueMission', ...defence, city: null });
  expect(client.validate(0, stop)).toEqual([]);
  client.endTurn({ 0: stop, 1: [] });
  const loaded = new FixtureClient();
  loaded.load(client.save());
  expect(loaded.view(0).mission_choice).toBeUndefined();
  expect(loaded.view(1).mission_choice).toBe(1);
});

it('End turn opens the mission ahead of outstanding units and cannot skip it', () => {
  const { view, home } = position();
  render(<SeatBar />);
  expect(screen.queryByRole('button', { name: /Ready anyway/ })).toBeNull();
  act(() => requestReady(0));
  expect(screen.queryByRole('button', { name: 'End turn anyway' })).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Choose a mission' }));
  expect(useGame.getState()).toMatchObject({ vpExpanded: true, endTurnConfirmation: null, ready: [false, false] });
  expect(useMissionsUi.getState()).toMatchObject({ tab: 'missions', slot: road });
  act(() => { useGame.setState({ vpExpanded: false }); requestReady(0); confirmEndTurn(); });
  expect(useGame.getState().ready[0]).toBe(false);
  act(() => {
    useGame.setState({ vpExpanded: false, orders: [beginIn([], view, defence, home), []] });
    requestReady(0);
  });
  expect(screen.getByRole('button', { name: 'End turn anyway' })).toBeTruthy();
});

it('checks again after local validation, independently for each seat, and allows taking Ready back', async () => {
  const { view, other, home } = position();
  const game = useGame.getState;
  const wrong: Order[] = [{ type: 'PursueMission', ...road, city: home }];
  // The pending list still thinks the start is valid. Only the last validation refuses it.
  expect(choice(view, wrong)).toBeUndefined();
  useGame.setState({ orders: [wrong, []] });
  await game().toggleReady(0);
  expect(game().errors[0]).toMatchObject([{ index: 0 }]);
  expect(game().ready).toEqual([false, false]);
  useGame.setState({ orders: [beginIn([], view, defence, home), []], errors: [[], []] });
  await game().toggleReady(0);
  expect(game().ready).toEqual([true, false]);
  expect(choice(other)).toMatchObject({ slot: { chapter: 1, route: 2 } });
  await game().toggleReady(1);
  expect(game().ready).toEqual([true, false]);
  useGame.setState({ orders: [[], []] });
  await game().toggleReady(0);
  expect(game().ready).toEqual([false, false]);
});

it('a refused start is still asked about in the same words, beside a notice and a red row that agree', () => {
  const { view, home } = position(), game = useGame.getState;
  const text = missionText('Inca', road.chapter, road.route)!, city = view.cities.find((c) => c.id === home)!;
  render(<><SeatBar /><DecisionNotice /><SidebarMissions view={view} /></>);
  act(() => { beginMission(missionNode(view, 0, text, []), { city: home, name: city.name, population: city.population }, 'Inca'); });
  expect(game().errors[0]).toMatchObject([{ index: 0 }]);
  expect(choice(view, game().orders[0], game().errors[0])).toMatchObject({ label: choice(view)!.label, slot: defence });
  const why = `in ${city.name}. ${game().errors[0]![0]!.message}`;
  expect(screen.getByRole('status').textContent).toContain(`Can’t begin “${text.name}” ${why}`);
  expect(screen.getByTestId('side-mission-refused-1-1').textContent).toContain(`Can’t begin ${why}`);
  expect(screen.queryByTestId('side-mission-1-1')).toBeNull();
  act(() => requestReady(0));
  expect(screen.getByRole('dialog').textContent).toContain(choice(view)!.label);
  expect(screen.queryByRole('button', { name: 'End turn anyway' })).toBeNull();
});

it('the review opens when only the last validation refuses the start', async () => {
  const { view, home } = position(), game = useGame.getState;
  render(<SeatBar />);
  useGame.setState({ orders: [[{ type: 'PursueMission', ...road, city: home }], []] });
  await act(() => game().toggleReady(0));
  expect(game().endTurnConfirmation?.orders).toBe(game().orders[0]);
  expect(screen.getByRole('dialog').textContent).toContain(choice(view)!.label);
  fireEvent.click(screen.getByRole('button', { name: 'Choose a mission' }));
  expect(useMissionsUi.getState()).toMatchObject({ tab: 'missions', slot: defence });
});

it('a guest sends Ready only after choosing', async () => {
  const { view, home } = position();
  const sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket { constructor(url: string) { super(url); sockets.push(this); } });
  try {
    const game = useGame.getState;
    useGame.setState({ net: { status: { mode: 'server', has_game: true, turn: view.turn, seats: [], is_local: false },
      mySeat: null, seats: [], conn: 'closed' } });
    game().joinSeat(0, 'Ada');
    const socket = sockets[0];
    socket.open();
    socket.push({ type: 'seat_token', game_id: 'g1', seat: 0, token: 'test' });
    socket.push({ type: 'welcome', game_id: 'g1', seat: 0, orders: [] });
    socket.push({ type: 'view', view });
    await game().toggleReady();
    expect(socket.types()).not.toContain('ready');
    game().editOrders(() => beginIn([], view, defence, home));
    await game().toggleReady();
    expect(socket.sent.at(-1)).toMatchObject({ type: 'ready', ready: true });
  } finally {
    useGame.getState().leaveOnline();
    vi.unstubAllGlobals();
  }
});

it('lets the Mongols end the turn with no provincial city or known Forge, including after a refused target', async () => {
  const s = turnFlowFixture();
  s.world_age = 4;
  const home = s.cities.find((c) => c.owner === 0)!;
  s.players[0].faction = s.setup.players[0].faction = 'Mongols';
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  expect(choice(client.view(0))?.slot.chapter).not.toBe(3);
  // A completed Medieval mission opens the Renaissance pair. Only our capital exists.
  s.players[0].missions = { 3: { city: home.id, city_name: home.name, started: 1, base_population: 1, done: 1, scoring: true, counts: [] } };
  client.load(JSON.stringify(s));
  const view = client.view(0);
  expect(view.mission_choice).toBe(3);
  expect(choice(view)).toBeUndefined();
  useGame.setState({ screen: 'game', client, views: [view, client.view(1)], humans: [0, 1], seat: 0,
    ready: [false, false], orders: [[], []], errors: [[], []] });
  const text = missionText('Mongols', 3, 2)!, target = s.cities.find((c) => c.owner === 1)!.id;
  render(<><DecisionNotice /><SidebarMissions view={view} /></>);
  act(() => { beginMission(missionNode(view, 0, text, []), { city: home.id, name: home.name, population: home.population }, 'Mongols', target); });
  const { orders, errors } = useGame.getState();
  expect(orders[0]).toMatchObject([{ type: 'PursueMission', chapter: 3, route: 2, city: home.id, target }]);
  expect(errors[0]).toHaveLength(1);
  expect(screen.getByRole('status').textContent).toContain(`Can’t begin “${text.name}”`);
  expect(screen.getByTestId('side-mission-refused-3-2').textContent).toContain(errors[0]![0]!.message);
  expect(screen.queryByTestId('side-mission-3-2')).toBeNull();
  expect(choice(view, orders[0], errors[0])).toBeUndefined();
  await act(() => useGame.getState().toggleReady(0));
  expect(useGame.getState().ready[0]).toBe(true);
});
