// @vitest-environment happy-dom
import { act, useLayoutEffect, useRef } from 'react';
import userEvent from '@testing-library/user-event';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { connectForTrade, FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { CelebrationProvider } from './MomentLane';
import { MeetingTakeover } from './MeetingTakeover';
import { PeaceTalks, WarPlate } from './PeaceTalks';
import { PeaceTalksLayer, RaceLayer } from '../mobile/pages/race/RaceLayer';
import type { Moment } from './moments';
import type { ClaimView, PlayerView } from '../types';

let host: HTMLDivElement, root: Root, client: FixtureClient;
const render = () => act(() => root.render(<CelebrationProvider><PeaceTalks /></CelebrationProvider>));
const press = (label: string) => act(() => [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.startsWith(label))!.click());

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener() {}, removeEventListener() {} }));
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute('open', ''); };
  HTMLDialogElement.prototype.close = function close(this: HTMLDialogElement) { this.removeAttribute('open'); };
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  meetAll(client.debugState());
  const relation = client.debugState().diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!;
  Object.assign(relation, { state: 'War', war_id: 1, effective_turn: 1, version: 1, declarers: [1] });
  client.debugState().diplomacy!.proposals = [{ id: 7, kind: 'Peace', from: 1, to: 0, proposer: 2, created_turn: 1, respond_by: 3, relation_version: 1, consents: [1] }];
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: false });
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

it('opens a pending Peace offer once, lets the seat defer, and queues either answer', () => {
  render();
  expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();
  press('Decide later');
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();
  render();
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();
  act(() => useGame.setState({ views: [client.view(0), client.view(1)], humans: [0, 1], orders: [[], []], errors: [[], []], ready: [false, false], seat: 1 }));
  expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();
  press('Decide later');
  act(() => useGame.setState({ seat: 0 }));
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  press('Accept');
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RespondToProposal', proposal: 7, accept: true });
  act(() => useGame.getState().editOrders(() => []));
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  press('Decline');
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RespondToProposal', proposal: 7, accept: false });
});

it('focuses Decide later so Return defers an incoming offer without answering it', async () => {
  const user = userEvent.setup();
  render();
  const later = [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Decide later')!;
  expect(document.activeElement).toBe(later);
  await act(async () => { await user.keyboard('{Enter}'); });
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(client.view(0).diplomacy.proposals.some((p) => p.id === 7)).toBe(true);

  // Deliberate keyboard selection still accepts the same outstanding offer.
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  expect(document.activeElement?.textContent).toBe('Decide later');
  await act(async () => { await user.tab(); });
  expect(document.activeElement?.getAttribute('data-testid')).toBe('answer-accept');
  await act(async () => { await user.keyboard('{Enter}'); });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RespondToProposal', proposal: 7, accept: true });
});

const inTable = (label: string) => [...host.querySelectorAll<HTMLButtonElement>('[data-testid=deal-table] button')].find((b) => b.textContent?.startsWith(label));
const addTo = (id: 'deal-you-give' | 'deal-they-give', what: '+ Gold' | '+ Gold a turn') =>
  act(() => [...host.querySelectorAll<HTMLButtonElement>(`[data-testid=${id}] .dt-add-btn`)].find((b) => b.textContent === what)!.click());

it('Offer Peace opens the deal table on Peace: Gold either way, capped, the answer window, and an unaffordable payment refused', () => {
  client.debugState().diplomacy!.proposals = [];
  client.debugState().setup.deals = true;
  client.debugState().players[0].gold = 30;
  const view = client.view(0);
  useGame.setState({ views: [view], diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } });
  render();
  expect(host.querySelector('[data-testid=deal-kind-Peace]')!.getAttribute('aria-pressed')).toBe('true');
  expect(host.textContent?.match(/At War since turn 1/g)).toHaveLength(1);
  expect(host.querySelector('[data-testid=deal-window]')?.textContent).toMatch(/^Sent when you end the turn; .+ has up to 3 turns to answer\. If they accept, it can start on turn \d+\.$/);
  expect(document.activeElement?.textContent).toBe('Propose deal');
  // A new term starts at what you can spare; more than that is refused in place.
  addTo('deal-you-give', '+ Gold');
  expect(host.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')?.value).toBe('30');
  expect(host.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')?.max).toBe('999');
  act(() => host.querySelector<HTMLButtonElement>('[data-testid=deal-you-give] button[aria-label="10 Gold more"]')!.click());
  expect(host.textContent?.match(/You have 30 Gold, so offer at most 30\./g)).toHaveLength(1);
  expect(inTable('Propose deal')!.disabled).toBe(true);
  for (let i = 0; i < 2; i++) act(() => host.querySelector<HTMLButtonElement>('[data-testid=deal-you-give] button[aria-label="10 Gold less"]')!.click());
  expect(host.textContent).not.toContain('offer at most');
  act(() => inTable('Propose deal')!.click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 20 });
  act(() => useGame.getState().editOrders(() => []));
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } }));
  render();
  addTo('deal-they-give', '+ Gold');
  act(() => inTable('Propose deal')!.click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: -50 });
});

