// @vitest-environment happy-dom
// Deals (rules 61) on the leader screen and the deal table: Make a deal, Gold or Gold a turn on
// either side with its forecast, the live answer and What would it take?, Close borders, Give Gold
// to a met empire at Peace, incoming offers that carry Gold, and the Open Borders mark.
import { act } from 'react';
import { fireEvent } from '@testing-library/react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll, connectForTrade } from '../test/fixtureEngine';
import { stockRow } from '../test/stockFixture';
import { useGame } from '../store';
import { DiplomacyPanel } from './DiplomacyPanel';
import { canAskDealPrice, parseTermInput, termInputError } from '../negotiation/terms';
import { PeaceTalks } from '../negotiation/PeaceTalks';
import type { PeaceProposal, PlayerView } from '../types';

let container: HTMLDivElement, root: Root, client: FixtureClient;
async function start({ roads = true, deals = true, proposals = [] as PeaceProposal[], open = false, gold = 120 } = {}) {
  client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  if (deals) setup.deals = true;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  if (roads && deals) connectForTrade(s);
  s.diplomacy!.proposals = proposals;
  if (open) (s.diplomacy as unknown as { open_borders: [number, number][] }).open_borders = [[0, 1]];
  for (const p of s.players) p.gold = gold;
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: true, diplomacyTeam: 1 });
  return view;
}
beforeEach(() => {
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const button = (prefix: string) => [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.startsWith(prefix));
const text = () => container.textContent ?? '';
const orders = () => useGame.getState().orders[0];
const render = () => act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
const table = () => document.querySelector<HTMLElement>('[data-testid=deal-table]');
const inTable = (prefix: string) => [...(table()?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent?.startsWith(prefix));
const side = (id: 'deal-you-give' | 'deal-they-give') => table()!.querySelector<HTMLElement>(`[data-testid=${id}]`)!;
const addTo = (id: 'deal-you-give' | 'deal-they-give', what: 'gold' | 'gpt') =>
  act(() => table()!.querySelector<HTMLButtonElement>(`[data-testid=${id}-add-${what}]`)!.click());
/** Puts a treaty in the deal; "Trade" takes any treaty back out, so the deal is only its goods. */
const agree = (kind: string) => act(() => {
  const on = table()!.querySelector<HTMLButtonElement>('.nt-pact[aria-pressed=true]');
  if (kind === 'Trade') on?.click();
  else if (on?.dataset.testid !== `deal-kind-${kind}`) table()!.querySelector<HTMLButtonElement>(`[data-testid=deal-kind-${kind}]`)!.click();
});
const propose = () => table()?.querySelector<HTMLButtonElement>('[data-testid=deal-propose]');
const verdict = () => table()!.querySelector('[data-testid=deal-verdict]');
function stubQuotes(impl: (from: number, to: number, kind: string, gpt?: number) => unknown) {
  const suggestDealGold = vi.fn(impl);
  const prev = useGame.getState().client!;
  useGame.setState({ client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestDealGold }) });
  return suggestDealGold;
}

it('without deals: no Gold in deals, no Open Borders, no Give Gold to another empire', async () => {
  const view = await start({ deals: false });
  expect(view.diplomacy.deals).toBeFalsy();
  render();
  expect(container.querySelector('[data-testid=rival-gift]')).toBeNull();
  expect(container.querySelector('[data-testid=give-gold-open]')).toBeNull();
  act(() => button('Make a deal')!.click());
  expect(table()!.querySelector('[data-testid=deal-kind-OpenBorders]')).toBeNull();
  expect(table()!.querySelector('.nt-stock, [data-testid=deal-term]')).toBeNull();
  expect(table()!.textContent).toContain('Gold trades are off in this game.');
});

it('shows why trade is unavailable without a road while allowing a bare Alliance', async () => {
  const v = await start({ roads: false });
  const rival = v.players.find((p) => p.team === 1)!.id;
  v.diplomacy.gpt_deals = [{ from: v.me, to: rival, gold_per_turn: 3, turns_left: 7 }];
  render();
  expect(container.querySelector('[data-testid=active-gpt-deal]')?.textContent).toContain('You agreed to send 3 Gold a turn (7 turns left).');
  expect(container.querySelector('[data-testid=trade-road-missing]')?.textContent).toMatch(/^No known road for a new deal\./);
  act(() => button('Make a deal')!.click());
  // Without a road there is no deal of goods alone: the treaty can't be taken out.
  agree('Trade');
  expect(table()!.querySelector('.nt-pact[aria-pressed=true]')).toBeTruthy();
  expect(table()!.textContent).toContain('road');
  expect(table()!.querySelector('[data-testid=deal-they-give-add-food]')).toBeNull();
  expect(propose()!.disabled).toBe(false);
});

it('quotes Food in either direction and queues only the selected shipment', async () => {
  const v = await start();
  const ai = v.players.find((p) => p.team === 1)!;
  const quote = vi.spyOn(client, 'suggestTradeGold').mockReturnValue({ acceptable: true, gold: 0, affordable: true });
  render();
  act(() => button('Make a deal')!.click());
  agree('Trade');
  const addFood = (who: string) => act(() => table()!.querySelector<HTMLButtonElement>(`[data-testid=deal-${who}-give-add-food]`)!.click());
  addFood('you');
  expect(quote).toHaveBeenLastCalledWith(v.me, ai.id, 'Trade', 0, [], 1);
  expect(table()!.textContent).toContain('You supply 1 Food a turn for 30 turns.');
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('.nt-term .nt-remove')!.click());
  addFood('they');
  expect(quote).toHaveBeenLastCalledWith(v.me, ai.id, 'Trade', 0, [], -1);
  expect(table()!.textContent).toContain('You get 1 Food a turn for 30 turns.');
  act(() => propose()!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', kind: 'Trade', to: 1, food_per_turn: -1 }]);
});

it('the leader screen: their prices, then Make a deal, Give Gold and Declare War last', async () => {
  await start();
  render();
  expect(container.querySelector('[data-testid=leader-agree]')!.textContent).toContain('What Athens would agree to now');
  const labels = [...container.querySelectorAll<HTMLButtonElement>('.leader-actions button')].map((b) => b.textContent ?? '');
  expect(labels[0]).toBe('Make a deal');
  expect(container.querySelector('[data-testid=make-deal]')!.className).toContain('primary');
  expect(labels.findIndex((l) => l === 'Give Gold')).toBeGreaterThan(0);
  expect(labels.findIndex((l) => l.startsWith('Declare War'))).toBe(labels.length - 1);
  // Give Gold opens in place, so the screen keeps one primary.
  expect(container.querySelector('[data-testid=rival-gift]')).toBeNull();
});

it('the deal table: Gold you give, its forecast and stepper, then Propose deal queues it', async () => {
  await start();
  render();
  act(() => button('Make a deal')!.click());
  expect(table()).toBeTruthy();
  agree('Alliance');
  expect(side('deal-you-give').textContent).toContain('You defend them');
  addTo('deal-you-give', 'gold');
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 50 Gold when they accept.');
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('button[aria-label="10 Gold less"]')!.click());
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 40 Gold when they accept.');
  // Gold sits on one side only: the other side can't add it too.
  expect([...side('deal-they-give').querySelectorAll('button.nt-stock')].map((b) => b.getAttribute('aria-label'))).toEqual(['Add Gold a turn (30 turns)', 'Add Food a turn (30 turns)']);
  act(() => propose()!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 40 }]);
  expect(table()).toBeNull();
  // The leader screen shows the queued offer with its own Cancel.
  const queued = container.querySelector('[data-testid=leader-agree] [data-status=queued]')!;
  expect(queued.textContent).toContain('Offer queued');
  act(() => queued.querySelector<HTMLButtonElement>('button')!.click());
  expect(orders()).toEqual([]);
});

