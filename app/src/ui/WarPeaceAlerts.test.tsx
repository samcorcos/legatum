// @vitest-environment happy-dom
import { act, type ReactNode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { newlyImposable } from '../limitedWars';
import { undoNotice } from '../notice';
import { useGame } from '../store';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import type { Order, PlayerView } from '../types';
import { ImposeAlerts, QueuedWars } from './WarPeaceAlerts';

let root: Root, host: HTMLDivElement, client: FixtureClient, view: PlayerView;
beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  useGame.setState(useGame.getInitialState(), true);
  host = document.body.appendChild(document.createElement('div')); root = createRoot(host);
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  meetAll(client.debugState());
  view = client.view(0);
});
afterEach(() => { act(() => root.unmount()); host.remove(); useGame.setState(useGame.getInitialState(), true); vi.unstubAllGlobals(); });

const play = (node: (v: PlayerView) => ReactNode, over: object = {}) => act(() => {
  useGame.setState({ client, views: [view], humans: [0], seat: 0, orders: [[]], errors: [[]], ready: [false], ...over });
  root.render(node(view));
});
const orders = () => useGame.getState().orders[0];
const button = () => host.querySelector('button');

it('shows a War you declared with its Cancel, which takes its attacks back too, and Undo restores them', () => {
  const team = view.players.find((p) => p.team !== view.team)!.team, theirs = view.players.find((p) => p.team === team)!;
  const mine = view.units.find((u) => u.owner === view.me)!, target = { q: mine.pos.q + 2, r: mine.pos.r }, home = { q: mine.pos.q + 1, r: mine.pos.r };
  view.cities.push({ ...view.cities[0]!, id: 999, name: 'Foreign', owner: theirs.id, pos: target });
  view.diplomacy.actions = [{ order: { type: 'DeclareWar', against: team }, effective_turn: view.turn, blocked_reason: null }] as never;
  vi.spyOn(client, 'validate').mockReturnValue([]);
  const plan: Order[] = [{ type: 'MoveUnit', unit: 1, to: home }, { type: 'DeclareWar', against: team }, { type: 'MoveUnit', unit: mine.id, to: target }, { type: 'RangedAttack', unit: 2, target }];
  play((v) => <QueuedWars view={v} />, { orders: [plan] });
  expect(host.textContent).toMatch(/^War on .+ starts this turnCancel War$/);
  act(() => button()!.click());
  expect(orders()).toEqual([plan[0]]);
  expect(useGame.getState().notice?.text).toMatch(/^War on .+ cancelled, with 2 orders that needed it$/);
  expect(host.textContent).toBe('');
  act(() => undoNotice());
  expect(orders()).toEqual(plan);
});

it('leaves a War on the rival the coalition card names to that card', () => {
  const rivals = [...new Set(view.players.map((p) => p.team))].filter((t) => t !== view.team).slice(0, 2), [leader, other] = rivals;
  view.standings = view.standings.map((s) => ({ ...s, vp: s.team === leader ? 5 : 0, target: 10 }));
  view.diplomacy.actions = rivals.map((against) => ({ order: { type: 'DeclareWar', against }, effective_turn: view.turn, blocked_reason: null })) as never;
  const wars = [leader, other].map((against): Order => ({ type: 'DeclareWar', against: against! }));
  play((v) => <QueuedWars view={v} />, { orders: [wars] });
  expect(host.querySelectorAll('button')).toHaveLength(1);
  act(() => button()!.click());
  expect(orders()).toEqual([wars[0]]);
  expect(host.textContent).toBe('');
  // Playing on after a victory there is no such card.
  play((v) => <QueuedWars view={{ ...v, continued_after_victory: true } as PlayerView} />, { orders: [wars] });
  expect(host.querySelectorAll('button')).toHaveLength(2);
});

it('offers to impose Peace on the turn their last free city falls, and not again', () => {
  const war = (impose: boolean): PlayerView => ({ ...view, diplomacy: { ...view.diplomacy, limited: { wars: [{ enemy: 1, impose, cities: [] }] } } }) as never;
  expect(newlyImposable(war(false), war(true))).toEqual([1]);
  expect(newlyImposable(war(true), war(true))).toEqual([]);
  view = war(true);
  const fell = (teams: number[]) => ({ imposable: [teams] });
  play((v) => <ImposeAlerts view={v} />, fell([1]));
  expect(host.textContent).toContain('no free city left');
  expect(host.textContent).toContain('You can end the War on your terms. They can’t refuse.');
  act(() => button()!.click());
  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'deal', team: 1, kind: 'Peace' });
  // Your terms are on their way: nothing is left to offer.
  act(() => useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: 1, cities: [], impose: true }]] }));
  expect(host.textContent).toBe('');
  play((v) => <ImposeAlerts view={v} />, fell([]));
  expect(host.textContent).toBe('');
});