it('Peace with no city occupied still offers a way to ask for one (Limited wars)', () => {
  client.debugState().diplomacy!.proposals = [];
  client.debugState().setup.deals = true;
  const plain = client.view(0);
  const tired = { turns: 0, units: 0, cities: 0, total: 0, overrun: false };
  const beta = (cities: ClaimView[]): PlayerView => ({ ...plain, diplomacy: { ...plain.diplomacy, limited: {
    target: 3, memory: 20, gold_percent: 0, conquests: [],
    wars: [{ enemy: 1, mine: tired, theirs: tired, ends_turn: null, joiners: [], enemy_joiners: [], cities }],
  } } } as unknown as PlayerView);
  const open = (view: PlayerView) => act(() => useGame.setState({ views: [view], orders: [[]], diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } }));
  const ask = () => host.querySelector<HTMLButtonElement>('[data-testid=deal-ask-city]');
  render();
  // Nothing to ask for: no beta, or no city of theirs you know and may demand.
  open(plain);
  expect(ask()).toBeNull();
  open(beta([]));
  expect(inTable('Propose deal')).toBeTruthy();
  expect(ask()).toBeNull();
  open(beta([{ city: 41, name: 'Nicaea', legal: 2, holder: 2, points: 2, kept: false } as ClaimView]));
  act(() => ask()!.click());
  // The list of their cities is already open.
  act(() => [...host.querySelectorAll<HTMLButtonElement>('[data-testid=settle-41] button')].find((b) => b.textContent === 'Demand')!.click());
  act(() => host.querySelector<HTMLButtonElement>('[data-testid=settlement-propose]')!.click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'ProposeSettlement', to: 1, cities: [41] });
});

it('a plain Peace offer can be answered with a demand for a city, and never wipes one being drafted (Limited wars)', () => {
  client.debugState().setup.deals = true;
  const offered = client.view(0);
  const tired = { turns: 0, units: 0, cities: 0, total: 0, overrun: false };
  const beta = (proposals: PlayerView['diplomacy']['proposals']) => ({ ...offered, diplomacy: { ...offered.diplomacy, proposals, limited: {
    target: 3, memory: 20, gold_percent: 0, conquests: [],
    wars: [{ enemy: 1, mine: tired, theirs: tired, ends_turn: null, joiners: [], enemy_joiners: [], cities: [{ city: 41, name: 'Nicaea', legal: 2, holder: 2, points: 2, kept: false }] }],
  } } } as unknown as PlayerView);
  const theirs = offered.diplomacy.proposals;
  const click = (id: string) => act(() => host.querySelector<HTMLButtonElement>(`[data-testid=${id}]`)!.click());
  const demand = () => [...host.querySelectorAll<HTMLButtonElement>('[data-testid=settle-41] button')].find((b) => b.textContent === 'Demand')!;
  const send = () => host.querySelector<HTMLButtonElement>('[data-testid=settlement-propose]')!;
  render();
  act(() => useGame.setState({ views: [beta(theirs)], orders: [[]], diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } }));
  expect(host.querySelector('[data-testid=deal-ask-city]')).toBeNull();
  click('answer-counter');
  click('deal-ask-city');
  expect(send().disabled).toBe(true);
  act(() => demand().click());
  expect(send().textContent).toBe('Send counter-offer');
  // Their offer goes and comes back while the demand is drafted: it stays.
  for (const now of [[], theirs]) {
    act(() => useGame.setState({ views: [beta(now)] }));
    expect(demand().getAttribute('aria-pressed')).toBe('true');
  }
  act(() => send().click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'ProposeSettlement', to: 1, cities: [41] });
});