it('asking for Gold queues a negative amount, and paying more than you have is refused in place', async () => {
  await start({ gold: 30 });
  render();
  act(() => button('Make a deal')!.click());
  agree('Alliance');
  addTo('deal-they-give', 'gold');
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('They pay you 50 Gold when they accept.');
  act(() => propose()!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: -50 }]);
  act(() => useGame.getState().set({ orders: [[]] }));
  act(() => button('Make a deal')!.click());
  agree('Alliance');
  // A new term starts at what you can spare; going past it is refused in place.
  addTo('deal-you-give', 'gold');
  expect(side('deal-you-give').querySelector('input')!.value).toBe('30');
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('button[aria-label="10 Gold more"]')!.click());
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.getAttribute('role')).toBe('alert');
  expect(table()!.textContent).toContain('You have 30 Gold, so offer at most 30.');
  expect(propose()!.disabled).toBe(true);
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('.nt-term .nt-remove')!.click());
  expect(table()!.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(propose()!.disabled).toBe(false);
});

it('Give Gold to a met empire at Peace queues a gift to its leader', async () => {
  const view = await start();
  const leader = view.players.find((p) => p.team === 1)!.id;
  render();
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=give-gold-open]')!.click());
  const gift = container.querySelector('[data-testid=rival-gift]')!;
  expect(gift.textContent).toContain('It arrives next turn, after this turn’s purchases and fighting.');
  expect(gift.querySelector('.gold-stepper')).toBeTruthy();
  act(() => (gift.querySelector('[data-testid=give-gold]') as HTMLButtonElement).click());
  expect(orders()).toEqual([{ type: 'GiveGold', to: leader, amount: 50 }]);
  expect(gift.querySelector('[data-testid=gift-queued]')?.textContent).toContain('Gift: you give 50 Gold');
  expect(document.activeElement).toBe(gift.querySelector('[data-testid=gift-queued] button'));
});

