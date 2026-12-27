// @vitest-environment happy-dom
// Answering an offer with other terms: the counter-offer the table sends, what it says about their answer, the queued
// counter's line, and the same on the phone's deal page.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { connectForTrade, FixtureClient, meetAll } from '../test/fixtureEngine';
import { PeaceTalksLayer, RaceLayer } from '../mobile/pages/race/RaceLayer';
import { pendingDecisions } from '../turnFlow';
import { useGame } from '../store';
import { DiplomacyPanel } from '../ui/DiplomacyPanel';
import type { PeaceProposal } from '../types';
import { PeaceTalks } from './PeaceTalks';

let host: HTMLDivElement, root: Root;
let quote: { acceptable: boolean; gold: number; affordable: boolean; reason?: string };
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div')); root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  quote = { acceptable: true, gold: 0, affordable: true };
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

async function start(offer: Partial<PeaceProposal>) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  const s = client.debugState();
  meetAll(s); s.setup.deals = true; connectForTrade(s);
  s.players[0].gold = 200;
  if (offer.kind === 'Peace') Object.assign(s.diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!, { state: 'War', war_id: 1, declarers: [1], effective_turn: 1, version: 0 });
  s.diplomacy!.proposals = [{ id: 7, kind: 'OpenBorders', from: 1, to: 0, proposer: 2, created_turn: 1, respond_by: 3, relation_version: 0, consents: [1], ...offer }];
  const priced = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { suggestDealGold: () => quote });
  const view = client.view(0);
  useGame.setState({ client: priced, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: true, diplomacyTeam: 1 });
  return view;
}
const $ = (id: string) => host.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
const click = (id: string) => act(() => $(id)!.click());
const more = (side: string, label: string, n = 1) => { for (let i = 0; i < n; i++) act(() => host.querySelector<HTMLButtonElement>(`[data-testid=${side}] button[aria-label="${label}"]`)!.click()); };
const primaries = () => [...$('answer-table')!.querySelectorAll('.btn.primary')].map((b) => b.getAttribute('data-testid'));
const orders = () => useGame.getState().orders[0];

