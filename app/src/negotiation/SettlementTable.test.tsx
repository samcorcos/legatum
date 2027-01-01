// @vitest-environment happy-dom
// Limited wars: imposing Peace, and asking for a city when none is occupied.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { buildQuickTradeRows } from '../quickTrade';
import { describeOrder } from '../orders';
import { acceptLabel, declineLabel } from '../diplomacyTerms';
import { endsTheirOffer, pendingOfferReason, replacesText } from '../offerStatus';
import { offerDecisionLabel } from '../turnFlow';
import { useGame } from '../store';
import type { ClaimView, PeaceProposal, PlayerView, WarFront } from '../types';
import { DiplomacyPanel } from '../ui/DiplomacyPanel';
import { PeaceTalks } from './PeaceTalks';

let container: HTMLDivElement, root: Root, view: PlayerView;
const tired = { total: 40, turns: 40, units: 0, cities: 0 };
const city = (id: number, legal: number, holder: number): ClaimView => ({ city: id, name: `City ${id}`, legal, holder, points: 1 });
const war = (front: Partial<WarFront>) => {
  view.diplomacy.relations = [{ a: 0, b: 1, state: 'War', effective_turn: 1, guarantee_until: 0, version: 0, war_id: 1, declarers: [0] }];
  view.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 1, kind: 'Peace' }, effective_turn: 3, blocked_reason: null } as never];
  view.diplomacy.proposals = [];
  view.diplomacy.limited = { target: 1200, memory: 20, gold_percent: 0, conquests: [], wars: [{ enemy: 1, mine: tired, theirs: tired, joiners: [], enemy_joiners: [], cities: [], ...front }] };
};
beforeEach(async () => {
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  meetAll(client.debugState());
  view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const tid = (id: string) => container.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!;
const open = () => { useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } }); act(() => root.render(<PeaceTalks />)); };
/** Presses the side of a city's switch that is not on. */
const move = (id: number) => act(() => container.querySelector<HTMLButtonElement>(`[data-testid="settle-${id}"] [aria-pressed=false]`)!.click());
const choose = (id: number, keep: boolean) => act(() => tid(`settle-${id}-${keep ? 'yes' : 'no'}`).click());
const quick = (label: string) => act(() => [...container.querySelectorAll('button')].find((b) => b.textContent === label)!.click());

it('imposes Peace on the cities you occupy, whatever the offer slot says', () => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0), city(12, 0, 2), city(13, 2, 2)] });
  view.diplomacy.actions[0]!.blocked_reason = 'You already have an open offer with them';
  open();
  expect(container.textContent).toContain('They can’t refuse');
  // Yours return without a switch, and a free city of theirs can't be taken.
  expect(tid('settle-12').textContent).toContain('Returns to you');
  expect(tid('settle-12').querySelector('button')).toBeNull();
  expect(tid('settle-13')).toBeNull();
  expect(tid('settle-count').textContent).toBe('2 to choose, 1 returns to you');
  choose(10, true);
  expect(tid('settle-count').textContent).toBe('1 to choose, 1 kept, 1 returns to you');
  choose(11, false);
  expect(tid('settlement-propose').textContent).toBe('Impose Peace');
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10], impose: true }]);
});

it('gives a long list back at once', () => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0), city(12, 2, 0)] });
  open();
  expect(tid('settle-count').textContent).toBe('3 to choose');
  quick('Keep all');
  expect(tid('settle-count').textContent).toBe('3 kept, 0 go back');
  quick('Give all back');
  move(11);
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [11], impose: true }]);
});

it('sends no imposed Peace before every city has an answer', () => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0)] });
  open();
  expect(container.querySelectorAll('.pt-keep [aria-pressed=true]')).toHaveLength(0);
  expect(tid('settlement-propose').disabled).toBe(true);
  expect(container.textContent).toContain('Choose Keep or Give back for City 10 and City 11.');
  choose(10, false);
  expect(tid('settlement-propose').disabled).toBe(true);
  expect(container.textContent).toContain('Choose Keep or Give back for City 11.');
  choose(11, false);
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [], impose: true }]);
  // Opened again, the queued terms are all there.
  open();
  expect(tid('settle-count').textContent).toBe('0 kept, 2 go back');
  expect(tid('settlement-propose').disabled).toBe(false);
});