it('Open Borders: the mark beside the treaty state, the passage line and Close borders', async () => {
  const view = await start({ open: true });
  expect(view.diplomacy.open_borders).toEqual([[0, 1]]);
  render();
  expect(container.querySelector('.empire-relation.open-borders')?.textContent).toBe('Open Borders');
  expect(text()).toContain('borders open both ways');
  expect(container.querySelector('.empire-relation.open-borders [role=img]')!.getAttribute('aria-label')).toBe('Open Borders emblem');
  act(() => button('Make a deal')!.click());
  expect(table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-OpenBorders]')!.disabled).toBe(true);
  act(() => table()!.querySelector<HTMLButtonElement>('.nt-close')!.click());
  act(() => button('Close borders')!.click());
  expect(orders()).toEqual([{ type: 'BreakTreaty', with: 1, agreement: 'OpenBorders' }]);
});

it('an incoming offer says its Gold in its row and on the answering table', async () => {
  const asks: PeaceProposal = { id: 1, kind: 'OpenBorders', from: 1, to: 0, proposer: 1, created_turn: 1, respond_by: 3, relation_version: 0, gold: -40 };
  let view: PlayerView = await start({ proposals: [asks] });
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
  const row = () => container.querySelector('.answer-row')!, card = () => container.querySelector('[data-testid=answer-table]')!;
  expect(row().querySelector('h4')!.textContent).toMatch(/asks 40 Gold for Open Borders$/);
  act(() => button('Answer')!.click());
  expect(card().querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('40');
  expect(card().textContent).not.toContain('You have');
  expect(card().querySelector('[data-testid=answer-accept]')).toBeTruthy();
  act(() => root.unmount()); root = createRoot(container);
  view = await start({ proposals: [{ ...asks, kind: 'Peace', gold: 40 }] });
  void view;
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
  expect(row().querySelector('h4')!.textContent).toMatch(/offers Peace and 40 Gold$/);
  act(() => button('Answer')!.click());
  // Already at Peace, you have no Peace to offer: their terms are only read.
  expect(card().querySelector('[data-testid=deal-they-give] .nt-amount')!.textContent).toBe('40');
});

it('the live answer: below their price they want more; What would it take? fills it in', async () => {
  const view = await start({ gold: 200 });
  const ai = view.players.find((p) => p.team === 1)!;
  const quotes = stubQuotes((_f, _t, kind, gpt = 0) => kind === 'Alliance'
    ? { acceptable: true, gold: 60 - 8 * gpt, affordable: true }
    : { acceptable: false, gold: 0, affordable: false });
  render();
  act(() => button('Make a deal')!.click());
  agree('Alliance');
  expect(quotes).toHaveBeenLastCalledWith(0, ai.id, 'Alliance', 0);
  expect(verdict()!.getAttribute('data-verdict')).toBe('no');
  expect(verdict()!.textContent).toBe('The Athenians want more. They would sign for 60 Gold.');
  // The primary follows their answer: What would it take? while they want more, Propose once they accept.
  expect(inTable('What would it take?')!.classList.contains('primary')).toBe(true);
  expect(propose()!.classList.contains('primary')).toBe(false);
  act(() => inTable('What would it take?')!.click());
  expect(side('deal-you-give').querySelector('input')!.value).toBe('60');
  expect(verdict()!.getAttribute('data-verdict')).toBe('yes');
  expect(verdict()!.textContent).toContain('The Athenians would accept these terms now.');
  expect(propose()!.classList.contains('primary')).toBe(true);
  // Gold a turn on the table is part of the price they quote; a new term starts at what you can spare.
  addTo('deal-you-give', 'gpt');
  expect(quotes).toHaveBeenLastCalledWith(0, ai.id, 'Alliance', 1);
  act(() => inTable('What would it take?')!.click());
  expect(side('deal-you-give').querySelector('input')!.value).toBe('52');
  act(() => propose()!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 52, gold_per_turn: 1 }]);
});