it('shows the core refusal on the deal table, disables sending, and focuses Cancel instead of disabled Propose', () => {
  // Our own open offer blocks a second one; theirs wouldn’t (a counter-offer replaces it).
  Object.assign(client.debugState().diplomacy!.proposals[0], { from: 0, to: 1, proposer: 0, consents: [0] });
  useGame.setState({ views: [client.view(0)] });
  const view = useGame.getState().views![0];
  const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === 1);
  expect(action?.blocked_reason).toContain('open offer with them');
  useGame.setState({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } });
  render();
  const send = inTable('Propose deal')!;
  const cancel = inTable('Cancel')!;
  expect(send.disabled).toBe(true);
  expect(document.activeElement).toBe(cancel);
});

it('isolates focus inside the modal dialog on Tab and Shift+Tab and restores focus to the opener on close', () => {
  const showModal = vi.spyOn(HTMLDialogElement.prototype, 'showModal');
  const opener = document.body.appendChild(document.createElement('button'));
  opener.textContent = 'Map HUD control';
  opener.focus();
  expect(document.activeElement).toBe(opener);

  render();
  const dialog = host.querySelector<HTMLDialogElement>('dialog[data-testid="peace-talks"]')!;
  expect(dialog).not.toBeNull();
  expect(showModal).toHaveBeenCalledOnce();

  const buttons = [...dialog.querySelectorAll<HTMLButtonElement>('button:not([disabled])')];
  expect(buttons.length).toBeGreaterThanOrEqual(2);
  const first = buttons[0], last = buttons[buttons.length - 1];

  // Shift+Tab on the first button wraps to the last button inside the dialog, never to the opener.
  first.focus();
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, cancelable: true })); });
  expect(document.activeElement).toBe(last);
  expect(dialog.contains(document.activeElement)).toBe(true);

  // Tab on the last button wraps back to the first button inside the dialog.
  last.focus();
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true, cancelable: true })); });
  expect(document.activeElement).toBe(first);
  expect(dialog.contains(document.activeElement)).toBe(true);

  // Closing the plate restores focus to the opener.
  press('Decide later');
  expect(host.querySelector('dialog[data-testid="peace-talks"]')).toBeNull();
  expect(document.activeElement).toBe(opener);
  opener.remove();
  showModal.mockRestore();
});

