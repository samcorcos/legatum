// @vitest-environment happy-dom
// Limited wars (Beta): imposing Peace, and asking for a city when none is occupied, on the desktop table and the phone page.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { DealPage } from '../mobile/pages/race/DealPage';
import { buildQuickTradeRows } from '../quickTrade';
import { describeOrder } from '../orders';
import { acceptLabel, declineLabel } from '../diplomacyTerms';
import { endsTheirOffer, pendingOfferReason, replacesText } from '../offerStatus';
import { decisionRows } from '../mobile/sheets/turnRows';
import { offerDecisionLabel } from '../turnFlow';
import { useGame } from '../store';
import type { ClaimView, PeaceProposal, PlayerView, WarFront } from '../types';
import { DiplomacyPanel } from '../ui/DiplomacyPanel';
import { PeaceTalksLayer, RaceLayer } from '../mobile/pages/race/RaceLayer';
import { RacePage } from '../mobile/pages/race/RacePage';
import { PeaceTalks } from './PeaceTalks';

let container: HTMLDivElement, root: Root, view: PlayerView;
const tired = { total: 40, turns: 40, units: 0, cities: 0 };
const city = (id: number, legal: number, holder: number): ClaimView => ({ city: id, name: `City ${id}`, legal, holder, points: 1, kept: legal !== holder });
const war = (front: Partial<WarFront>) => {
  view.diplomacy.relations = [{ a: 0, b: 1, state: 'War', effective_turn: 1, guarantee_until: 0, version: 0, war_id: 1, declarers: [0] }];
  view.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 1, kind: 'Peace' }, effective_turn: 3, blocked_reason: null } as never];
  view.diplomacy.proposals = [];
  view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0, conquests: [], wars: [{ enemy: 1, mine: tired, theirs: tired, joiners: [], enemy_joiners: [], cities: [], ...front }] };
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
const desktop = () => { useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } }); act(() => root.render(<PeaceTalks />)); };
const phone = () => act(() => root.render(<DealPage view={view} team={1} kind="Peace" onClose={() => {}} />));
const shells = [['desktop', desktop], ['phone', phone]] as const;
/** Gives an occupied city back: a click on its tile on the desktop, its second choice on the phone. */
const giveBack = (id: number) => { const el = tid(`settle-${id}`); act(() => (el.tagName === 'BUTTON' ? el : el.querySelectorAll('button')[1]!).click()); };
const keep = (id: number) => { const el = tid(`settle-${id}`); act(() => (el.tagName === 'BUTTON' ? el : el.querySelector('button')!).click()); };
/** Asks for a city nobody occupies: a click on its tile on the desktop, "Take it" in the phone's list. */
const demand = (id: number) => act(() => { const el = tid(`settle-${id}`); (el.tagName === 'BUTTON' ? el : el.querySelector('button')!).click(); });

it.each(shells)('%s: imposes Peace on the cities you occupy, whatever the offer slot says', (shell, open) => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0), city(12, 0, 2), city(13, 2, 2)] });
  view.diplomacy.actions[0]!.blocked_reason = 'You already have an open offer with them';
  open();
  expect(container.textContent).toMatch(/They can’t refuse|You can impose Peace: they can’t refuse\./);
  if (shell === 'phone') {
    expect(container.textContent).toContain('You get back City 12.');
    expect(tid('settle-12')).toBeNull();
  } else {
    expect(tid('settle-12').tagName).toBe('DIV');
    expect(tid('settle-12').closest('.nt-tray')!.getAttribute('aria-label')).toBe('Comes home');
  }
  expect(tid('settle-more')).toBeNull();
  expect(tid('deal-verdict')).toBeNull();
  giveBack(11);
  expect(tid('settlement-propose').textContent).toBe('Impose Peace');
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10], impose: true }]);
});

it.each(shells)('%s: gives a long list back at once', (_, open) => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0), city(12, 2, 0)] });
  open();
  act(() => (tid('settle-all') ?? [...container.querySelectorAll('button')].find((b) => b.textContent!.startsWith('Return every city'))!).click());
  keep(11);
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [11], impose: true }]);
});

it.each(shells)('%s: tells the beaten side, whose own offer stays an ordinary one', (_, open) => {
  war({ imposed_on: true, cities: [city(12, 0, 2)] });
  open();
  expect(tid('settle-impose').textContent).toMatch(/may impose Peace this turn\. Retake one city to stop it\.$/);
  expect(tid('settlement-propose').textContent).toBe('Offer Peace');
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [12] }]);
});

it.each(shells)('%s: asks for a city though none is occupied', (shell, open) => {
  view.diplomacy.deals = true;
  war({ cities: [city(13, 2, 2)] });
  open();
  if (shell === 'phone') act(() => tid('deal-ask-city').click());
  demand(13);
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [13] }]);
});