it('a refusal or a lapse says so, surfaces any refusal reason, and leaves the terms alone', async () => {
  await start({ gold: 200 });
  stubQuotes((_f, _t, kind) => kind === 'Alliance'
    ? { acceptable: false, gold: 0, affordable: false, no_answer: true }
    : { acceptable: false, gold: 0, affordable: false, reason: 'You lead the victory race.' });
  render();
  act(() => button('Make a deal')!.click());
  agree('OpenBorders');
  expect(verdict()!.textContent).toBe('The Athenians won’t agree to Open Borders at any price right now. You lead the victory race.');
  expect(inTable('What would it take?')).toBeUndefined();
  expect(propose()!.classList.contains('primary')).toBe(false);
  agree('Alliance');
  expect(verdict()!.textContent).toBe('The Athenians won’t answer any Alliance offer this turn.');
});

it('prices ask the living AI seat on a 2-AI team when the first seat is eliminated', async () => {
  const baseView = await start({ gold: 200 });
  const deadAi = { ...baseView.players.find((p) => p.team === 1)!, id: 1, alive: false, is_human: false };
  const livingAi = { ...deadAi, id: 2, name: 'Cyrus', alive: true, is_human: false };
  const teamView: PlayerView = { ...baseView, players: [...baseView.players.filter((p) => p.team !== 1), deadAi, livingAi] };
  const quotes = stubQuotes(() => ({ acceptable: true, gold: 40, affordable: true }));
  useGame.setState({ views: [teamView] });
  render();
  act(() => button('Make a deal')!.click());
  agree('OpenBorders');
  expect(quotes).toHaveBeenLastCalledWith(0, livingAi.id, 'OpenBorders', 0);
});