it('the War plate names defenders and calls, and keeps Peace on Return', () => {
  client.debugState().diplomacy!.proposals = [];
  const relation = client.debugState().diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!;
  relation.state = 'Peace';
  const view = client.view(0) as PlayerView;
  const action = view.diplomacy.actions.find((a) => a.order.type === 'DeclareWar' && a.order.against === 1 && !a.order.breach)!;
  action.new_wars = [{ team: 2, enemy: 0 }];
  action.calls = [{ team: 2, enemy: 1 }];
  const confirm = vi.fn(), close = vi.fn();
  act(() => root.render(<WarPlate view={view} team={1} onConfirm={confirm} onClose={close} />));
  expect(host.textContent).toContain('would defend them and be at War with you at once');
  expect(host.textContent).toContain('would be asked to join this war');
  const keep = [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Keep the Peace')!;
  expect(document.activeElement).toBe(keep);
  act(() => keep.click());
  expect(close).toHaveBeenCalledOnce();
  expect(confirm).not.toHaveBeenCalled();
  action.blocked_reason = 'Peace guaranteed through turn 10';
  act(() => root.render(<WarPlate view={{ ...view }} team={1} onConfirm={confirm} onClose={close} />));
  expect(host.textContent).toContain('Peace guaranteed through turn 10');
  expect([...host.querySelectorAll('button')].some((b) => b.textContent === 'Declare War')).toBe(false);
});

it('the live answer and What would it take? follow their price, and stay quiet for a human empire', () => {
  client.debugState().diplomacy!.proposals = [];
  client.debugState().setup.deals = true;
  client.debugState().players[0].gold = 100;
  const aiPlayer = client.debugState().players.find((p) => p.team === 1)!;
  let price = { acceptable: true, gold: 40, affordable: true } as { acceptable: boolean; gold: number; affordable: boolean; no_answer?: boolean; reason?: string };
  const suggestDealGold = vi.fn(() => price);
  const stubClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { suggestDealGold });
  const view = client.view(0);
  useGame.setState({ client: stubClient, views: [view], diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } });
  render();
  const verdict = () => host.querySelector('[data-testid=deal-verdict]');
  expect(suggestDealGold).toHaveBeenLastCalledWith(0, aiPlayer.id, 'Peace', 0);
  expect(verdict()?.textContent).toBe('The Athenians want more. They accept if you pay 40 Gold.');
  act(() => inTable('What would it take?')!.click());
  expect(host.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')?.value).toBe('40');
  expect(verdict()?.getAttribute('data-verdict')).toBe('yes');

  // They would pay: What would it take? moves the Gold to their side.
  price = { acceptable: true, gold: -120, affordable: true };
  act(() => useGame.setState({ views: [{ ...view }] }));
  expect(verdict()?.textContent).toContain('they pay you up to 120 Gold');
  act(() => inTable('What would it take?')!.click());
  expect(host.querySelector<HTMLInputElement>('[data-testid=deal-they-give] input')?.value).toBe('120');
  expect(verdict()?.getAttribute('data-verdict')).toBe('yes');

  // A genuine refusal disables the button and uses bounded neutral wording, surfacing a public reason when given.
  price = { acceptable: false, gold: 0, affordable: false };
  act(() => useGame.setState({ views: [{ ...view }] }));
  expect(verdict()?.textContent).toBe('The Athenians won’t agree to Peace at any price right now.');
  expect(inTable('What would it take?')!.disabled).toBe(true);

  price = { acceptable: false, gold: 0, affordable: false, reason: 'You lead the victory race.' };
  act(() => useGame.setState({ views: [{ ...view }] }));
  expect(verdict()?.textContent).toBe('The Athenians won’t agree to Peace at any price right now. You lead the victory race.');
  expect(inTable('What would it take?')!.disabled).toBe(true);

  // A human empire answers for itself.
  const humanView = { ...view, players: view.players.map((p) => (p.team === 1 ? { ...p, is_human: true } : p)) };
  act(() => useGame.setState({ views: [humanView] }));
  expect(verdict()?.textContent).toBe('The Athenians answer for themselves: a player leads them.');
  expect(inTable('What would it take?')!.disabled).toBe(true);
});