it('a city occupied while the table is open waits for an answer too', () => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0)] });
  open();
  quick('Give all back');
  expect(tid('settlement-propose').disabled).toBe(false);
  const wars = view.diplomacy.limited!.wars!.map((w) => ({ ...w, cities: [...w.cities!, city(12, 2, 0)] }));
  act(() => useGame.setState({ views: [{ ...view, diplomacy: { ...view.diplomacy, limited: { ...view.diplomacy.limited!, wars } } }] }));
  expect(tid('settle-count').textContent).toBe('1 to choose, 2 go back');
  expect(tid('settlement-propose').disabled).toBe(true);
});

it('the button that answers for every city keeps the focus', () => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0)] });
  open();
  const all = [...container.querySelectorAll('button')].find((b) => b.textContent === 'Give all back')!;
  all.focus();
  act(() => all.click());
  expect(all.getAttribute('aria-disabled')).toBe('true');
  expect(all.disabled).toBe(false);
  expect(document.activeElement).toBe(all);
});

it('opened from a city, that one is kept and the others wait for an answer', () => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0)] });
  useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace', ask: 10 } });
  act(() => root.render(<PeaceTalks />));
  expect(tid('settle-count').textContent).toBe('1 to choose, 1 kept');
  choose(11, false);
  expect(tid('settlement-propose').disabled).toBe(false);
});

it('tells the beaten side, whose own offer stays an ordinary one', () => {
  war({ imposed_on: true, cities: [city(12, 0, 2)] });
  open();
  expect(tid('settle-impose').textContent).toMatch(/may impose Peace this turn\. Retake one city to stop it\.$/);
  expect(tid('settlement-propose').textContent).toBe('Offer Peace');
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [12] }]);
});

it('asks for a city though none is occupied', () => {
  view.diplomacy.deals = true;
  war({ cities: [city(13, 2, 2)] });
  open();
  // Off the table for an ordinary Peace, the city is a button of its own.
  act(() => tid('settle-13').click());
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [13] }]);
});

it('has no such button with nothing to ask for', () => {
  view.diplomacy.deals = true;
  war({});
  open();
  expect(tid('deal-ask-city')).toBeNull();
  expect(container.querySelector('[data-testid^=settle-]')).toBeNull();
});

// From the rival's page to the queued order, whatever closes the ordinary offer.
const empirePage = () => act(() => {
  useGame.setState({ views: [view], diplomacyOpen: true, diplomacyTeam: 1 });
  root.render(<><DiplomacyPanel /><PeaceTalks /></>);
});
const onScreen = (id: string) => document.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!;
const outstanding = 'An offer is already outstanding.';
const sent = { id: 9, from: 0, to: 1, proposer: 0, kind: 'Peace', created_turn: 1, respond_by: 4, relation_version: 0 } as PeaceProposal;
it.each([
  ['over your own open offer', outstanding, [sent], 0],
  // Player 1 is your teammate.
  ['for the cities a teammate holds', outstanding, [sent], 1],
] as const)('imposes Peace %s', (_, blocked, proposals, holder) => {
  war({ impose: true, cities: [city(10, 2, holder), city(11, 2, holder)] });
  view.diplomacy.actions[0]!.blocked_reason = blocked;
  view.diplomacy.proposals = [...proposals];
  empirePage();
  expect(onScreen('make-deal').disabled).toBe(false);
  expect(onScreen('make-deal-why')).toBeNull();
  expect(document.body.textContent).not.toMatch(/Not now:[^.]*Peace/);
  act(() => onScreen('make-deal').click());
  act(() => [...document.querySelectorAll('button')].find((b) => b.textContent === 'Keep all')!.click());
  act(() => onScreen('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10, 11], impose: true }]);
});

it('queued terms are named by what they do, never as something they would agree to', () => {
  war({ impose: true, cities: [city(10, 2, 0)] });
  for (const [impose, name] of [[true, 'Impose Peace'], [false, 'Demand cities']] as const) {
    useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: 1, cities: [10], impose }]] });
    empirePage();
    expect(onScreen('settlement-queued').textContent).toContain(name);
    expect(document.body.textContent).not.toContain('Offer queued');
    act(() => onScreen('settlement-queued').querySelector('button')!.click());
    expect(useGame.getState().orders[0]).toEqual([]);
    expect(onScreen('settlement-queued')).toBeNull();
  }
});