it('Trade agreement: blocks empty Trade, adds mutually revealed Iron, queries suggestTradeGold, and queues order', async () => {
  const baseView = await start({ gold: 200 });
  const ai = baseView.players.find((p) => p.team === 1)!;
  const viewWithSpare: PlayerView = {
    ...baseView,
    stockpiles: [stockRow('Iron', 25)],
    diplomacy: {
      ...baseView.diplomacy,
      spare_supply: {
        [baseView.me]: { Iron: 25 },
        [ai.id]: { Iron: 0, Niter: 4 },
      },
    },
  };
  const suggestTradeGold = vi.fn(() => ({ acceptable: true, gold: -40, affordable: true }));
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }),
    views: [viewWithSpare],
  });
  render();
  act(() => button('Make a deal')!.click());
  agree('Trade');

  // Empty Trade is blocked with clear guidance.
  expect(propose()!.disabled).toBe(true);
  expect(verdict()!.textContent).toContain('Add Gold, Food or a strategic resource');

  // Add Iron on our side; Niter (their spare) is available on their side.
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-add-iron]')!.click());
  expect(suggestTradeGold).toHaveBeenLastCalledWith(0, ai.id, 'Trade', 0, [{ resource: 'Iron', amount: 10 }]);
  expect(table()!.textContent).toContain('You give 10 Iron when they accept. You have 25 free.');
  expect(table()!.querySelector('[data-testid=deal-add-niter]')).toBeTruthy();

  // "What would it take?" fills in their offer of 40 Gold on their side, and Propose queues the Trade.
  act(() => inTable('What would it take?')!.click());
  expect(side('deal-they-give').querySelector('input')!.value).toBe('40');
  expect(propose()!.disabled).toBe(false);
  act(() => propose()!.click());
  expect(orders()).toEqual([
    { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -40, resources: [{ resource: 'Iron', amount: 10 }] },
  ]);
});

it('when only the treaty is refused, the one filled button drops it and leaves the goods', async () => {
  const v = await start({ gold: 200 });
  stubQuotes(() => ({ acceptable: false, gold: 0, affordable: false }));
  vi.spyOn(useGame.getState().client as typeof client, 'suggestTradeGold').mockImplementation((_f, _t, kind) => ({ acceptable: kind === 'Trade', gold: 0, affordable: true }));
  render();
  act(() => button('Make a deal')!.click());
  agree('OpenBorders');
  // The treaty alone: dropping it would leave nothing to trade.
  expect(table()!.querySelector('[data-testid=deal-drop]')).toBeNull();
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-you-give-add-food]')!.click());
  const drop = table()!.querySelector<HTMLButtonElement>('[data-testid=deal-drop]')!;
  expect(drop.textContent).toBe('Drop Open Borders');
  expect([...table()!.querySelectorAll('.nt-act.primary')]).toEqual([drop]);
  expect(verdict()!.textContent).toContain('They would still trade without it.');
  act(() => drop.click());
  expect(table()!.querySelector('.nt-sign')).toBeNull();
  expect(verdict()!.getAttribute('data-verdict')).toBe('yes');
  act(() => propose()!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', kind: 'Trade', to: v.players.find((p) => p.team === 1)!.team, food_per_turn: 1 }]);
});

it('a click moves a good from what you could add into the deal and back, and the keyboard goes with it', async () => {
  await start({ gold: 200 });
  render();
  act(() => button('Make a deal')!.click());
  agree('Trade');
  const add = () => side('deal-you-give').querySelector<HTMLButtonElement>('[data-testid=deal-you-give-add-gold]');
  add()!.focus();
  act(() => add()!.click());
  expect(add()).toBeNull();
  expect(document.activeElement).toBe(side('deal-you-give').querySelector('.nt-term input'));
  const off = side('deal-you-give').querySelector<HTMLButtonElement>('.nt-term .nt-remove')!;
  off.focus();
  act(() => off.click());
  expect(side('deal-you-give').querySelector('.nt-term')).toBeNull();
  expect(document.activeElement).toBe(add());
});