it('the live answer works in an online game by asking the host', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    client.debugState().diplomacy!.proposals = [];
    client.debugState().setup.deals = true;
    client.debugState().players[0].gold = 100;
    const aiPlayer = client.debugState().players.find((p) => p.team === 1)!;
    let answer: (q: { acceptable: boolean; gold: number; affordable: boolean }) => void = () => {};
    let fail: (e: Error) => void = () => {};
    const requestDealGold = vi.fn(() => new Promise((resolve, reject) => { answer = resolve; fail = reject; }));
    let gpt = false;
    connectForTrade(client.debugState());
    const online = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
      suggestDealGold: undefined, requestDealGold, canQuoteDeals: () => true, canQuoteDealGpt: () => gpt,
    });
    const view = client.view(0);
    useGame.setState({ client: online, views: [view], diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } });
    render();
    const verdict = () => host.querySelector('[data-testid=deal-verdict]');
    await act(async () => { vi.advanceTimersByTime(300); });
    expect(requestDealGold).toHaveBeenLastCalledWith(0, aiPlayer.id, 'Peace', 0);
    expect(verdict()?.textContent).toBe('Asking the Athenians…');
    await act(async () => answer({ acceptable: true, gold: 80, affordable: true }));
    expect(verdict()?.textContent).toBe('The Athenians want more. They accept if you pay 80 Gold.');

    // A host that can't price Gold a turn is not asked about it.
    addTo('deal-you-give', '+ Gold a turn');
    expect(verdict()?.textContent).toBe('This game can’t price Gold a turn. Remove it to see their answer.');
    act(() => host.querySelector<HTMLButtonElement>('[data-testid=deal-you-give] .dt-remove')!.click());
    expect(verdict()?.textContent).toContain('They accept if you pay 80 Gold.');

    // No reply: say so, and ask again on request.
    gpt = true;
    addTo('deal-you-give', '+ Gold a turn');
    await act(async () => { vi.advanceTimersByTime(300); });
    const gptOnTable = Number(host.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value);
    expect(gptOnTable).toBeGreaterThan(0);
    expect(requestDealGold).toHaveBeenLastCalledWith(0, aiPlayer.id, 'Peace', gptOnTable);
    await act(async () => fail(new Error('No answer from the host')));
    expect(verdict()?.textContent).toContain('No reply yet.');
    act(() => [...host.querySelectorAll<HTMLButtonElement>('[data-testid=deal-verdict] button')][0].click());
    await act(async () => { vi.advanceTimersByTime(300); });
    expect(requestDealGold).toHaveBeenCalledTimes(3);
  } finally {
    vi.useRealTimers();
  }
});

it('keeps dark ink on the deal table’s parchment card', async () => {
  const { readFileSync } = await import('node:fs');
  const { resolve } = await import('node:path');
  const css = readFileSync(resolve(process.cwd(), 'src/celebrate/dealTable.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  const rules = [...css.matchAll(/([^{}@]+)\{([^{}]+)\}/g)].map((m) => ({ selector: m[1].trim(), body: m[2].trim() }));
  // The card is parchment: no text on it is painted in the cream --panel colour.
  expect(rules.filter((r) => /(^|[\s,;{])color:\s*var\(--panel(?:-2)?\)/.test(r.body))).toEqual([]);
  expect(rules.find((r) => r.selector === '.dt-verdict')?.body).toMatch(/\bcolor:\s*var\(--ink\)/);
});

// #2805: a city in the fog can belong to an empire you haven't met, and War on it needs no contact.
it('keeps an empire you have not met unnamed on the War plate: no people, leader, quote or music', () => {
  client.debugState().diplomacy!.proposals = [];
  const relation = client.debugState().diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!;
  Object.assign(relation, { state: 'Peace', war_id: null, guarantee_until: 0, declarers: [] });
  const met = client.view(0);
  const show = (view: PlayerView) => act(() => root.render(<WarPlate view={view} team={1} onConfirm={() => {}} onClose={() => {}} />));
  show(met);
  expect(host.querySelector('h1')?.textContent).toBe('Declare War on Athens?');
  expect(host.querySelector('blockquote')).not.toBeNull();
  expect(useGame.getState().meetingPeople).toBe('Athens');
  // Mid-sentence, a people takes "the" (#2883).
  show({ ...met, players: met.players.map((p) => (p.team === 1 ? { ...p, faction: 'Inca' as const } : p)) });
  expect(host.querySelector('h1')?.textContent).toBe('Declare War on the Inca?');
  expect(host.querySelector('[data-testid="war-takeover"]')!.getAttribute('aria-label')).toBe('Declare War on the Inca?');
  act(() => root.render(null));

  show({ ...met, diplomacy: { ...met.diplomacy, met: [] } });
  const plate = host.querySelector('[data-testid="war-takeover"]')!;
  expect(host.querySelector('h1')?.textContent).toBe('Declare War on an unknown empire?');
  expect(plate.getAttribute('aria-label')).toBe('Declare War on an unknown empire?');
  expect(plate.textContent).toContain('Unknown empire');
  expect(plate.textContent).toMatch(/Army points: .* for an unknown empire/);
  expect(plate.outerHTML).not.toMatch(/Athen/i);
  expect(plate.querySelector('blockquote, .pt-portrait')).toBeNull();
  expect(useGame.getState().meetingPeople).toBeNull();
  expect([...plate.querySelectorAll('button')].map((b) => b.textContent)).toContain('Keep the Peace');
});

it('reactively opens a pending Peace offer as soon as an external modal dialog closes', async () => {
  const external = document.body.appendChild(document.createElement('dialog'));
  external.setAttribute('open', '');
  try {
    render();
    // Suppressed while the external modal dialog is open.
    expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

    // Closing the external dialog reactively opens the offer without any other store update.
    await act(async () => {
      external.removeAttribute('open');
      await Promise.resolve();
    });
    expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();
  } finally {
    external.remove();
  }
});

it('cleanly arbitrates manual diplomacyTakeover over an active automatic offer and clears manual takeover on seat switch', () => {
  render();
  // Automatic offer 7 opens first.
  expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();

  // Opening a manual war takeover supersedes and clears the automatic offer.
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'war', team: 1 } }));
  expect(host.querySelector('[data-testid="war-takeover"]')).not.toBeNull();
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

  // Closing the manual war takeover returns to idle cleanly instead of reviving the superseded automatic offer.
  press('Keep the Peace');
  expect(useGame.getState().diplomacyTakeover).toBeNull();
  expect(host.querySelector('[data-testid="war-takeover"]')).toBeNull();
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

  // Opening a manual takeover on seat 0 then switching to seat 1 clears seat 0's manual takeover.
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'war', team: 1 } }));
  expect(host.querySelector('[data-testid="war-takeover"]')).not.toBeNull();
  act(() => useGame.setState({ views: [client.view(0), client.view(1)], humans: [0, 1], orders: [[], []], errors: [[], []], ready: [false, false], seat: 1 }));
  expect(useGame.getState().diplomacyTakeover).toBeNull();
  expect(host.querySelector('[data-testid="war-takeover"]')).toBeNull();
});

