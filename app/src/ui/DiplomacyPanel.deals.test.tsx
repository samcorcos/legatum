// @vitest-environment happy-dom
// Deals (rules 61) on the leader screen and the deal table: Make a deal, Gold or Gold a turn on
// either side with its forecast, the live answer and What would it take?, Close borders, Give Gold
// to a met empire at Peace, incoming offers that carry Gold, and the Open Borders mark.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { DiplomacyPanel } from './DiplomacyPanel';
import { PeaceTalks } from '../celebrate/PeaceTalks';
import type { PeaceProposal, PlayerView } from '../types';

let container: HTMLDivElement, root: Root, client: FixtureClient;
async function start({ deals = true, proposals = [] as PeaceProposal[], open = false, gold = 120 } = {}) {
  client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  if (deals) setup.deals = true;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  s.diplomacy!.proposals = proposals;
  if (open) (s.diplomacy as unknown as { open_borders: [number, number][] }).open_borders = [[0, 1]];
  for (const p of s.players) p.gold = gold;
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: true, diplomacyTeam: 1 });
  return view;
}
beforeEach(() => {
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
const addTo = (id: 'deal-you-give' | 'deal-they-give', what: '+ Gold' | '+ Gold a turn') =>
  act(() => [...side(id).querySelectorAll<HTMLButtonElement>('.dt-add-btn')].find((b) => b.textContent === what)!.click());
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
  expect(table()!.querySelector('[data-testid=deal-you-give]')).toBeNull();
  expect(table()!.textContent).toContain('Gold trades are off in this game.');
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
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.click());
  expect(side('deal-you-give').textContent).toContain('Nothing yet.');
  addTo('deal-you-give', '+ Gold');
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 50 Gold when they accept.');
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('button[aria-label="10 Gold less"]')!.click());
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 40 Gold when they accept.');
  // Gold sits on one side only: the other side can't add it too.
  expect([...side('deal-they-give').querySelectorAll('.dt-add-btn')].map((b) => b.textContent)).toEqual(['+ Gold a turn']);
  act(() => inTable('Propose deal')!.click());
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
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.click());
  addTo('deal-they-give', '+ Gold');
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('They pay you 50 Gold when they accept.');
  act(() => inTable('Propose deal')!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: -50 }]);
  act(() => useGame.getState().set({ orders: [[]] }));
  act(() => button('Make a deal')!.click());
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.click());
  // A new term starts at what you can spare; going past it is refused in place.
  addTo('deal-you-give', '+ Gold');
  expect(side('deal-you-give').querySelector('input')!.value).toBe('30');
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('button[aria-label="10 Gold more"]')!.click());
  expect(table()!.querySelector('[data-testid=deal-forecast]')!.getAttribute('role')).toBe('alert');
  expect(table()!.textContent).toContain('You have 30 Gold, so offer at most 30.');
  expect(inTable('Propose deal')!.disabled).toBe(true);
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('.dt-remove')!.click());
  expect(table()!.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(inTable('Propose deal')!.disabled).toBe(false);
});

it('Give Gold to a met empire at Peace queues a gift to its leader', async () => {
  const view = await start();
  const leader = view.players.find((p) => p.team === 1)!.id;
  render();
  act(() => container.querySelector<HTMLButtonElement>('[data-testid=give-gold-open]')!.click());
  const gift = container.querySelector('[data-testid=rival-gift]')!;
  expect(gift.textContent).toContain('It arrives next turn, after this turn’s purchases.');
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
  act(() => inTable('Cancel')!.click());
  act(() => button('Close borders')!.click());
  expect(orders()).toEqual([{ type: 'BreakTreaty', with: 1, agreement: 'OpenBorders' }]);
});

it('an incoming offer says its Gold in the headline and the For-you terms', async () => {
  const asks: PeaceProposal = { id: 1, kind: 'OpenBorders', from: 1, to: 0, proposer: 1, created_turn: 1, respond_by: 3, relation_version: 0, gold: -40 };
  let view: PlayerView = await start({ proposals: [asks] });
  act(() => root.render(<DiplomacyPanel />));
  const card = () => container.querySelector('.offer-card')!;
  expect(card().querySelector('.offer-headline')!.textContent).toMatch(/asks 40 Gold for Open Borders$/);
  expect(card().querySelector('.offer-for-you')!.textContent).toContain('You pay 40 Gold.');
  expect(card().querySelector('.offer-for-you')!.textContent).not.toContain('You have');
  expect(button('Accept Open Borders')).toBeTruthy();
  act(() => root.unmount()); root = createRoot(container);
  view = await start({ proposals: [{ ...asks, kind: 'Peace', gold: 40 }] });
  void view;
  act(() => root.render(<DiplomacyPanel />));
  expect(card().querySelector('.offer-headline')!.textContent).toMatch(/offers Peace and 40 Gold$/);
  expect(card().textContent).toContain('You get 40 Gold');
});