it('unsupported quoting shows unavailable pricing rather than a refusal, and reason-less refusals stay bounded', async () => {
  await start({ gold: 200 });
  stubQuotes((_f, _t, kind) => kind === 'OpenBorders'
    ? { acceptable: false, gold: 0, affordable: false, unavailable: true }
    : { acceptable: false, gold: 0, affordable: false });
  render();
  // Leader screen cell treats unavailable quoting as no_quotes (clickable), not refused.
  const openCell = container.querySelector('[data-testid=leader-agree] [data-status=no_quotes]');
  expect(openCell?.textContent).toContain('No price');
  act(() => button('Make a deal')!.click());
  agree('OpenBorders');
  expect(verdict()!.textContent).toBe('Live price quotes aren’t available for the Athenians in this mode.');
  expect(verdict()!.getAttribute('data-verdict')).toBeNull();
  expect(inTable('What would it take?')).toBeUndefined();
  expect(propose()!.classList.contains('primary')).toBe(true);
  // Genuine reason-less refusal uses bounded language rather than "whatever the Gold".
  agree('Alliance');
  expect(verdict()!.textContent).toBe('The Athenians won’t agree to Alliance at any price right now.');
  expect(verdict()!.getAttribute('data-verdict')).toBe('no');
  expect(propose()!.classList.contains('primary')).toBe(false);
});