it('shares meetingPeople music ownership safely between MeetingTakeover and PeaceTalks without clobbering', () => {
  client.debugState().diplomacy!.proposals = [];
  const relation = client.debugState().diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!;
  Object.assign(relation, { state: 'Peace', war_id: null, guarantee_until: 0, declarers: [] });
  const view = client.view(0);
  const meetingMoment: Moment = {
    id: '1:meet:2', eventIndex: 0, tier: 'major', owner: 0, faction: 'Rome', partner: false, at: null,
    title: 'You meet Rome', effect: '', lore: '', details: [], deltas: [],
    meeting: { team: 2, members: [{ id: 99, faction: 'Rome' }], where: null },
  };
  useGame.setState({ views: [view], seat: 0 });
  const hostA = document.body.appendChild(document.createElement('div'));
  const hostB = document.body.appendChild(document.createElement('div'));
  const rootA = createRoot(hostA);
  const rootB = createRoot(hostB);
  try {
    act(() => rootA.render(<MeetingTakeover moment={meetingMoment} dismiss={() => {}} />));
    expect(useGame.getState().meetingPeople).toBe('Rome');

    act(() => rootB.render(<WarPlate view={view} team={1} onConfirm={() => {}} onClose={() => {}} />));
    expect(useGame.getState().meetingPeople).toBe('Athens');

    // Unmounting MeetingTakeover while WarPlate is still mounted must NOT clobber Athens's music.
    act(() => rootA.unmount());
    expect(useGame.getState().meetingPeople).toBe('Athens');

    // Unmounting WarPlate clears music to null.
    act(() => rootB.unmount());
    expect(useGame.getState().meetingPeople).toBeNull();
  } finally {
    hostA.remove();
    hostB.remove();
  }
});