it('the live answer: below their price they want more; What would it take? fills it in', async () => {
  const view = await start({ gold: 200 });
  const ai = view.players.find((p) => p.team === 1)!;
  const quotes = stubQuotes((_f, _t, kind, gpt = 0) => kind === 'Alliance'
    ? { acceptable: true, gold: 60 - 8 * gpt, affordable: true }
    : { acceptable: false, gold: 0, affordable: false });
  render();
  act(() => button('Make a deal')!.click());
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.click());
  expect(quotes).toHaveBeenLastCalledWith(0, ai.id, 'Alliance', 0);
  expect(verdict()!.getAttribute('data-verdict')).toBe('no');
  expect(verdict()!.textContent).toBe('The Athenians want more. They accept if you pay 60 Gold.');
  // The primary follows their answer: What would it take? while they want more, Propose once they accept.
  expect(inTable('What would it take?')!.classList.contains('primary')).toBe(true);
  expect(inTable('Propose deal')!.classList.contains('primary')).toBe(false);
  act(() => inTable('What would it take?')!.click());
  expect(side('deal-you-give').querySelector('input')!.value).toBe('60');
  expect(verdict()!.getAttribute('data-verdict')).toBe('yes');
  expect(verdict()!.textContent).toContain('The Athenians would accept these terms now.');
  expect(inTable('Propose deal')!.classList.contains('primary')).toBe(true);
  // Gold a turn on the table is part of the price they quote; a new term starts at what you can spare.
  addTo('deal-you-give', '+ Gold a turn');
  expect(quotes).toHaveBeenLastCalledWith(0, ai.id, 'Alliance', 1);
  act(() => inTable('What would it take?')!.click());
  expect(side('deal-you-give').querySelector('input')!.value).toBe('52');
  act(() => inTable('Propose deal')!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: 52, gold_per_turn: 1 }]);
});

it('a refusal or a lapse says so, surfaces any refusal reason, and leaves the terms alone', async () => {
  await start({ gold: 200 });
  stubQuotes((_f, _t, kind) => kind === 'Alliance'
    ? { acceptable: false, gold: 0, affordable: false, no_answer: true }
    : { acceptable: false, gold: 0, affordable: false, reason: 'You lead the victory race.' });
  render();
  act(() => button('Make a deal')!.click());
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-OpenBorders]')!.click());
  expect(verdict()!.textContent).toBe('The Athenians won’t agree to Open Borders at any price right now. You lead the victory race.');
  expect(inTable('What would it take?')!.disabled).toBe(true);
  expect(inTable('Propose deal')!.classList.contains('primary')).toBe(false);
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.click());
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
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-OpenBorders]')!.click());
  expect(quotes).toHaveBeenLastCalledWith(0, livingAi.id, 'OpenBorders', 0);
});

it('Trade agreement: blocks empty Trade, adds mutually revealed Iron lease, queries suggestTradeGold, and queues order', async () => {
  const baseView = await start({ gold: 200 });
  const ai = baseView.players.find((p) => p.team === 1)!;
  const viewWithSpare: PlayerView = {
    ...baseView,
    diplomacy: {
      ...baseView.diplomacy,
      spare_supply: {
        [baseView.me]: { Iron: 2 },
        [ai.id]: { Iron: 0, Niter: 1 },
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
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Trade]')!.click());

  // Empty Trade is blocked with clear guidance.
  expect(inTable('Propose deal')!.disabled).toBe(true);
  expect(verdict()!.textContent).toContain('Add Gold, Gold a turn, or a strategic resource');

  // Add Iron on our side; Niter (their spare) is available on their side.
  act(() => side('deal-you-give').querySelector<HTMLButtonElement>('[data-testid=deal-add-iron]')!.click());
  expect(suggestTradeGold).toHaveBeenLastCalledWith(0, ai.id, 'Trade', 0, [{ resource: 'Iron', amount: 1 }]);
  expect(table()!.textContent).toContain('You supply 1 Iron for 30 turns. You have 2 spare.');
  expect(side('deal-they-give').querySelector('[data-testid=deal-add-niter]')).toBeTruthy();

  // "What would it take?" fills in their offer of 40 Gold on their side, and Propose queues the Trade.
  act(() => inTable('What would it take?')!.click());
  expect(side('deal-they-give').querySelector('input')!.value).toBe('40');
  expect(inTable('Propose deal')!.disabled).toBe(false);
  act(() => inTable('Propose deal')!.click());
  expect(orders()).toEqual([
    { type: 'ProposeTreaty', to: 1, kind: 'Trade', gold: -40, resources: [{ resource: 'Iron', amount: 1 }] },
  ]);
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
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-OpenBorders]')!.click());
  expect(verdict()!.textContent).toBe('Live price quotes aren’t available for the Athenians in this mode.');
  expect(verdict()!.getAttribute('data-verdict')).toBeNull();
  expect(inTable('What would it take?')!.disabled).toBe(true);
  expect(inTable('Propose deal')!.classList.contains('primary')).toBe(true);
  // Genuine reason-less refusal uses bounded language rather than "whatever the Gold".
  act(() => table()!.querySelector<HTMLButtonElement>('[data-testid=deal-kind-Alliance]')!.click());
  expect(verdict()!.textContent).toBe('The Athenians won’t agree to Alliance at any price right now.');
  expect(verdict()!.getAttribute('data-verdict')).toBe('no');
  expect(inTable('Propose deal')!.classList.contains('primary')).toBe(false);
});