it('Quick deals: queued terms say what they are', () => {
  war({ impose: true, cities: [city(10, 2, 0)] });
  const row = (cities: number[], impose: boolean) => buildQuickTradeRows(useGame.getState().views![0]!, [{ type: 'ProposeSettlement', to: 1, cities, impose }], null, 'sell', 'Peace').find((r) => r.team === 1);
  expect(row([10], true)).toMatchObject({ status: 'queued', reason: 'Impose Peace' });
  expect(row([10], false)).toMatchObject({ status: 'queued', reason: 'Send demands' });
  expect(row([], false)).toMatchObject({ status: 'queued', reason: null });
});

it('the title, button and forecast follow the terms', () => {
  war({ impose: true, last_cities: [2], cities: [city(10, 2, 0), city(11, 2, 0)] });
  view.players = view.players.filter((p) => p.team !== 1 || p.id === 2);
  useGame.setState({ views: [view] });
  open();
  quick('Keep all');
  const send = () => tid('settlement-propose').textContent!;
  expect(send()).toMatch(/^Annex /);
  expect(container.textContent!.split(send()).length).toBeGreaterThan(2);
  expect(tid('settle-fallen').textContent).toMatch(/ out of the game\.$/);
  move(11);
  expect(send()).toBe('Impose Peace');
  expect(tid('settle-fallen')).toBeNull();
});

it('a refused demand for their last city still sends, and a title names it', () => {
  war({ last_cities: [2], cities: [city(10, 2, 0)] });
  view.players = view.players.filter((p) => p.team !== 1 || p.id === 2);
  useGame.setState({ views: [view], client: Object.assign(useGame.getState().client!, { settlementAnswer: () => false }) });
  open();
  move(10);
  expect(container.querySelector('h1')!.textContent).toMatch(/^Demand .+ surrender$/);
  expect(tid('settle-fallen').textContent).toMatch(/ out of the game\.$/);
  expect(tid('settlement-propose').textContent).toMatch(/^Demand .+ surrender$/);
});

// Quick deals: the same table, whatever closes the ordinary offer.
it.each([[outstanding, []], ['You already have an open offer with them', [sent]]] as const)('Quick deals imposes Peace though "%s"', (blocked, proposals) => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0)] });
  view.diplomacy.actions[0]!.blocked_reason = blocked;
  view.diplomacy.proposals = [...proposals];
  dealsPage();
  const cell = [...document.querySelectorAll<HTMLElement>('button[data-testid="trade-cell"]')].find((b) => b.textContent!.includes('Impose Peace'))!;
  act(() => cell.click());
  quick('Keep all');
  act(() => onScreen('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10, 11], impose: true }]);
});
it('Quick deals keeps an ordinary blocked Peace blocked', () => {
  war({ cities: [city(10, 2, 0)] });
  view.diplomacy.actions[0]!.blocked_reason = outstanding;
  dealsPage();
  expect(document.querySelector('button[data-testid="trade-cell"]')).toBeNull();
});

const dealsPage = () => act(() => {
  view.diplomacy.deals = true;
  useGame.setState({ views: [view], diplomacyOpen: true, diplomacyTeam: 1, diplomacyTab: 'trade' });
  root.render(<><DiplomacyPanel /><PeaceTalks /></>);
});
const theirs = (): PeaceProposal => ({ ...sent, from: 1, to: 0, proposer: 2, settlement: { cities: [20], claims: [{ city: 20, legal: 0, holder: 2 }] } });
it('names demands as demands wherever an offer is named', () => {
  war({ cities: [city(20, 0, 2), city(10, 2, 0)] });
  const p = theirs();
  view.diplomacy.proposals = [p];
  const says = [
    describeOrder({ type: 'RespondToProposal', proposal: 9, accept: true }, view), describeOrder({ type: 'RespondToProposal', proposal: 9, accept: false }, view),
    acceptLabel(p, view), declineLabel(p, view), endsTheirOffer(view, 1)!, offerDecisionLabel(view, p),
    replacesText(view, [{ type: 'RespondToProposal', proposal: 9, accept: false }], { type: 'ProposeTreaty', to: 1, kind: 'Peace' })!,
  ];
  for (const text of says) { expect(text).toMatch(/demand/); expect(text).not.toMatch(/Peace offer|offers? Peace/); }
  const ours: PeaceProposal = { ...sent, settlement: { cities: [10], claims: [{ city: 10, legal: 2, holder: 0 }] } };
  view.diplomacy.proposals = [ours];
  expect(pendingOfferReason(view, 1)).toContain('answer to your demands, due');
  expect(describeOrder({ type: 'WithdrawProposal', proposal: 9 }, view)).toMatch(/^Withdraw your demands/);
});