it('does not auto-reopen an offer that was opened manually and deferred first, while allowing deliberate manual reopening', () => {
  // Diplomacy is open before the offer can auto-open.
  useGame.setState({ diplomacyOpen: true });
  render();
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

  // Player opens peace talks manually from Diplomacy, then presses Decide later.
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();
  press('Decide later');
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

  // Closing Diplomacy must NOT immediately auto-open the same manually deferred offer.
  act(() => useGame.getState().set({ diplomacyOpen: false }));
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

  // Deliberate manual reopening still works.
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();
});

it('defers auto-opening when a sibling opens a modal dialog in a layout effect in the same commit, then opens when it closes', async () => {
  function LayoutModal({ open }: { open: boolean }) {
    const ref = useRef<HTMLDialogElement>(null);
    useLayoutEffect(() => {
      const el = ref.current;
      if (!el) return;
      if (open) el.showModal();
      else el.close();
    }, [open]);
    return <dialog ref={ref} data-testid="sibling-modal" />;
  }

  act(() => root.render(<CelebrationProvider><LayoutModal open /><PeaceTalks /></CelebrationProvider>));
  expect(host.querySelector('[data-testid="sibling-modal"]')?.hasAttribute('open')).toBe(true);
  expect(host.querySelector('[data-testid="peace-talks"]')).toBeNull();

  await act(async () => {
    root.render(<CelebrationProvider><LayoutModal open={false} /><PeaceTalks /></CelebrationProvider>);
    await Promise.resolve();
  });
  expect(host.querySelector('[data-testid="peace-talks"]')).not.toBeNull();
});

it('applies the same manual-first deferral and same-commit modal guard in phone PeaceTalksLayer via shared usePeaceOffer', async () => {
  function LayoutModal({ open }: { open: boolean }) {
    const ref = useRef<HTMLDialogElement>(null);
    useLayoutEffect(() => {
      const el = ref.current;
      if (!el) return;
      if (open) el.showModal();
      else el.close();
    }, [open]);
    return <dialog ref={ref} data-testid="phone-sibling-modal" />;
  }

  const view = useGame.getState().views![0];
  useGame.setState({ diplomacyOpen: true });
  act(() => root.render(<PeaceTalksLayer view={view} storyHolds={false} />));
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();

  // Manual open + Decide later (onLater close button) marks offer seen so closing Diplomacy does not auto-reopen it.
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  expect(host.querySelector('[data-testid="peace-plate"]')).not.toBeNull();
  act(() => host.querySelector<HTMLButtonElement>('[aria-label="Decide later"]')!.click());
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();
  act(() => useGame.getState().set({ diplomacyOpen: false }));
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();

  // Fresh client/session with a same-commit layout-effect modal holds back the phone plate until the modal closes.
  act(() => root.render(null));
  const nextClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client);
  useGame.setState({ client: nextClient, diplomacyOpen: false, diplomacyTakeover: null });
  act(() => root.render(<><LayoutModal open /><PeaceTalksLayer view={view} storyHolds={false} /></>));
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();
  await act(async () => {
    root.render(<><LayoutModal open={false} /><PeaceTalksLayer view={view} storyHolds={false} /></>);
    await Promise.resolve();
  });
  expect(host.querySelector('[data-testid="peace-plate"]')).not.toBeNull();
});

