// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import { victoryView } from '../test/victoryView';
import type { Event, PlayerView } from '../types';
import { FakeSocket } from '../test/fakeSocket';
import { FixtureClient } from '../test/fixtureEngine';
import { coopVsAiSetup } from '../gameSetup';
import { AlarmScreen } from '../celebrate/AlarmScreen';
import { WearyAlerts } from './WearyAlerts';

let root: Root, host: HTMLDivElement;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  useGame.getState().leaveOnline();
  host.remove();
  useGame.setState(useGame.getInitialState(), true);
  vi.unstubAllGlobals();
});

const toll = { total: 52, turns: 36, units: 16, cities: 0 };
const show = (events: Event[], enemies: number[]) => {
  const base = victoryView({ vp: [1, 1, 1] });
  const view = { ...base, diplomacy: { ...base.diplomacy, limited: { target: 3, memory: 20, gold_percent: 26, conquests: [], wars: enemies.map((enemy) => ({ enemy, mine: toll, theirs: toll })) } } } as unknown as PlayerView;
  act(() => { useGame.setState({ seat: 0, views: [view], report: { turn: 1, hash: '', lines: [[]], events: [events] } as never }); root.render(<WearyAlerts />); });
};
const warned = (team: number, enemy: number): Event => ({ type: 'WarWearied', team, enemy, total: 52 });

it('names the War, its cost and causes, and opens Peace talks with that enemy', () => {
  show([warned(0, 2)], [1, 2]);
  const card = host.querySelector('[data-testid="weary-alert"]')!;
  expect(card.querySelectorAll('section')).toHaveLength(1);
  expect(card.textContent).toContain('Your cities make 26% less Gold.');
  expect(card.textContent).toContain('12 turns at War and 4 units lost');
  act(() => card.querySelector('button')!.click());
  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'deal', team: 2, kind: 'Peace' });
});

it('has a card for each War warned about, and none for one that ended the same turn or is not yours', () => {
  show([warned(0, 1), warned(0, 2)], [1, 2]);
  expect(host.querySelectorAll('section')).toHaveLength(2);
  show([warned(0, 1), warned(0, 2)], [2]);
  expect(host.querySelectorAll('section')).toHaveLength(1);
  show([warned(1, 0)], [1]);
  expect(host.querySelector('section')).toBeNull();
});

it('in an online game, a turn brings the warning and the terms imposed on you', async () => {
  const client = new FixtureClient();
  await client.newGame(coopVsAiSetup('42', [{ name: 'Ada', faction: 'India' }]));
  const base = client.view(0), [one, two] = base.players.filter((p) => p.team !== base.team).map((p) => p.team);
  const sockets: FakeSocket[] = [];
  vi.stubGlobal('WebSocket', class extends FakeSocket { constructor(url: string) { super(url); sockets.push(this); } });
  useGame.setState({ net: { status: { mode: 'server', has_game: true, turn: base.turn, seats: [], is_local: false }, mySeat: null, seats: [], conn: 'closed' } });
  act(() => {
    useGame.getState().joinSeat(0, 'Ada');
    const socket = sockets.at(-1)!;
    socket.open();
    socket.push({ type: 'welcome', seat: 0, game_id: 'g1', orders: [] });
    socket.push({ type: 'view', view: base });
    root.render(<><WearyAlerts /><AlarmScreen /></>);
  });
  const next = { ...base, turn: base.turn + 1, diplomacy: { ...base.diplomacy, limited: { target: 3, memory: 20, gold_percent: 26, conquests: [], wars: [{ enemy: two, mine: toll, theirs: toll }] } } } as unknown as PlayerView;
  const events = [warned(base.team, two!),
    { type: 'ProposalAccepted', effective_turn: next.turn, proposal: { id: 5, kind: 'Peace', from: one, to: base.team, proposer: one, created_turn: base.turn, respond_by: next.turn, relation_version: 1, settlement: { cities: [], claims: [], imposed: true } } },
    { type: 'PeaceEstablished', relation: { a: base.team, b: one, state: 'Peace', security: null, effective_turn: next.turn, guarantee_until: next.turn + 10, version: 2, war_id: null, declarers: [] } }] as Event[];
  act(() => {
    sockets.at(-1)!.push({ type: 'turn', turn: next.turn, events, hash: 'h', finished: false, winner: null });
    sockets.at(-1)!.push({ type: 'view', view: next });
  });
  expect(host.querySelector('[data-testid="weary-alert"]')).not.toBeNull();
  await vi.waitFor(() => expect(host.querySelector('[data-testid="alarm-screen"]')?.getAttribute('data-alarm')).toBe('peaceImposed'));
  expect(host.querySelector('.alarm-primary')!.textContent).toContain('Accept the terms');
});