it.each(shells)('%s: has no such button with nothing to ask for', (_, open) => {
  view.diplomacy.deals = true;
  war({});
  open();
  expect(tid('deal-ask-city')).toBeNull();
  expect(container.querySelector('[data-testid^=settle-]')).toBeNull();
});

it('phone: answers a plain Peace offer with a demand for a city', () => {
  view.diplomacy.deals = true;
  war({ cities: [city(13, 2, 2)] });
  const offer = { id: 9, from: 1, to: 0, proposer: 1, kind: 'Peace', consents: [1], gold: 0, gpt: 0, expires_turn: 5 } as unknown as PeaceProposal;
  view.diplomacy.proposals = [offer];
  act(() => root.render(<DealPage view={view} team={1} kind="Peace" offer={offer} onClose={() => {}} />));
  act(() => tid('deal-ask-city').click());
  expect(tid('settlement-propose').disabled).toBe(true);
  act(() => tid('settle-13').querySelector('button')!.click());
  expect(tid('settlement-propose').textContent).toBe('Send demands');
  act(() => tid('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [13] }]);
});

// From the rival's page to the queued order, whatever closes the ordinary offer.
const empirePage = (shell: string) => act(() => {
  useGame.setState({ views: [view], diplomacyOpen: true, diplomacyTeam: 1, vpExpanded: true });
  root.render(shell === 'desktop' ? <><DiplomacyPanel /><PeaceTalks /></> : <><RaceLayer view={view} /><PeaceTalksLayer view={view} storyHolds={false} /></>);
});
const onScreen = (id: string) => document.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`)!;
const deadline = 'Peace comes at the end of this turn: it’s too late for an offer';
const sent = { id: 9, from: 0, to: 1, proposer: 0, kind: 'Peace', created_turn: 1, respond_by: 4, relation_version: 0 } as PeaceProposal;
it.each((['desktop', 'phone'] as const).flatMap((shell) => [
  [shell, 'on the War’s last turn', deadline, [], 0], [shell, 'over your own open offer', 'An offer is already outstanding.', [sent], 0],
  // Player 1 is your teammate.
  [shell, 'for the cities a teammate holds', deadline, [], 1],
] as const))('%s: imposes Peace %s', (shell, _, blocked, proposals, holder) => {
  war({ impose: true, cities: [city(10, 2, holder), city(11, 2, holder)] });
  view.diplomacy.actions[0]!.blocked_reason = blocked;
  view.diplomacy.proposals = [...proposals];
  empirePage(shell);
  expect(onScreen('make-deal').disabled).toBe(false);
  expect(onScreen('make-deal-why')).toBeNull();
  expect(document.body.textContent).not.toMatch(/Not now:[^.]*Peace/);
  act(() => onScreen('make-deal').click());
  act(() => onScreen('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10, 11], impose: true }]);
});

it('phone: the empire page shows the queued terms, with Cancel', () => {
  war({ impose: true, cities: [city(10, 2, 0)] });
  useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: 1, cities: [10], impose: true }]] });
  empirePage('phone');
  expect(onScreen('empire-queued-offer').textContent).toContain('Impose Peace on');
  act(() => onScreen('empire-queued-offer').querySelector('button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('desktop: queued terms are named by what they do, never as something they would agree to', () => {
  war({ impose: true, cities: [city(10, 2, 0)] });
  for (const [impose, name] of [[true, 'Impose Peace'], [false, 'Demand cities']] as const) {
    useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: 1, cities: [10], impose }]] });
    empirePage('desktop');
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

it.each(shells)('%s: the title, button and forecast follow the terms', (_, open) => {
  war({ impose: true, last_cities: [2], cities: [city(10, 2, 0), city(11, 2, 0)] });
  view.players = view.players.filter((p) => p.team !== 1 || p.id === 2);
  useGame.setState({ views: [view] });
  open();
  const send = () => tid('settlement-propose').textContent!;
  expect(send()).toMatch(/^Annex /);
  expect(container.textContent!.split(send()).length).toBeGreaterThan(2);
  expect(tid('settle-fallen').textContent).toMatch(/ out of the game\.$/);
  giveBack(11);
  expect(send()).toBe('Impose Peace');
  expect(tid('settle-fallen')).toBeNull();
});

it('desktop: a refused demand for their last city still sends, and a title names it', () => {
  war({ last_cities: [2], cities: [city(10, 2, 0)] });
  view.players = view.players.filter((p) => p.team !== 1 || p.id === 2);
  useGame.setState({ views: [view], client: Object.assign(useGame.getState().client!, { settlementAnswer: () => false }) });
  desktop();
  expect(container.querySelector('h1')!.textContent).toMatch(/^Demand .+ surrender$/);
  expect(tid('settle-fallen').textContent).toMatch(/ out of the game\.$/);
  expect(tid('settlement-propose').textContent).toMatch(/^Demand .+ surrender$/);
});

// Quick deals, on both shells: the same table, whatever closes the ordinary offer.
it.each((['desktop', 'phone'] as const).flatMap((shell) => [[shell, deadline, []], [shell, 'You already have an open offer with them', [sent]]] as const))('%s: Quick deals imposes Peace though "%s"', (shell, blocked, proposals) => {
  war({ impose: true, cities: [city(10, 2, 0), city(11, 2, 0)] });
  view.diplomacy.actions[0]!.blocked_reason = blocked;
  view.diplomacy.proposals = [...proposals];
  dealsPage(shell);
  const cell = shell === 'desktop' ? [...document.querySelectorAll<HTMLElement>('button[data-testid="trade-cell"]')].find((b) => b.textContent!.includes('Impose Peace'))! : onScreen('deal-row-Peace-1');
  expect(cell.textContent).toContain('Impose Peace');
  act(() => cell.click());
  act(() => onScreen('settlement-propose').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10, 11], impose: true }]);
});
it.each(['desktop', 'phone'])('%s: Quick deals keeps an ordinary blocked Peace blocked', (shell) => {
  war({ cities: [city(10, 2, 0)] });
  view.diplomacy.actions[0]!.blocked_reason = deadline;
  dealsPage(shell);
  expect(document.querySelector('button[data-testid="trade-cell"]')).toBeNull();
  expect(onScreen('deal-row-Peace-1')).toBeNull();
});

const dealsPage = (shell: string) => act(() => {
  view.diplomacy.deals = true;
  useGame.setState({ views: [view], diplomacyOpen: shell === 'desktop', diplomacyTeam: 1, diplomacyTab: 'trade', vpExpanded: true });
  root.render(shell === 'desktop' ? <><DiplomacyPanel /><PeaceTalks /></> : <><RacePage view={view} tab="deals" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} /><RaceLayer view={view} /></>);
});
it('phone: Deals names queued terms as the rival page does, with Cancel', () => {
  war({ impose: true, last_cities: [2], cities: [city(10, 2, 0)] });
  view.players = view.players.filter((p) => p.team !== 1 || p.id === 2);
  for (const [cities, impose, name] of [[[10], true, 'Annex '], [[], true, 'Impose Peace on '], [[10], false, ' surrender']] as const) {
    useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: 1, cities: [...cities], impose }]] });
    dealsPage('phone');
    const line = onScreen('deals-queued');
    expect(line.textContent).toContain(name);
    expect(line.textContent).not.toContain('offer');
    expect(line.textContent!.includes('unless they have a free city')).toBe(impose);
    act(() => line.querySelector('button')!.click());
    expect(useGame.getState().orders[0]).toEqual([]);
  }
});
const theirs = (): PeaceProposal => ({ ...sent, from: 1, to: 0, proposer: 2, settlement: { cities: [20], claims: [{ city: 20, legal: 0, holder: 2 }] } });
it('phone: Deals shows your counter to their demands once, and Cancel brings the demands back', () => {
  war({ cities: [city(20, 0, 2)] });
  view.diplomacy.proposals = [theirs()];
  useGame.setState({ orders: [[{ type: 'ProposeSettlement', to: 1, cities: [] }]] });
  dealsPage('phone');
  expect(onScreen('deals-offer')).toBeNull();
  expect(onScreen('deals-queued')).toBeNull();
  expect(onScreen('deals-countered').textContent).toContain('Peace counter-offer to ');
  act(() => onScreen('deals-countered').querySelector('button')!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(onScreen('deals-countered')).toBeNull();
  expect(onScreen('deals-offer').textContent).toMatch(/demands? cities/);
});

it('names demands as demands wherever an offer is named', () => {
  war({ cities: [city(20, 0, 2), city(10, 2, 0)] });
  const p = theirs();
  view.diplomacy.proposals = [p];
  const says = [
    describeOrder({ type: 'RespondToProposal', proposal: 9, accept: true }, view), describeOrder({ type: 'RespondToProposal', proposal: 9, accept: false }, view),
    acceptLabel(p, view), declineLabel(p, view), endsTheirOffer(view, 1)!, offerDecisionLabel(view, p),
    replacesText(view, [{ type: 'RespondToProposal', proposal: 9, accept: false }], { type: 'ProposeTreaty', to: 1, kind: 'Peace' })!,
    ...decisionRows(view, [{ kind: 'diplomacy', id: 9, team: 1, label: '' }], []).map((r) => `${r.subject} ${r.rest}`),
  ];
  for (const text of says) { expect(text).toMatch(/demand/); expect(text).not.toMatch(/Peace offer|offers? Peace/); }
  const ours: PeaceProposal = { ...sent, settlement: { cities: [10], claims: [{ city: 10, legal: 2, holder: 0 }] } };
  view.diplomacy.proposals = [ours];
  expect(pendingOfferReason(view, 1)).toContain('answer to your demands, due');
  expect(describeOrder({ type: 'WithdrawProposal', proposal: 9 }, view)).toMatch(/^Withdraw your demands/);
});