it('phone Answer -> Close in Quick deals and Empire page marks the Peace offer seen so closing Diplomacy does not auto-open PeaceTalksLayer, while deliberate reopen still works', () => {
  client.debugState().setup.deals = true;
  const view = client.view(0);

  // Path 1: Quick deals (Diplomacy open with no empire selected).
  useGame.setState({ views: [view], diplomacyOpen: true, diplomacyTeam: null, vpExpanded: false, diplomacyTakeover: null });
  act(() => root.render(<><RaceLayer view={view} /><PeaceTalksLayer view={view} storyHolds={false} /></>));
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();
  const quickDealsAnswer = host.querySelector<HTMLButtonElement>('[data-testid="deals-offer"]')!;
  expect(quickDealsAnswer).not.toBeNull();
  act(() => quickDealsAnswer.click());
  expect(host.querySelector('[data-testid="offer-sheet"]')).not.toBeNull();

  // Close the sheet without answering, then close Diplomacy via the real page control.
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="offer-sheet"] button[aria-label="Close"]')!.click());
  expect(host.querySelector('[data-testid="offer-sheet"]')).toBeNull();
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="race-page"] button[aria-label="Close the Victory race"]')!.click());
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();

  // Deliberate reopening still works both via Diplomacy -> Answer and via manual takeover.
  act(() => useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: null }));
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="deals-offer"]')!.click());
  expect(host.querySelector('[data-testid="offer-sheet"]')).not.toBeNull();
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="offer-sheet"] button[aria-label="Close"]')!.click());
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="race-page"] button[aria-label="Close the Victory race"]')!.click());
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();

  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  expect(host.querySelector('[data-testid="peace-plate"]')).not.toBeNull();
  act(() => host.querySelector<HTMLButtonElement>('[aria-label="Decide later"]')!.click());
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();

  // Path 2: Empire page on a fresh client/session (Diplomacy open on team 1).
  const nextClient = Object.assign(Object.create(Object.getPrototypeOf(client)), client);
  act(() => {
    useGame.setState({ client: nextClient, diplomacyOpen: true, diplomacyTeam: 1, vpExpanded: false, diplomacyTakeover: null });
    root.render(<><RaceLayer view={view} /><PeaceTalksLayer view={view} storyHolds={false} /></>);
  });
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();
  const empireAnswer = host.querySelector<HTMLButtonElement>('[data-testid="empire-answer"]')!;
  expect(empireAnswer).not.toBeNull();
  act(() => empireAnswer.click());
  expect(host.querySelector('[data-testid="offer-sheet"]')).not.toBeNull();

  // Close OfferSheet without answering, then leave the Empire page via its real Back control.
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="offer-sheet"] button[aria-label="Close"]')!.click());
  expect(host.querySelector('[data-testid="offer-sheet"]')).toBeNull();
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="empire-back"]')!.click());
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(host.querySelector('[data-testid="peace-plate"]')).toBeNull();

  // Deliberate reopening from the Empire page still opens OfferSheet cleanly.
  act(() => useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: 1 }));
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="empire-answer"]')!.click());
  expect(host.querySelector('[data-testid="offer-sheet"]')).not.toBeNull();
});

// Rules 198: the plate shows the War your units hold up, whose they are, and how to get to them.
it('lists your units and your teammate\u2019s that hold up a declaration, and shows one on the map', () => {
  client.debugState().diplomacy!.proposals = [];
  const relation = client.debugState().diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!;
  Object.assign(relation, { state: 'Peace', war_id: null, guarantee_until: 0, declarers: [] });
  const met = client.view(0);
  const war = met.diplomacy.actions.find((a) => a.order.type === 'DeclareWar')!;
  const reason = 'You can\u2019t declare War while you have units in their territory';
  const mine = met.units.find((u) => u.owner === met.me)!;
  const mate = met.players.find((p) => p.team === met.team && p.id !== met.me)!;
  const theirs = { ...mine, id: 999, owner: mate.id };
  const view: PlayerView = { ...met, units: [...met.units, theirs], diplomacy: { ...met.diplomacy,
    actions: met.diplomacy.actions.map((a) => (a === war ? { ...a, blocked_reason: reason } : a)),
    units_inside: [{ order: war.order, units: [mine.id, theirs.id] }] } };
  const confirm = vi.fn();
  act(() => root.render(<WarPlate view={view} team={1} onConfirm={confirm} onClose={() => {}} />));
  expect(host.textContent).toContain(`${reason}.`);
  const declare = [...host.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent === 'Declare War')!;
  expect(declare.disabled).toBe(true);
  const rows = [...host.querySelectorAll('[data-testid="units-inside"] li')].map((li) => li.textContent);
  expect(rows).toHaveLength(2);
  expect(rows[0]).toMatch(/^Your /);
  expect(rows[1]).not.toMatch(/^Your /);
  act(() => host.querySelector<HTMLButtonElement>('[data-testid="units-inside"] button')!.click());
  expect(useGame.getState().focus?.hex).toEqual(mine.pos);
  expect(confirm).not.toHaveBeenCalled();
});
