// @vitest-environment happy-dom
// Deals (rules 61) in the diplomacy panel: the Gold field on an empire's offers and its forecast,
// Offer Open Borders and Close borders, Give Gold to a met empire at Peace, incoming offers that
// carry Gold, and the Open Borders mark.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { DealGold, DiplomacyPanel } from './DiplomacyPanel';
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
const render = () => act(() => root.render(<DiplomacyPanel />));

it('without deals: no Gold field, no Open Borders, no Give Gold to another empire', async () => {
  const view = await start({ deals: false });
  expect(view.diplomacy.deals).toBeFalsy();
  render();
  expect(container.querySelector('[data-testid=deal-gold]')).toBeNull();
  expect(button('Offer Open Borders')).toBeUndefined();
  expect(container.querySelector('[data-testid=rival-gift]')).toBeNull();
});

it('an empire at Peace: offers lead under one Gold field whose forecast names the treasury', async () => {
  await start();
  render();
  const field = container.querySelector('[data-testid=deal-gold]')!;
  expect(field).toBeTruthy();
  expect(button('Offer Open Borders')).toBeTruthy();
  expect(button('Close borders')).toBeUndefined();
  // Offers come before Declare War when deals are on.
  const labels = [...container.querySelectorAll('.empire-detail .diplomacy-action > button')].map((b) => b.textContent);
  expect(labels.findIndex((l) => l?.startsWith('Offer Alliance'))).toBeLessThan(labels.findIndex((l) => l?.startsWith('Declare War')));
  act(() => button('You pay')!.click());
  expect(container.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 50 Gold when they accept. You have 120 Gold.');
  act(() => (container.querySelector('[data-testid=deal-gold] button[aria-label="10 Gold less"]') as HTMLButtonElement).click());
  expect(container.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('You pay 40 Gold when they accept. You have 120 Gold.');
  act(() => button('Offer Open Borders')!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: 40 }]);
  // Queued: the button gives way to a "ready" line with its own Cancel, so a second click can't
  // silently take the offer back.
  expect(button('Offer Open Borders')).toBeFalsy();
  expect(container.querySelector('[data-testid=diplomacy-queued]')!.textContent!.trim()).toBe('Open Borders offer: sent when you end the turn. You pay 40 Gold if they accept. Cancel');
  expect(document.activeElement).toBe(container.querySelector('[data-testid=diplomacy-queued] button'));
  expect(container.querySelector('.diplomacy-queued-check')).toBeTruthy();
  // Cancel removes the queued offer whatever Gold it carries.
  act(() => (container.querySelector('[data-testid=diplomacy-queued] button') as HTMLButtonElement).click());
  expect(orders()).toEqual([]);
  // Friendly actions first, then Give Gold, then Declare War last.
  const order = [...container.querySelectorAll('.empire-detail .diplomacy-action > button, [data-testid=rival-gift]')]
    .map((el) => el.getAttribute('data-testid') ?? el.textContent);
  expect(order.indexOf('rival-gift')).toBeGreaterThan(order.findIndex((l) => l?.startsWith('Offer Open Borders')));
  expect(order.findIndex((l) => l?.startsWith('Declare War'))).toBe(order.length - 1);
});