it('DealTable Term input blocks submitting without blurring on empty or invalid text instead of sending a stale prior number', async () => {
  expect(parseTermInput('', 999)).toEqual({ status: 'invalid', text: '', reason: 'empty' });
  expect(parseTermInput('0', 999)).toEqual({ status: 'invalid', text: '0', reason: 'too-low' });
  expect(parseTermInput('1000', 999)).toEqual({ status: 'invalid', text: '1000', reason: 'too-high' });
  expect(parseTermInput('12.5', 999)).toEqual({ status: 'invalid', text: '12.5', reason: 'not-integer' });
  expect(parseTermInput('42', 999)).toEqual({ status: 'synced', value: 42 });
  expect(termInputError('You give: Gold', 999, parseTermInput('', 999))).toContain('1 to 999');

  await start({ gold: 200 });
  stubQuotes(() => ({ acceptable: true, gold: 50, affordable: true }));
  render();
  act(() => button('Make a deal')!.click());
  agree('Alliance');
  addTo('deal-you-give', 'gold');
  const input = side('deal-you-give').querySelector('input')!;
  expect(input.value).toBe('50');

  // Before clearing: forecast describes the 50 Gold offer and verdict says they would accept.
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 50 Gold when they accept.');
  expect(verdict()!.getAttribute('data-verdict')).toBe('yes');
  expect(verdict()!.textContent).toContain('The Athenians would accept these terms now.');

  // Clear input without blurring: Propose deal is immediately disabled, stale forecast and verdict disappear,
  // and the Gold price repair action stays available.
  act(() => { fireEvent.change(input, { target: { value: '' } }); });
  expect(input.value).toBe('');
  expect(propose()!.disabled).toBe(true);
  expect(inTable('What would it take?')!.disabled).toBe(false);
  expect(table()!.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(verdict()).toBeNull();
  expect(table()!.querySelector('[data-testid=deal-term-error]')!.textContent).toContain('1 to 999');
  act(() => propose()!.click());
  expect(orders()).toEqual([]);

  // Blurring an invalid input does not silently snap it back to stale 50 or restore stale messages.
  act(() => { fireEvent.blur(input); });
  expect(input.value).toBe('');
  expect(propose()!.disabled).toBe(true);
  expect(table()!.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(verdict()).toBeNull();

  // Typing 0 or an out-of-range value also blocks submit without sending stale 50.
  act(() => { fireEvent.change(input, { target: { value: '0' } }); });
  expect(propose()!.disabled).toBe(true);
  expect(table()!.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(verdict()).toBeNull();
  act(() => { fireEvent.change(input, { target: { value: '1500' } }); });
  expect(propose()!.disabled).toBe(true);

  // Clicking "What would it take?" resyncs Gold even when their price equals the prior 50, restoring forecast and verdict.
  act(() => inTable('What would it take?')!.click());
  expect(input.value).toBe('50');
  expect(table()!.querySelector('[data-testid=deal-term-error]')).toBeNull();
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 50 Gold when they accept.');
  expect(verdict()!.getAttribute('data-verdict')).toBe('yes');
  expect(verdict()!.textContent).toContain('The Athenians would accept these terms now.');
  expect(propose()!.disabled).toBe(false);

  // Typing a valid amount and submitting without blurring sends the new amount.
  act(() => { fireEvent.change(input, { target: { value: '35' } }); });
  expect(propose()!.disabled).toBe(false);
  act(() => propose()!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 35 }]);
});

it('caps resource inputs and error ranges at MAX_DEAL_RESOURCE (999) on both sides when each has 1,000 free', async () => {
  const baseView = await start({ gold: 200 });
  const ai = baseView.players.find((p) => p.team === 1)!;
  const viewWith1000: PlayerView = {
    ...baseView,
    stockpiles: [stockRow('Iron', 1000)],
    diplomacy: {
      ...baseView.diplomacy,
      spare_supply: {
        [baseView.me]: { Iron: 1000 },
        [ai.id]: { Iron: 0, Niter: 1000 },
      },
    },
  };
  const suggestTradeGold = vi.fn(() => ({ acceptable: true, gold: 0, affordable: true }));
  const prev = useGame.getState().client!;
  useGame.setState({
    client: Object.assign(Object.create(Object.getPrototypeOf(prev)), prev, { suggestTradeGold }),
    views: [viewWith1000],
  });
  render();
  act(() => button('Make a deal')!.click());
  agree('Trade');

  // Our side: 1,000 Iron free, 999 on the table: entering 1000 is refused with the range 1 to 999, and never quietly sends 999.
  expect(table()!.querySelector('[data-testid=deal-add-iron]')!.textContent).toContain('up to 999');
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-add-iron]')!.click());
  const ourIronInput = side('deal-you-give').querySelector('input')!;
  expect(ourIronInput.max).toBe('999');
  // Buttons and arrow keys move by ten; any whole number from 1 can be typed.
  expect(ourIronInput.value).toBe('10');
  expect(ourIronInput.validity.stepMismatch).toBe(false);
  act(() => { fireEvent.keyDown(ourIronInput, { key: 'ArrowUp' }); });
  expect(ourIronInput.value).toBe('20');
  act(() => { fireEvent.change(ourIronInput, { target: { value: '13' } }); });
  expect(ourIronInput.validity.stepMismatch).toBe(false);
  act(() => { fireEvent.change(ourIronInput, { target: { value: '999' } }); });
  expect(propose()!.disabled).toBe(false);
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toContain('You give 999 Iron when they accept. You have 1000 free.');

  act(() => { fireEvent.change(ourIronInput, { target: { value: '1000' } }); });
  expect(ourIronInput.value).toBe('1000');
  expect(propose()!.disabled).toBe(true);
  expect(table()!.querySelector('[data-testid=deal-term-error]')!.textContent).toBe('Enter a whole number from 1 to 999 for You give: Iron, or remove it.');
  expect(table()!.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(verdict()).toBeNull();
  act(() => propose()!.click());
  expect(orders()).toEqual([]);

  // Correct back to 999 -> valid again.
  act(() => { fireEvent.change(ourIronInput, { target: { value: '999' } }); });
  expect(propose()!.disabled).toBe(false);

  // Their side: 1,000 Niter free -> capped at 999 as well.
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-add-niter]')!.click());
  const theirNiterInput = side('deal-they-give').querySelector('input')!;
  expect(theirNiterInput.max).toBe('999');
  act(() => { fireEvent.change(theirNiterInput, { target: { value: '999' } }); });
  expect(propose()!.disabled).toBe(false);

  act(() => { fireEvent.change(theirNiterInput, { target: { value: '1000' } }); });
  expect(propose()!.disabled).toBe(true);
  expect(table()!.querySelector('[data-testid=deal-term-error]')!.textContent).toContain('1 to 999');
  expect(side('deal-they-give').querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(verdict()).toBeNull();

  act(() => { fireEvent.change(theirNiterInput, { target: { value: '999' } }); });
  expect(propose()!.disabled).toBe(false);
  act(() => propose()!.click());
  expect(orders()).toEqual([
    { type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 999 }, { resource: 'Niter', amount: -999 }] },
  ]);
});

