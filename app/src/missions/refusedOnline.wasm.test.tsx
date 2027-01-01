// @vitest-environment happy-dom
// Online the host answers an order a moment after the click (#5240): the mission is under way until then, and a refusal takes it back
// everywhere. An answer about an older list changes nothing.
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { missionRefusal } from '../orders';
import { useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import type { MissionView, OrderError, PlayerView } from '../types';
import { DecisionNotice } from '../ui/DecisionNotice';
import { beginMission } from './actions';
import { missionTree } from './catalog';
import { cityChoices, missionNode, missionsLaid } from './model';
import { SidebarMissions } from './SidebarMissions';

const WHY = 'The reason given', OTHER = 901, sockets: FakeSocket[] = [];
const mission = missionTree('India')!.missions.find((m) => m.wonder === undefined && m.great_deed === undefined && m.gift === undefined && m.treasury === undefined)!;
let view: PlayerView, home: number;
const s = () => useGame.getState(), socket = () => sockets[0]!;
beforeEach(async () => {
  vi.useFakeTimers();
  sessionStorage.setItem('legatum.lan.seat', JSON.stringify({ seat: 0, name: 'Ana', gameId: 'g1', token: 'seat-token', room: '' }));
  sockets.length = 0;
  vi.stubGlobal('WebSocket', class extends FakeSocket { constructor(url: string) { super(url); sockets.push(this); } });
  const engine = new FixtureClient();
  await engine.newGame(await engine.standardSetup('7', 'India', 'Byzantium', 'Ana', 'Ben'));
  const settler = engine.view(0).units.find((u) => u.owner === 0 && u.kind === 'Settler');
  engine.endTurn(settler ? { 0: [{ type: 'FoundCity', unit: settler.id }] } : {});
  const early = engine.view(0), city = early.cities.find((c) => c.owner === 0)!, deeds = mission.deeds.map(() => ({ have: 0, need: 4, done: false }));
  home = city.id;
  view = { ...early, world_age: 8, cities: [...early.cities, { ...city, id: OTHER, name: 'Second' }],
    missions: [{ player: 0, chapter: mission.chapter, route: mission.route, status: 'available', cities: [home, OTHER].map((id) => ({ city: id, deeds })) } as MissionView] };
  useGame.setState({ screen: 'join', client: null, views: null, orders: [[], []], ready: [false, false],
    net: { status: { mode: 'server', has_game: true, turn: view.turn, seats: [], is_local: true }, mySeat: null, seats: [], conn: 'closed' } });
  s().joinSeat(0, 'Ana');
  socket().open();
  socket().push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
  socket().push({ type: 'view', view });
  function Missions() { const v = useGame((x) => x.views?.[0]); return v ? <SidebarMissions view={v} /> : null; }
  render(<><DecisionNotice /><Missions /></>);
});
afterEach(() => { cleanup(); s().leaveOnline(); sessionStorage.clear(); vi.useRealTimers(); vi.unstubAllGlobals(); });

const begin = (city: number) => act(() => { const v = s().views![0]!, node = missionNode(v, 0, mission, s().orders[0]); beginMission(node, cityChoices(v, node, s().orders[0]).find((c) => c.city === city)!, 'India'); });
/** The list last sent, and the host's answer to one. */
const sent = () => socket().sent.filter((m) => m.type === 'orders').at(-1)! as { orders: unknown[]; revision: number };
const answer = (revision: number, errors: OrderError[] = []) => act(() => socket().push({ type: 'validation', revision, errors }));
const refused = [{ index: 0, message: WHY }], notice = () => screen.getByRole('status').textContent!;
const underWay = () => missionsLaid(s().views![0]!, s().orders[0]!).missions![0]!.status === 'active', row = () => screen.queryByTestId(`side-mission-refused-${mission.chapter}-${mission.route}`);

it('a start the host refuses after the click is under way until then, and Undo sends the list without it', () => {
  begin(home);
  expect(underWay()).toBe(true);
  expect(notice()).toContain(`works on “${mission.name}”`);
  answer(sent().revision, refused);
  expect(underWay()).toBe(false);
  expect(row()!.textContent).toContain(WHY);
  expect(notice()).toContain(`Can’t begin “${mission.name}”`);
  // The reason is never sent.
  expect(JSON.stringify(socket().sent)).not.toContain(WHY);
  fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
  expect(s().orders[0]).toEqual([]);
  expect(sent().orders).toEqual([]);
  expect(row()).toBeNull();
});

it('a refusal of an older list leaves the newer order alone, whatever order the answers come in', () => {
  begin(home);
  const old = sent().revision;
  begin(OTHER);
  const now = sent().revision;
  expect(now).not.toBe(old);
  answer(old, refused);
  expect(s().orders[0]!.map(missionRefusal)).toEqual([undefined]);
  expect(underWay()).toBe(true);
  expect(notice()).toContain('Second works on');
  answer(now);
  answer(old, refused);
  expect(underWay()).toBe(true);
  expect(row()).toBeNull();
});

it('the same start given again after Undo waits for its own answer', () => {
  begin(home);
  const old = sent().revision;
  fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
  begin(home);
  answer(old, refused);
  expect(underWay()).toBe(true);
  answer(sent().revision, refused);
  expect(underWay()).toBe(false);
  expect(row()!.textContent).toContain(WHY);
});