it('asking for Gold queues a negative amount, and paying more than you have is refused in place', async () => {
  await start({ gold: 30 });
  render();
  act(() => button('You ask')!.click());
  expect(container.querySelector('[data-testid=deal-forecast]')!.textContent).toBe('They pay you 50 Gold when they accept.');
  // "You ask" shows the Gold you would get on the offer, as "You pay" shows its cost.
  expect(button('Offer Alliance')!.querySelector('[data-gain-chip]')!.textContent).toContain('+50');
  act(() => button('Offer Alliance')!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance', gold: -50 }]);
  act(() => (container.querySelector('[data-testid=diplomacy-queued] button') as HTMLButtonElement).click());
  act(() => button('You pay')!.click());
  expect(container.querySelector('[data-testid=deal-forecast]')!.getAttribute('role')).toBe('alert');
  expect(text()).toContain('You have 30 Gold, so offer at most 30.');
  expect(button('Offer Alliance')!.disabled).toBe(true);
  act(() => button('No Gold')!.click());
  expect(container.querySelector('[data-testid=deal-forecast]')).toBeNull();
  expect(button('Offer Alliance')!.disabled).toBe(false);
});

it('Give Gold to a met empire at Peace queues a gift to its leader', async () => {
  const view = await start();
  const leader = view.players.find((p) => p.team === 1)!.id;
  render();
  const gift = container.querySelector('[data-testid=rival-gift]')!;
  expect(gift.textContent).toContain('It arrives next turn, after this turn’s purchases.');
  // The same stepper as the offer's Gold field.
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
  // The mark names the treaty; the relation sentence gives only its effect.
  expect(text()).toContain('borders open both ways');
  expect(container.querySelector('.empire-relation.open-borders [role=img]')!.getAttribute('aria-label')).toBe('Open Borders emblem');
  expect(button('Offer Open Borders')).toBeUndefined();
  act(() => button('Close borders')!.click());
  expect(orders()).toEqual([{ type: 'BreakTreaty', with: 1, agreement: 'OpenBorders' }]);
});

it('an incoming offer says its Gold in the headline and the For-you terms', async () => {
  const asks: PeaceProposal = { id: 1, kind: 'OpenBorders', from: 1, to: 0, proposer: 1, created_turn: 1, respond_by: 3, relation_version: 0, gold: -40 };
  let view: PlayerView = await start({ proposals: [asks] });
  render();
  const card = () => container.querySelector('.offer-card')!;
  expect(card().querySelector('.offer-headline')!.textContent).toMatch(/asks 40 Gold for Open Borders$/);
  expect(card().querySelector('.offer-for-you')!.textContent).toContain('You pay 40 Gold.');
  expect(card().querySelector('.offer-for-you')!.textContent).not.toContain('You have');
  expect(button('Accept Open Borders')).toBeTruthy();
  act(() => root.unmount()); root = createRoot(container);
  view = await start({ proposals: [{ ...asks, kind: 'Peace', gold: 40 }] });
  void view;
  render();
  expect(card().querySelector('.offer-headline')!.textContent).toMatch(/offers Peace and 40 Gold$/);
  expect(card().textContent).toContain('You get 40 Gold');
});

it('What would it take? binds its quote to the chosen treaty so Alliance and Open Borders do not cross-apply', async () => {
  const view = await start({ gold: 200 });
  const aiPlayer = view.players.find((p) => p.team === 1)!;
  const suggestDealGold = vi.fn();
  const prevClient = useGame.getState().client!;
  const stubClient = Object.assign(Object.create(Object.getPrototypeOf(prevClient)), prevClient, { suggestDealGold });
  useGame.setState({ client: stubClient });
  render();

  const quoteBtn = (kind: 'Alliance' | 'OpenBorders') =>
    container.querySelector<HTMLButtonElement>(`[data-testid="deal-suggest"][data-treaty-kind="${kind}"]`);
  expect(quoteBtn('Alliance')).toBeTruthy();
  expect(quoteBtn('OpenBorders')).toBeTruthy();

  // Quote Alliance at 60 Gold: Alliance button gets the 60 Gold cost chip, Open Borders does not.
  suggestDealGold.mockReturnValueOnce({ acceptable: true, gold: 60, affordable: true });
  act(() => quoteBtn('Alliance')!.click());
  expect(suggestDealGold).toHaveBeenLastCalledWith(0, aiPlayer.id, 'Alliance');
  expect(container.querySelector('[data-testid="deal-suggestion"]')?.textContent).toBe('They would accept Alliance for 60 Gold now.');
  expect(button('Offer Alliance')!.textContent).toContain('60');
  expect(button('Offer Open Borders')!.querySelector('[data-cost-chip]')).toBeNull();

  // Editing the quoted Gold via the stepper (+10 -> 70) keeps it bound to Alliance, not Open Borders.
  act(() => (container.querySelector('[data-testid="deal-gold"] button[aria-label="10 Gold more"]') as HTMLButtonElement).click());
  expect(container.querySelector<HTMLInputElement>('[data-testid="deal-gold"] input[aria-label="Gold you pay"]')?.value).toBe('70');
  expect(button('Offer Alliance')!.textContent).toContain('70');
  expect(button('Offer Open Borders')!.querySelector('[data-cost-chip]')).toBeNull();

  // Clicking Offer Open Borders while the edited Alliance quote is active still sends Open Borders with no Gold.
  act(() => button('Offer Open Borders')!.click());
  expect(orders()).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' }]);

  // Cancel Open Borders, then quote Open Borders refused -> clears the prior quote cleanly.
  act(() => (container.querySelector('[data-testid=diplomacy-queued] button') as HTMLButtonElement).click());
  suggestDealGold.mockReturnValueOnce({ acceptable: true, gold: 60, affordable: true });
  act(() => quoteBtn('Alliance')!.click());
  suggestDealGold.mockReturnValueOnce({ acceptable: false, gold: 0, affordable: false });
  act(() => quoteBtn('OpenBorders')!.click());
  expect(container.querySelector('[data-testid="deal-suggestion"]')?.textContent).toBe('They would not accept Open Borders right now.');
  expect(container.querySelector('input[aria-label^="Gold you"]')).toBeNull();

  // Easy response lapse reports a distinct no-answer status without setting Gold.
  suggestDealGold.mockReturnValueOnce({ acceptable: false, gold: 0, affordable: false, no_answer: true });
  act(() => quoteBtn('Alliance')!.click());
  expect(container.querySelector('[data-testid="deal-suggestion"]')?.textContent).toBe('They would not answer Alliance right now.');
  expect(container.querySelector('input[aria-label^="Gold you"]')).toBeNull();
});

it('What would it take? queries the living AI seat on a 2-AI team when the first seat is eliminated', async () => {
  const baseView = await start({ gold: 200 });
  const deadAi = { ...baseView.players.find((p) => p.team === 1)!, id: 1, alive: false, is_human: false };
  const livingAi = { ...deadAi, id: 2, name: 'Cyrus', alive: true, is_human: false };
  const teamView: PlayerView = {
    ...baseView,
    players: [...baseView.players.filter((p) => p.team !== 1), deadAi, livingAi],
  };
  const suggestDealGold = vi.fn().mockReturnValue({ acceptable: true, gold: 40, affordable: true });
  const prevClient = useGame.getState().client!;
  const stubClient = Object.assign(Object.create(Object.getPrototypeOf(prevClient)), prevClient, { suggestDealGold });
  useGame.setState({ client: stubClient, views: [teamView] });
  render();

  const openBordersBtn = container.querySelector<HTMLButtonElement>('[data-testid="deal-suggest"][data-treaty-kind="OpenBorders"]');
  expect(openBordersBtn).toBeTruthy();
  act(() => openBordersBtn!.click());
  expect(suggestDealGold).toHaveBeenLastCalledWith(0, livingAi.id, 'OpenBorders');
  expect(container.querySelector('[data-testid="deal-suggestion"]')?.textContent).toBe('They would accept Open Borders for 40 Gold now.');

  // Peace Talks uses DealGold with kinds=['Peace']; verify it also queries the living teammate.
  suggestDealGold.mockReturnValueOnce({ acceptable: true, gold: 80, affordable: true });
  const onChange = vi.fn();
  act(() => root.render(<DealGold view={teamView} orders={[]} gold={0} onChange={onChange} team={1} kinds={['Peace']} />));
  const peaceBtn = container.querySelector<HTMLButtonElement>('[data-testid="deal-suggest"][data-treaty-kind="Peace"]');
  expect(peaceBtn).toBeTruthy();
  act(() => peaceBtn!.click());
  expect(suggestDealGold).toHaveBeenLastCalledWith(0, livingAi.id, 'Peace');
  expect(onChange).toHaveBeenLastCalledWith(80, 'Peace');
  expect(container.querySelector('[data-testid="deal-suggestion"]')?.textContent).toBe('They would accept Peace for 80 Gold now.');
});