it('aligns DealTable canAsk with blocked forecast checks (engineBlocked, gptForecast error, invalid non-Gold term)', async () => {
  expect(canAskDealPrice({ canAsk: true, engineBlocked: null, gptForecast: null, supplyError: false }, null)).toBe(true);
  expect(canAskDealPrice({ canAsk: true, engineBlocked: 'Blocked', gptForecast: null, supplyError: false }, null)).toBe(false);
  expect(canAskDealPrice({ canAsk: true, engineBlocked: null, gptForecast: { text: '', tone: 'cost', error: 'Too much GPT' }, supplyError: false }, null)).toBe(false);
  expect(canAskDealPrice({ canAsk: true, engineBlocked: null, gptForecast: null, supplyError: true }, null)).toBe(false);
  expect(canAskDealPrice({ canAsk: true, engineBlocked: null, gptForecast: null, supplyError: false }, 'Invalid GPT')).toBe(false);

  await start({ gold: 100 });
  stubQuotes(() => ({ acceptable: true, gold: 40, affordable: true }));
  render();
  act(() => button('Make a deal')!.click());
  agree('Alliance');
  expect(inTable('What would it take?')!.disabled).toBe(false);

  // Typing unaffordable Gold alone still lets "What would it take?" fix the Gold amount.
  addTo('deal-you-give', 'gold');
  const goldInput = side('deal-you-give').querySelector('input')!;
  act(() => { fireEvent.change(goldInput, { target: { value: '200' } }); });
  expect(propose()!.disabled).toBe(true);
  expect(inTable('What would it take?')!.disabled).toBe(false);

  // Adding unaffordable Gold a turn disables "What would it take?" because setting lump Gold cannot fix GPT.
  addTo('deal-you-give', 'gpt');
  const inputs = side('deal-you-give').querySelectorAll('input');
  const gptInput = inputs[1]!;
  act(() => { fireEvent.change(gptInput, { target: { value: '999' } }); });
  expect(inTable('What would it take?')).toBeUndefined();

  // Clearing GPT to invalid text also keeps "What would it take?" disabled.
  act(() => { fireEvent.change(gptInput, { target: { value: '' } }); });
  expect(inTable('What would it take?')).toBeUndefined();

  // Removing the invalid GPT term re-enables "What would it take?", which fixes the Gold amount to 40.
  act(() => side('deal-you-give').querySelectorAll<HTMLButtonElement>('.nt-term .nt-remove')[1]!.click());
  expect(inTable('What would it take?')!.disabled).toBe(false);
  act(() => inTable('What would it take?')!.click());
  expect(goldInput.value).toBe('40');
  expect(propose()!.disabled).toBe(false);
});

it('DiplomacyPanel resets to Empires synchronously on reopen with a selected empire and closes Give Gold on turn advance', async () => {
  const view = await start();
  render();
  // Switch to Quick deals, close, then reopen on empire 1 -> lands on Empires immediately.
  act(() => [...container.querySelectorAll<HTMLButtonElement>('[role=tab]')].find((b) => b.textContent === 'Quick deals')!.click());
  expect(container.querySelector('[data-testid=quick-trade]')).toBeTruthy();
  act(() => useGame.setState({ diplomacyOpen: false }));
  act(() => useGame.setState({ diplomacyOpen: true, diplomacyTeam: 1 }));
  expect(container.querySelector('[data-testid=quick-trade]')).toBeNull();
  expect(container.querySelector('#empire-detail')).toBeTruthy();

  // Opening Give Gold and advancing the turn closes the gift drawer synchronously.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=give-gold-open]')!.click());
  expect(container.querySelector('[data-testid=rival-gift]')).toBeTruthy();
  act(() => useGame.setState({ views: [{ ...view, turn: view.turn + 1 }] }));
  expect(container.querySelector('[data-testid=rival-gift]')).toBeNull();
});