it('a counter-offer: their terms, changed, are sent as an offer to them; the row says so and Cancel brings theirs back', async () => {
  const view = await start({ kind: 'Peace', gold: -40 });
  quote = { acceptable: true, gold: 20, affordable: true };
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
  click('answer-open'); click('answer-counter');
  // Nothing changed yet: their Gold is on the table, and there is nothing to send.
  expect(host.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('40');
  expect($('deal-propose')!.disabled).toBe(true);
  expect($('answer-theirs')!.textContent).toBe('Their offer: Peace. You pay 40 Gold.');
  // Below their price they want more, and their price is the one filled button.
  more('deal-you-give', '10 Gold less', 3);
  expect($('deal-verdict')!.textContent).toContain('want more');
  expect(primaries()).toEqual(['deal-suggest']);
  click('deal-suggest');
  expect(host.querySelector<HTMLInputElement>('[data-testid=deal-you-give] input')!.value).toBe('20');
  expect(primaries()).toEqual(['deal-propose']);
  expect($('answer-note')!.textContent).toBe('Sending a counter-offer ends their offer.');
  click('deal-propose');
  expect(orders()).toEqual([expect.objectContaining({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 20 })]);
  expect(useGame.getState().notice?.text).toMatch(/^Counter-offer to .+: sent when you end the turn$/);
  // Countered, their offer no longer asks for an answer.
  expect(pendingDecisions(view, orders()).some((d) => d.kind === 'diplomacy')).toBe(false);
  act(() => useGame.setState({ diplomacyOpen: true }));
  const row = host.querySelector('.answer-row')!;
  expect(row.textContent).toContain('sent when you end the turn. Their offer then ends.');
  expect($('answer-open')).toBeNull();
  act(() => row.querySelector<HTMLButtonElement>('.diplomacy-queued button')!.click());
  expect(orders()).toEqual([]);
  expect($('answer-open')).not.toBeNull();
});

it('says when their own offer is already the best they would take, and leads back to it', async () => {
  await start({ kind: 'OpenBorders', gold: -40 });
  quote = { acceptable: true, gold: 40, affordable: true };
  act(() => root.render(<PeaceTalks />));
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  click('answer-counter');
  more('deal-you-give', '10 Gold less');
  expect($('deal-verdict')!.textContent).toContain('Their own offer is their best price.');
  expect(primaries()).toEqual(['answer-back']);
  click('answer-back');
  // Their terms are back, unchanged, with Accept as the one filled button.
  expect($('answer-table')!.textContent).toMatch(/You pay 40/);
  expect(primaries()).toEqual(['answer-accept']);
  click('answer-counter');
  expect($('deal-propose')!.disabled).toBe(true);
});

it('a refusal beside their own offer is of the change, not of the agreement', async () => {
  await start({ kind: 'OpenBorders' });
  quote = { acceptable: false, gold: 0, affordable: false };
  act(() => root.render(<PeaceTalks />));
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
  click('answer-counter');
  act(() => [...host.querySelectorAll<HTMLButtonElement>('[data-testid=deal-they-give] .dt-add-btn')].find((b) => b.textContent === '+ Gold')!.click());
  expect($('deal-verdict')!.textContent).toContain('won’t change this offer right now. You can still accept it as it is.');
  // Asking anyway stays possible.
  expect($('deal-propose')!.disabled).toBe(false);
});

it('Make a deal with an empire whose offer is open answers that offer', async () => {
  await start({ kind: 'OpenBorders' });
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
  click('make-deal');
  expect($('answer-table')).not.toBeNull();
});

it('phone: Counter-offer on the sheet opens the deal page on their terms; sending queues it and back returns to the sheet', async () => {
  const view = await start({ kind: 'OpenBorders', gold: -40 });
  act(() => root.render(<RaceLayer view={view} />));
  click('empire-answer'); click('offer-counter');
  expect($('offer-sheet')).toBeNull();
  const page = $('deal-page')!;
  expect(page.querySelector('h1')!.textContent).toBe('Your counter-offer');
  expect($('deal-theirs')!.textContent).toEqual(expect.stringMatching(/^The .+ offer: Open Borders\. You pay 40 Gold\.$/));
  expect($('deal-amount')!.textContent).toBe('40');
  expect($('deal-propose')!.disabled).toBe(true);
  act(() => page.querySelector<HTMLButtonElement>('[aria-label="Back to their offer"]')!.click());
  expect($('offer-sheet')).not.toBeNull();
  click('offer-counter');
  more('deal-you-give', '10 less');
  expect($('deal-propose')!.textContent).toBe('Send counter-offer');
  expect($('deal-ends-theirs')!.textContent).toBe('Sending a counter-offer ends their offer.');
  click('deal-propose');
  expect(orders()).toEqual([expect.objectContaining({ type: 'ProposeTreaty', to: 1, kind: 'OpenBorders', gold: 30 })]);
  // Back on the empire's page: one line for the counter-offer, and no Answer row.
  expect([$('offer-sheet'), $('deal-page'), $('empire-offer')]).toEqual([null, null, null]);
  expect($('empire-queued-offer')!.textContent).toContain('Open Borders counter-offer');
  act(() => $('empire-queued-offer')!.querySelector('button')!.click());
  expect($('empire-offer')).not.toBeNull();
});

it.each([['Make a deal', null], ['Quick deals', { kind: 'Alliance' as const, gold: 20 }]])('phone: a counter opened from %s goes back to their offer, unchanged', async (_from, deal) => {
  const view = await start({ kind: 'OpenBorders', gold: -40 });
  act(() => root.render(<RaceLayer view={view} />));
  if (deal) act(() => useGame.setState({ diplomacyTakeover: { mode: 'deal', team: 1, ...deal } }));
  else click('make-deal');
  expect($('deal-theirs')).not.toBeNull();
  act(() => host.querySelector<HTMLButtonElement>('[data-testid=deal-page] [aria-label="Back to their offer"]')!.click());
  expect($('deal-page')).toBeNull();
  expect($('offer-sheet')!.textContent).toContain('40 Gold');
  expect([$('offer-accept'), $('offer-decline')].every(Boolean)).toBe(true);
  expect(orders()).toEqual([]);
});

it('phone: Counter-offer on the Peace plate opens the deal page, and back returns to the plate', async () => {
  const view = await start({ kind: 'Peace', gold: -40 });
  act(() => useGame.setState({ diplomacyOpen: false }));
  act(() => root.render(<><RaceLayer view={view} /><PeaceTalksLayer view={view} storyHolds={false} /></>));
  click('peace-counter');
  expect([$('peace-plate'), !!$('deal-page')]).toEqual([null, true]);
  act(() => host.querySelector<HTMLButtonElement>('[aria-label="Back to their offer"]')!.click());
  expect([!!$('peace-plate'), $('deal-page')]).toEqual([true, null]);
  click('peace-counter');
  more('deal-you-give', '10 less');
  click('deal-propose');
  expect(orders()).toEqual([expect.objectContaining({ type: 'ProposeTreaty', to: 1, kind: 'Peace', gold: 30 })]);
  expect([$('peace-plate'), $('deal-page')]).toEqual([null, null]);
});

it('the second click of a double click never answers the next offer unread', async () => {
  const now = vi.spyOn(performance, 'now').mockReturnValue(1_000_000);
  const view = await start({ kind: 'OpenBorders' });
  const next = { ...view.diplomacy.proposals[0]!, id: 8, kind: 'Alliance' as const };
  const reply = view.diplomacy.actions.filter((a) => a.order.type === 'RespondToProposal' && a.order.proposal === 7);
  const twice = { ...view, diplomacy: { ...view.diplomacy, proposals: [view.diplomacy.proposals[0]!, next],
    actions: [...view.diplomacy.actions, ...reply.map((a) => ({ ...a, order: { ...a.order, proposal: 8 } as typeof a.order }))] } };
  useGame.setState({ views: [twice], diplomacyOpen: false, diplomacyTakeover: { mode: 'offer', id: 7 } });
  act(() => root.render(<PeaceTalks />));
  click('answer-decline');
  act(() => useGame.setState({ diplomacyTakeover: { mode: 'offer', id: 8 } }));
  const before = orders();
  click('answer-decline'); click('answer-later');
  expect(orders()).toEqual(before);
  expect($('answer-table')).not.toBeNull();
  now.mockReturnValue(1_000_500);
  click('answer-later');
  expect($('answer-table')).toBeNull();
  now.mockRestore();
});

it('when their offer can’t be accepted, nothing points back to accepting it', async () => {
  const view = await start({ kind: 'OpenBorders', gold: -40 });
  const accept = view.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.accept)!;
  accept.blocked_reason = 'Accepting this offer costs 40 Gold; you have 30';
  quote = { acceptable: false, gold: 0, affordable: true };
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
  click('answer-open');
  expect($('answer-blocked')!.textContent).toBe('Can’t accept now: Accepting this offer costs 40 Gold; you have 30.');
  expect(primaries()).toEqual(['answer-counter']);
  click('answer-counter');
  more('deal-you-give', '10 Gold less');
  expect($('deal-verdict')!.textContent).toContain('You can’t accept it now either.');
  expect(primaries()).toEqual([]);
});
