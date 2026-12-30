// @vitest-environment happy-dom
// Allies defend each other and are called to each other's wars, in the diplomacy panel: the wars an
// Alliance would bring you into, the allies who defend or are asked on a declaration, the call to
// arms card, and a Peace that leaves the offerer's ally at war.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient } from '../test/fixtureEngine';
import { meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { DiplomacyPanel } from './DiplomacyPanel';
import { SeatBar } from './SeatBar';
import { ThisTurnSheet } from '../mobile/sheets/ThisTurnSheet';
import { EmpirePage } from '../mobile/pages/race/EmpirePage';
import { OfferSheet } from '../mobile/pages/race/OfferSheet';
import { RacePage } from '../mobile/pages/race/RacePage';
import { PeaceTalks } from '../negotiation/PeaceTalks';
import { incomingCalls, incomingOffers, joinLapse, proposalCounterparty, withLocalDiplomacy } from '../diplomacy';
import { callLines, callOutlook, endingText } from '../diplomacyTerms';
import { contextFromViews, formatEvent } from '../format';
import { describeOrder } from '../orders';
import { empireOfPlayer, empireTitle } from '../empires';
import { possessiveName, upperFirst, verbFor } from '../plural';
import { withThe } from '../resources';
import { pendingDecisions } from '../turnFlow';
import type { Order, PlayerView } from '../types';

let container: HTMLDivElement, root: Root, client: FixtureClient;
// Players: 0 Ada and 1 Bo (team 0), 2 (team 1), 3 (team 2), 4 (team 3), ...
beforeEach(async () => {
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  const s = client.debugState();
  meetAll(s);
  for (const p of s.players) p.gold = 1000;
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });

function show(view: PlayerView, extra: Partial<ReturnType<typeof useGame.getState>> = {}) {
  act(() => { useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: true, ...extra }); });
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
}
/** The deal table for `kind` with `team`, where an offer's consequences are listed before you send it. */
function dealTable(team: number, kind: 'Alliance' | 'Peace') {
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team, kind } }));
  return container.querySelector('[data-testid=deal-table]')!;
}
/** Open offer or call `id` from its row and return the table that answers it. */
function answer(id: number): HTMLElement {
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'offer', id } }));
  return container.querySelector<HTMLElement>('[data-testid=peace-talks]')!;
}
const relation = (a: number, b: number) => client.debugState().diplomacy!.relations.find((r) => r.a === Math.min(a, b) && r.b === Math.max(a, b))!;

it('lists the ally who would join the war you are defending', () => {
  Object.assign(relation(0, 2), { state: 'War', war_id: 1, declarers: [2], effective_turn: 2 });
  client.debugState().diplomacy!.next_war_id = 1;
  show(client.view(0), { diplomacyTeam: 1 });
  const joins = client.view(0).diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === 1 && a.order.kind === 'Alliance')!.new_wars;
  expect(joins).toEqual([{ team: 1, enemy: 2 }]);
  const table = dealTable(1, 'Alliance');
  expect(table.textContent).toMatch(/would join your war against/);
  expect(table.textContent).not.toMatch(/You would join the war/);
});

it('says which war you would join before you sign', () => {
  Object.assign(relation(1, 2), { state: 'War', war_id: 1, declarers: [2], effective_turn: 2 });
  client.debugState().diplomacy!.next_war_id = 1;
  show(client.view(0), { diplomacyTeam: 1 });
  // Beside their answer, before the button that sends it.
  expect(dealTable(1, 'Alliance').querySelector('.nt-foot [data-testid=join-war]')!.textContent).toMatch(/^Joins you to the war against/);
  const joins = client.view(0).diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === 1 && a.order.kind === 'Alliance')!.new_wars;
  expect(joins).toEqual([{ team: 0, enemy: 2 }]);
});

it('says each ally may decline when two allies are called', () => {
  for (const team of [1, 3]) Object.assign(relation(0, team), { state: 'Alliance', security: { id: team, started_turn: 1, protected_until: 11 }, effective_turn: 1 });
  client.debugState().diplomacy!.next_treaty_id = 3;
  show(client.view(0), { diplomacyTeam: 2 });
  expect(container.querySelector('.empire-detail')!.textContent).toContain('your allies, would be asked to join this war. Each may decline.');
});

it('says which allies defend a declaration\'s target and which of yours are asked to join', () => {
  Object.assign(relation(0, 1), { state: 'Alliance', security: { id: 1, started_turn: 1, protected_until: 11 }, effective_turn: 1 });
  Object.assign(relation(2, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 }, effective_turn: 1 });
  client.debugState().diplomacy!.next_treaty_id = 2;
  show(client.view(0), { diplomacyTeam: 2 });
  const text = container.querySelector('.empire-detail')!.textContent!;
  expect(text).toMatch(/would defend them and be at War with you at once/);
  expect(text).toMatch(/your ally, would be asked to join this war\. They may decline\./);
});

/** Team 1 (player 2) is allied with us (team 0) and at war with team 2 (player 3): a call to arms for us. */
function callToArms() {
  const d = client.debugState().diplomacy!;
  Object.assign(relation(0, 1), { state: 'Alliance', security: { id: 1, started_turn: 1, protected_until: 11 }, effective_turn: 1 });
  Object.assign(relation(1, 2), { state: 'War', war_id: 1, declarers: [1], effective_turn: 2 });
  d.next_treaty_id = 1; d.next_war_id = 1; d.next_proposal_id = 5;
  d.calls = [{ id: 5, team: 0, ally: 1, target: 2, created_turn: client.view(0).turn, respond_by: client.view(0).turn + 1, alliance_version: relation(0, 1).version, war_version: relation(1, 2).version }];
}

it('shows a call to arms as one decision: Join is the primary action, Decline sits beside it and keeps the Alliance', () => {
  callToArms();
  const v = client.view(0);
  show(v);
  const card = answer(5);
  expect(card.querySelector('h1')!.textContent).toMatch(/calls you to war with .*[^.]$/);
  expect(card.textContent).toContain('Declining keeps your Alliance');
  // Said once: no second line that declining is safe.
  expect(card.querySelector('.nt-terms-list')!.textContent!.match(/Declining/g)).toHaveLength(1);
  const buttons = [...card.querySelectorAll<HTMLButtonElement>('.nt-acts button')];
  expect(buttons.map((b) => b.textContent)).toEqual([expect.stringMatching(/^Join .+ war/), expect.stringMatching(/^Decline/), 'Decide later']);
  expect(buttons.filter((b) => b.classList.contains('primary'))).toHaveLength(1);
  expect(buttons[0].classList.contains('primary')).toBe(true);
  // It is a decision to make before ending the turn.
  expect(pendingDecisions(v, [], []).filter((d) => d.kind === 'diplomacy').map((d) => d.id)).toEqual([5]);
});

it('Join queues the answer; Decline queues a decline; either settles the decision', () => {
  callToArms();
  show(client.view(0));
  const press = (id: string) => { const card = answer(5); act(() => card.querySelector<HTMLButtonElement>(`[data-testid=${id}]`)!.click()); };
  press('answer-accept');
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 5, accept: true }]);
  expect(pendingDecisions(client.view(0), useGame.getState().orders[0], []).filter((d) => d.kind === 'diplomacy')).toEqual([]);
  act(() => { useGame.setState({ orders: [[]], diplomacyOpen: true }); });
  press('answer-decline');
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 5, accept: false }]);
});

it.each([
  { type: 'BreakTreaty', with: 1, agreement: 'Security' },
  { type: 'DeclareWar', against: 1, breach: true },
  { type: 'DeclareWar', against: 2, breach: false },
] as Order[])('a queued %j ends the call: it asks for no reply', (order) => {
  callToArms();
  const v = client.view(0);
  show(v, { orders: [[order]] });
  const row = container.querySelector('.answer-row')!;
  expect(row.textContent).toContain('You don’t need to reply');
  expect(row.querySelector('button')).toBeNull();
  // Opened anyway (Undo of an answer), there is no Join, by button or by key.
  const card = answer(5);
  expect(card.querySelector('[data-testid=answer-accept]')).toBeNull();
  expect(pendingDecisions(v, [order]).some((d) => d.kind === 'diplomacy')).toBe(false);
  expect(pendingDecisions(v, [order], [{ index: 0, message: 'Invalid' }])).toContainEqual(expect.objectContaining({ kind: 'diplomacy', id: 5 }));
  act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'a', bubbles: true, cancelable: true })); });
  expect(useGame.getState().orders[0]).toEqual([order]);
  act(() => card.querySelector<HTMLButtonElement>('[data-testid=answer-decline]')!.click());
  expect(useGame.getState().orders[0]).toEqual([order, { type: 'RespondToProposal', proposal: 5, accept: false }]);
});

it('warns before leaving after Join, and canceling the exit restores Join', () => {
  callToArms();
  const join: Order = { type: 'RespondToProposal', proposal: 5, accept: true };
  show(client.view(0), { diplomacyTeam: 1, orders: [[join]] });
  const leave = container.querySelector<HTMLButtonElement>('button[aria-label="Leave the Alliance"]')!;
  const row = leave.closest('.diplomacy-action')!;
  expect(row.textContent).toMatch(/queued order to join .+ won’t happen/);
  act(() => leave.click());
  expect(container.querySelector('.answer-row .diplomacy-queued')!.textContent).toContain('won’t happen');
  expect(container.querySelector('.answer-row .diplomacy-queued-check')).toBeNull();
  act(() => row.querySelector<HTMLButtonElement>('.diplomacy-queued button')!.click());
  expect(useGame.getState().orders[0]).toEqual([join]);
  expect(container.querySelector('.answer-row .diplomacy-queued')!.textContent).toContain('when you end the turn');
});

it('keeps the other call on the same target answerable and previews the first join by call ID', () => {
  callToArms();
  const d = client.debugState().diplomacy!;
  Object.assign(relation(0, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 } });
  Object.assign(relation(2, 3), { state: 'War', war_id: 2, declarers: [3] });
  d.next_treaty_id = 2; d.next_war_id = 2; d.next_proposal_id = 6;
  d.calls!.push({ ...d.calls![0], id: 6, ally: 3, alliance_version: relation(0, 3).version, war_version: relation(2, 3).version });
  const join: Order = { type: 'RespondToProposal', proposal: 6, accept: true };
  const v = client.view(0);
  show(v, { orders: [[join]] });
  expect(pendingDecisions(v, [join]).filter((d) => d.kind === 'diplomacy')).toMatchObject([{ id: 5 }]);
  const first = answer(5);
  expect(first.textContent).toContain('You already plan to join');
  expect(first.querySelector('[data-testid=answer-decline]')).not.toBeNull();
  // The war comes either way: Join is still there, but it is not the filled button.
  expect(first.querySelector('[data-testid=answer-accept]')!.classList.contains('primary')).toBe(false);
  act(() => { document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'a', bubbles: true, cancelable: true })); });
  expect(useGame.getState().orders[0]).toEqual([join, { ...join, proposal: 5 }]);
  act(() => useGame.setState({ diplomacyOpen: true }));
  expect(container.querySelector('[aria-labelledby="offer-6"] .diplomacy-queued')!.textContent).toContain('won’t happen');
});

it('a call that an earlier Join settles asks for no answer: it leaves the decisions, offers no Join, and the phone shows a note', () => {
  callToArms();
  const d = client.debugState().diplomacy!;
  Object.assign(client.debugState().setup, { deals: true });
  Object.assign(relation(0, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 } });
  Object.assign(relation(2, 3), { state: 'War', war_id: 2, declarers: [3] });
  d.next_treaty_id = 2; d.next_war_id = 2; d.next_proposal_id = 6;
  d.calls!.push({ ...d.calls![0], id: 6, ally: 3, alliance_version: relation(0, 3).version, war_version: relation(2, 3).version });
  const v = client.view(0);
  const reply = (accept: boolean): Order => ({ type: 'RespondToProposal', proposal: 5, accept });
  const section = (id: number) => container.querySelector(`[aria-labelledby="offer-${id}"]`)!.closest('.diplo-inbox-section')!.getAttribute('aria-label');
  const asked = (orders: Order[]) => pendingDecisions(v, orders).filter((x) => x.kind === 'diplomacy').map((x) => x.id);
  show(v, { orders: [[reply(true)]] });
  expect(asked([reply(true)])).toEqual([]);
  expect([section(5), section(6)]).toEqual(['Your answer', 'No reply needed']);
  const later = container.querySelector('[aria-labelledby="offer-6"]')!;
  expect(later.textContent).toMatch(/You already plan to join .+ war on .+\. You don’t need to reply\./);
  expect(later.querySelector('button')).toBeNull();
  // The answered call no longer says what happens without an answer.
  expect(container.querySelector('[aria-labelledby="offer-5"]')!.textContent).not.toContain('If you don’t answer');
  act(() => root.render(<><OfferSheet view={v} id={6} onClose={() => {}} onCounter={() => {}} /><EmpirePage view={v} team={3} onBack={() => {}} onAnswer={() => {}} /></>));
  expect(container.querySelector('[data-testid=offer-accept]')).toBeNull();
  expect(container.querySelector('[data-testid=empire-call-ended]')!.textContent).toMatch(/You already plan to join .+\. You don’t need to reply\.$/);
  // With both Joins queued, the first still brings the war and says so; a decline of the settled call adds no promise.
  const text = (id: number) => container.querySelector(`[aria-labelledby="offer-${id}"]`)!.textContent, table = () => answer(5).textContent;
  show(v, { orders: [[reply(true), { ...reply(true), proposal: 6 } as Order]] });
  expect(table()).toContain('Joining puts you at War with');
  expect(table()).not.toMatch(/already plan|your Peace with/);
  show(v, { orders: [[reply(true), { ...reply(false), proposal: 6 } as Order]] });
  expect(text(6)).toContain('You already plan to join');
  expect(text(6)).not.toMatch(/takes effect first|need to reply/);
  // Declining the first asks about the second again.
  show(v, { orders: [[reply(false)]] });
  expect(asked([reply(false)])).toEqual([6]);
  expect(section(6)).toBe('Needs your decision');
});

it('the card and the phone sheet say the same: the target\'s ally you would also fight, and no Peace kept once you join another call', () => {
  callToArms();
  const d = client.debugState().diplomacy!;
  Object.assign(relation(0, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 } });
  Object.assign(relation(2, 3), { state: 'War', war_id: 2, declarers: [3] });
  Object.assign(relation(2, 4), { state: 'Alliance', security: { id: 3, started_turn: 1, protected_until: 11 } });
  d.next_treaty_id = 3; d.next_war_id = 2; d.next_proposal_id = 6;
  d.calls!.push({ ...d.calls![0], id: 6, ally: 3, alliance_version: relation(0, 3).version, war_version: relation(2, 3).version });
  const v = client.view(0);
  const target = withThe(empireTitle(v, 2)), ally = withThe(empireTitle(v, 1));
  const terms = (orders: Order[]) => {
    show(v, { orders: [orders] });
    const card = [...answer(5).querySelectorAll('.for-you-line')].map((li) => li.lastElementChild!.textContent);
    act(() => root.render(<OfferSheet view={v} id={5} onClose={() => {}} onCounter={() => {}} />));
    const sheet = [...container.querySelectorAll('.m-offer-terms li')].map((li) => li.textContent!.replace(/^[+−](Gain|Cost): /, ''));
    expect(sheet).toEqual(card);
    return sheet;
  };
  const before = terms([]);
  expect(before).toHaveLength(3);
  expect(before[0]).toMatch(/^Joining puts you at War with /);
  const accept = () => container.querySelector('[data-testid=offer-accept]')!.classList.contains('pri'), when = () => container.querySelector('.m-offer-when')!.textContent;
  expect([accept(), when()]).toEqual([true, `Takes effect when you end the turn · answer by turn ${v.turn + 1}`]);
  expect(before[1]).toBe(`${upperFirst(withThe(empireTitle(v, 4)))}, an ally of ${target}, would be at War with you too`);
  expect(before[2]).toBe(`Declining keeps your Alliance with ${ally} and your Peace with ${target}`);
  // The other Join brings that War, so it is no cost of this one.
  expect(terms([{ type: 'RespondToProposal', proposal: 6, accept: true }])).toEqual([before[1], `Declining keeps your Alliance with ${ally}`]);
  // The sheet says why, as the card does.
  expect(container.querySelector('[data-testid=offer-outlook]')!.textContent).toMatch(/^You already plan to join .+ war on .+\.$/);
  expect([accept(), when()]).toEqual([false, `Answer by turn ${v.turn + 1}`]);
});

it('an offer your queued War ends asks for no answer', () => {
  const d = client.debugState().diplomacy!;
  d.next_proposal_id = 6;
  d.proposals = [{ id: 5, kind: 'Alliance', from: 2, to: 0, proposer: 3, created_turn: 1, respond_by: 4, relation_version: relation(0, 2).version, consents: [2] }];
  const v = client.view(0);
  const asks = (orders: Order[]) => { show(v, { orders: [orders] }); return !!container.querySelector('[aria-labelledby="offer-5"] [data-testid=answer-open]'); };
  expect(asks([])).toBe(true);
  expect(asks([{ type: 'DeclareWar', against: 2, breach: false }])).toBe(false);
  expect(container.querySelector('[aria-labelledby="offer-5"]')!.textContent).toContain('Ended by your War on');
});

it.each([
  { type: 'BreakTreaty', with: 1, agreement: 'Security' },
  { type: 'DeclareWar', against: 2, breach: false },
] as Order[])('on the phone, a queued %j ends the call: no Join, and the same reason as the card', (order) => {
  callToArms();
  const v = client.view(0);
  const sheet = (orders: Order[]) => {
    show(v, { orders: [orders] });
    const why = container.querySelector('.answer-row p[role=status]')!.textContent;
    act(() => root.render(<OfferSheet view={v} id={5} onClose={() => {}} onCounter={() => {}} />));
    expect(container.querySelector('[data-testid=offer-outlook]')!.textContent).toBe(why);
    expect(container.querySelector('[data-testid=offer-accept]')).toBeNull();
    expect(container.querySelector('.m-offer-terms')).toBeNull();
    return why;
  };
  expect(sheet([order])).toContain('You don’t need to reply');
  expect(container.querySelector('[data-testid=offer-decline]')).not.toBeNull();
  expect(sheet([order, { type: 'RespondToProposal', proposal: 5, accept: false }])).toContain('Your decline takes effect first');
  sheet([order, { type: 'RespondToProposal', proposal: 5, accept: true }]);
  expect(container.querySelector('[data-testid=offer-queued]')!.textContent).toContain('won’t happen');
});

it.each([
  { type: 'BreakTreaty', with: 1, agreement: 'Security' },
  { type: 'DeclareWar', against: 2, breach: false },
] as Order[])('a call that a queued %j ends asks for no answer: the phone shows a note, the panel lists it apart', (order) => {
  callToArms();
  Object.assign(client.debugState().setup, { deals: true });
  const v = client.view(0);
  const sections = () => [...container.querySelectorAll('.diplo-inbox-section')].map((el) => [el.getAttribute('aria-label'), el.querySelectorAll('.answer-row').length]);
  const phone = () => act(() => root.render(<>
    <EmpirePage view={v} team={1} onBack={() => {}} onAnswer={() => {}} />
    <RacePage view={v} tab="deals" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />
  </>));
  const has = (id: string) => !!container.querySelector(`[data-testid=${id}]`);
  show(v);
  expect(sections()).toEqual([['Needs your decision', 1]]);
  phone();
  expect([has('empire-answer'), has('deals-offer'), has('empire-call-ended'), has('deals-call-ended')]).toEqual([true, true, false, false]);
  show(v, { orders: [[order]] });
  expect(sections()).toEqual([['No reply needed', 1]]);
  phone();
  expect([has('empire-answer'), has('deals-offer')]).toEqual([false, false]);
  for (const id of ['empire-call-ended', 'deals-call-ended'])
    expect(container.querySelector(`[data-testid=${id}]`)!.textContent).toMatch(/ you to war with .+\. Your .+ before you can join\. You don’t need to reply\.$/);
  // Undoing the plan asks again.
  show(v, { orders: [[]] });
  expect(sections()).toEqual([['Needs your decision', 1]]);
});

it('an offer that your queued War ends asks for no answer on the phone, and nothing there can replace the War', () => {
  callToArms();
  Object.assign(client.debugState().setup, { deals: true });
  client.debugState().diplomacy!.proposals = [{ id: 9, kind: 'OpenBorders', from: 2, to: 0, proposer: 2, created_turn: 1, respond_by: 9, relation_version: 0, gold: 0 }];
  const v = client.view(0);
  const phone = (orders: Order[]) => {
    show(v, { orders: [orders] });
    act(() => root.render(<>
      <OfferSheet view={v} id={9} onClose={() => {}} onCounter={() => {}} />
      <EmpirePage view={v} team={2} onBack={() => {}} onAnswer={() => {}} />
      <RacePage view={v} tab="deals" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />
    </>));
  };
  const get = (id: string) => container.querySelector(`[data-testid=${id}]`);
  phone([]);
  expect(['empire-answer', 'offer-accept', 'offer-decline'].map((id) => !!get(id))).toEqual([true, true, true]);
  expect(get('empire-offer-ended') ?? get('deals-offer-ended')).toBeNull();
  phone([{ type: 'DeclareWar', against: 2, breach: false }]);
  expect(['empire-answer', 'offer-accept', 'offer-decline'].map((id) => !!get(id))).toEqual([false, false, false]);
  for (const id of ['empire-offer-ended', 'deals-offer-ended'])
    expect(get(id)!.textContent).toMatch(/ offers? Open Borders\. Ended by your War on .+\. You don’t need to reply\.$/);
  expect(get('offer-outlook')!.textContent).toMatch(/^Ended by your War on .+\. You don’t need to reply\.$/);
  // The dock doesn't claim an answer is on its way.
  expect(get('make-deal-why')?.textContent ?? '').not.toContain('your answer');
});

it('on the phone, a queued Join that your own plans already settle says so on every page that lists it', () => {
  callToArms();
  Object.assign(client.debugState().setup, { deals: true });
  const v = client.view(0);
  const join: Order = { type: 'RespondToProposal', proposal: 5, accept: true };
  const lines = (orders: Order[]) => {
    show(v, { orders: [orders] });
    act(() => root.render(<>
      <OfferSheet view={v} id={5} onClose={() => {}} onCounter={() => {}} />
      <EmpirePage view={v} team={1} onBack={() => {}} onAnswer={() => {}} />
      <RacePage view={v} tab="deals" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />
    </>));
    return ['offer-queued', 'empire-answered', 'deals-answered'].map((id) => container.querySelector(`[data-testid=${id}]`)!.textContent!.match(/: (.+)Cancel$/)?.[1]);
  };
  expect(new Set(lines([join]))).toEqual(new Set(['when you end the turn']));
  expect(container.querySelector('.m-vr-check.off')).toBeNull();
  const why = /^won’t happen\. Your Alliance with .+ ends before you can join\.$/;
  expect(lines([{ type: 'BreakTreaty', with: 1, agreement: 'Security' }, join])).toEqual(['won’t happen.', expect.stringMatching(why), expect.stringMatching(why)]);
  // No green check beside an order that will do nothing.
  expect(container.querySelectorAll('.m-vr-check.off')).toHaveLength(3);
  // The war can start all the same: the pages say so.
  expect(lines([{ type: 'DeclareWar', against: 2, breach: false }, join])[1]).toMatch(/^won’t happen\. Your declaration starts the war with .+ before you can join\.$/);
  // Two calls on one target: the later Join does nothing, because of the first.
  const d = client.debugState().diplomacy!;
  Object.assign(relation(0, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 } });
  Object.assign(relation(2, 3), { state: 'War', war_id: 2, declarers: [3] });
  d.next_treaty_id = 2; d.next_war_id = 2; d.next_proposal_id = 6;
  d.calls!.push({ ...d.calls![0], id: 6, ally: 3, alliance_version: relation(0, 3).version, war_version: relation(2, 3).version });
  const two = client.view(0);
  show(two, { orders: [[join, { ...join, proposal: 6 }]] });
  act(() => root.render(<RacePage view={two} tab="deals" onTab={() => {}} onClose={() => {}} onAnswer={() => {}} />));
  expect([...container.querySelectorAll('[data-testid=deals-answered]')].map((el) => el.textContent)).toEqual([
    expect.stringContaining('when you end the turn'), expect.stringMatching(/won’t happen\. You already plan to join .+ war on .+\.Cancel$/)]);
  // Joining adds nothing then, so the later call's page lists no War as its cost.
  const costs = (orders: Order[]) => callLines(two.diplomacy.calls![1], two, withLocalDiplomacy(two, [0], [orders])).filter((l) => l.tone === 'cost').length;
  expect([costs([]), costs([join])]).toEqual([1, 0]);
  // The turn's list of orders agrees with the pages.
  const later: Order = { ...join, proposal: 6 }, war: Order = { type: 'DeclareWar', against: 2, breach: false };
  const row = (o: Order, orders: Order[]) => describeOrder(o, withLocalDiplomacy(two, [0], [orders]), orders).split(' · ')[1];
  const starts = `at War from turn ${two.turn + 1}`, leave: Order = { type: 'BreakTreaty', with: 1, agreement: 'Security' };
  expect([row(join, [join, later]), row(later, [join, later]), row(later, [later]), row(join, [war, join]), row(join, [leave, join])])
    .toEqual([starts, expect.stringMatching(/^won’t happen, you join .+ war first$/), starts, 'won’t happen, you declare War first', 'won’t happen, your Alliance ends first']);
});

it('weighs a queued Join against a teammate’s plans in every list, and skips a refused order', () => {
  callToArms();
  const join: Order = { type: 'RespondToProposal', proposal: 5, accept: true }, war: Order = { type: 'DeclareWar', against: 2, breach: false };
  const views = [client.view(0), client.view(1)], refused = [{ index: 0, message: 'Invalid' }];
  // The row's words, after a "!" when it carries the alert mark.
  const row = (selector: string) => { const el = [...container.querySelectorAll(selector)].find((x) => /Join .+ war on/.test(x.textContent!))!; return `${el.querySelector('.ui-mark') ? '!' : ''}${el.textContent}`; };
  const lists = (orders: Order[][], errors: { index: number; message: string }[][] = [[], []]) => {
    show(views[0], { views, humans: [0, 1], ready: [false, false], orders, errors });
    act(() => root.render(<><DiplomacyPanel /><SeatBar /></>));
    const desktop = row(orders[0].includes(join) ? '.order-item' : '.diplo-stage p');
    act(() => root.render(<ThisTurnSheet onClose={() => {}} />));
    act(() => container.querySelector<HTMLButtonElement>('.m-orders > button')?.click());
    return orders[0].includes(join) ? [desktop, row('.m-order-list li')] : [desktop];
  };
  const starts = expect.stringMatching(new RegExp(`^[^!].*at War from turn ${views[0].turn + 1}`)), lapses = (why: string) => expect.stringMatching(new RegExp(`^!.*won’t happen, ${why}`));
  const mate = withThe(empireOfPlayer(views[0], 1));
  expect(lists([[join], []])).toEqual([starts, starts]);
  const theirs = `${mate} ${verbFor(mate, 'declare')} War first`;
  expect(lists([[join], [war]])).toEqual([lapses(theirs), lapses(theirs)]);
  // The pages name whose plan it is too.
  const page = (orders: Order[][]) => { const f = withLocalDiplomacy(views[0], [0, 1], orders); return callOutlook(incomingCalls(f)[0], views[0], f, false).why; };
  expect(page([[join], [war]])).toContain(`${upperFirst(possessiveName(mate))} declaration`);
  expect(page([[war, join], []])).toMatch(/^Your declaration/);
  expect(lists([[join], [war]], [[], refused])).toEqual([starts, starts]);
  expect(lists([[], [join]])).toEqual([starts]);
  expect(lists([[war], [join]])).toEqual([lapses('you declare War first')]);
});

it('the phone’s closed orders row doesn’t promise a Join that won’t happen', () => {
  callToArms();
  const join: Order = { type: 'RespondToProposal', proposal: 5, accept: true }, war: Order = { type: 'DeclareWar', against: 2, breach: false };
  const views = [client.view(0), client.view(1)];
  const closed = (mine: Order[], theirs: Order[]) => {
    show(views[0], { views, humans: [0, 1], ready: [false, false], orders: [mine, theirs], errors: [[], []] });
    act(() => root.render(<ThisTurnSheet onClose={() => {}} />));
    return container.querySelector('.m-orders small')!.textContent;
  };
  expect(closed([join], [])).toBe('Carried out when the turn ends');
  expect(closed([join], [war])).toBe('Won’t happen');
  expect(closed([war, join], [])).toBe('1 won’t happen');
  const d = client.debugState().diplomacy!;
  Object.assign(relation(0, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 } });
  Object.assign(relation(2, 3), { state: 'War', war_id: 2, declarers: [3] });
  d.next_treaty_id = 2; d.next_war_id = 2; d.next_proposal_id = 7;
  d.calls!.push({ ...d.calls![0], id: 6, ally: 3, alliance_version: relation(0, 3).version, war_version: relation(2, 3).version });
  views.splice(0, 2, client.view(0), client.view(1));
  expect(closed([join, { ...join, proposal: 6 }], [war])).toBe('None will happen');
});

it('names the teammate leaving the Alliance in the call, queued Join and ended offer', () => {
  callToArms();
  const exit: Order = { type: 'BreakTreaty', with: 1, agreement: 'Security' };
  const views = [client.view(0), client.view(1)], orders = [[], [exit]];
  show(views[0], { views, humans: [0, 1], orders, errors: [[], []], ready: [false, false] });
  const planned = withLocalDiplomacy(views[0], [0, 1], orders);
  expect(container.querySelector('.answer-row')!.textContent).toContain('Byzantium leaves the Alliance with');
  expect(joinLapse(planned, incomingCalls(planned)[0])).toBe('Byzantium leaves the Alliance first');
  expect(endingText(exit, 'Rome', 'the Mongols')).toBe('The Mongols leave the Alliance with Rome');
  expect(endingText(exit, 'Rome', null)).toBe('Ended by leaving the Alliance with Rome');
});

it('names the teammate whose War ends an offer', () => {
  const war: Order = { type: 'DeclareWar', against: 2, breach: false };
  expect(endingText(war, 'Rome', null)).toBe('Ended by your War on Rome');
  expect(endingText(war, 'Rome', 'the Mongols')).toBe('Ended by the Mongols’ War on Rome');
});

it('promises no Peace with a target that would defend against a war you already plan', () => {
  callToArms();
  const d = client.debugState().diplomacy!;
  Object.assign(relation(0, 3), { state: 'Alliance', security: { id: 2, started_turn: 1, protected_until: 11 } });
  Object.assign(relation(3, 4), { state: 'War', war_id: 2, declarers: [3] });
  Object.assign(relation(2, 4), { state: 'Alliance', security: { id: 3, started_turn: 1, protected_until: 11 } });
  d.next_treaty_id = 3; d.next_war_id = 2; d.next_proposal_id = 6;
  d.calls!.push({ ...d.calls![0], id: 6, ally: 3, target: 4, alliance_version: relation(0, 3).version, war_version: relation(3, 4).version });
  const v = client.view(0);
  const keeps = (orders: Order[]) => {
    show(v, { orders: [orders] });
    return [...answer(5).querySelectorAll('.for-you-line')].at(-1)!.textContent;
  };
  expect(keeps([])).toContain('and your Peace with');
  expect(keeps([{ type: 'RespondToProposal', proposal: 6, accept: false }])).toContain('and your Peace with');
  expect(keeps([{ type: 'RespondToProposal', proposal: 6, accept: true }])).not.toContain('Peace');
  const card = () => answer(5);
  expect(card().textContent).toMatch(/Your plan to join .+ war on .+ also puts you at War with .+\./);
  // So does accepting an Alliance with an empire the target attacked.
  d.proposals = [{ id: 7, kind: 'Alliance', from: 5, to: 0, proposer: 6, created_turn: 1, respond_by: 4, relation_version: relation(0, 5).version, consents: [5] }];
  Object.assign(relation(2, 5), { state: 'War', war_id: 3, declarers: [2] });
  d.next_war_id = 3; d.next_proposal_id = 8;
  const allied = client.view(0);
  const accept: Order = { type: 'RespondToProposal', proposal: 7, accept: true };
  expect(allied.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.proposal === 7 && a.order.accept)?.new_wars).toContainEqual({ team: 0, enemy: 2 });
  show(allied, { orders: [[accept]] });
  expect([...card().querySelectorAll('.for-you-line')].at(-1)!.textContent).not.toContain('Peace');
  // Declaring that war yourself brings the target in before a Join could, so the call ends.
  const declare: Order = { type: 'DeclareWar', against: 4, breach: false };
  show(v, { orders: [[declare]] });
  expect(card().textContent).toMatch(/Your declaration puts you at War with .+ before you can join\. You don’t need to reply\./);
  expect(card().querySelector('[data-testid=answer-accept]')).toBeNull();
  expect(pendingDecisions(v, [declare]).filter((d) => d.kind === 'diplomacy').map((d) => d.id)).not.toContain(5);
});

it('an incoming Peace ends one war and names the offerers allied war that continues', () => {
  Object.assign(relation(2, 3), { state: 'Alliance', security: { id: 1, started_turn: 1, protected_until: 11 }, effective_turn: 1 });
  for (const [a, b] of [[0, 2], [0, 3]]) Object.assign(relation(a, b), { state: 'War', war_id: 1, declarers: [b], effective_turn: 2 });
  const d = client.debugState().diplomacy!;
  d.next_treaty_id = 1; d.next_war_id = 1;
  d.proposals = [{ id: 5, kind: 'Peace', from: 2, to: 0, proposer: 3, created_turn: 1, respond_by: 4, relation_version: relation(0, 2).version, consents: [2] }];
  const v = client.view(0);
  expect(v.diplomacy.proposals[0].needs).toEqual([0]);
  expect(v.diplomacy.proposals[0].required_teams).toEqual([0, 2]);
  expect(incomingOffers(v)).toHaveLength(1);
  expect(proposalCounterparty(v, v.diplomacy.proposals[0], 0)).toBe(2);
  show(v);
  const card = answer(5).textContent!;
  expect(card).toContain('offer Peace');
  expect(card).toMatch(/Your war with .+ continues/);
  // Accepting is queued like any answer.
  const accept = container.querySelector<HTMLButtonElement>('[data-testid=answer-accept]')!;
  expect(accept.disabled).toBe(false);
  act(() => accept.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 5, accept: true }]);
});

it.each([0, 2])('Peace omits eliminated enemies of signer %i from the offer, responses and report', (signer) => {
  for (const [a, b] of [[0, 2], [signer, 1], [signer, 3]]) relation(a, b).state = 'War';
  client.debugState().diplomacy!.proposals = [{ id: 5, kind: 'Peace', from: 2, to: 0, proposer: 3,
    created_turn: 1, respond_by: 4, relation_version: relation(0, 2).version, consents: [2] }];
  const v = client.view(0);
  v.players.find((p) => p.team === 1)!.alive = false;
  const proposal = v.diplomacy.proposals[0];
  const live = signer === 0 ? `Your war with ${withThe(empireTitle(v, 3))} continues.`
    : `The war between ${withThe(empireTitle(v, 2))} and ${withThe(empireTitle(v, 3))} continues.`;
  show(v);
  const signed = formatEvent({ type: 'ProposalAccepted', proposal, effective_turn: 2 }, contextFromViews(null, v));
  for (const text of [
    answer(5).textContent!,
    ...[true, false].map((accept) => describeOrder({ type: 'RespondToProposal', proposal: 5, accept }, v)),
  ]) {
    expect(text).toContain(live);
    expect(text).not.toContain(empireTitle(v, 1));
  }
  expect(signed.details.join(' ')).toContain(live);
  expect(signed.details.join(' ')).not.toContain(empireTitle(v, 1));
});

it('names the allied enemy on an outgoing Peace action', () => {
  Object.assign(relation(2, 3), { state: 'Alliance', security: { id: 1, started_turn: 1, protected_until: 11 }, effective_turn: 1 });
  for (const [a, b] of [[0, 2], [0, 3]]) Object.assign(relation(a, b), { state: 'War', war_id: 1, declarers: [b], effective_turn: 2 });
  client.debugState().diplomacy!.next_treaty_id = 1;
  client.debugState().diplomacy!.next_war_id = 1;
  const view = client.view(0);
  expect(view.diplomacy.actions.some((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === 2)).toBe(true);
  show(view, { diplomacyTeam: 2 });
  const text = dealTable(2, 'Peace').textContent!;
  expect(text).toMatch(/Peace with .+: ends only your war with/);
  expect(text).toMatch(/Your war with .+ continues/);
});

it('an Alliance offer from an empire at Peace prints no Peace rule', () => {
  const d = client.debugState().diplomacy!;
  expect(relation(0, 2).state).toBe('Peace');
  d.next_treaty_id = 1;
  d.proposals = [{ id: 7, kind: 'Alliance', from: 2, to: 0, proposer: 3, created_turn: 1, respond_by: 4, relation_version: relation(0, 2).version, consents: [2] }];
  const v = client.view(0);
  expect(incomingOffers(v)).toHaveLength(1);
  show(v);
  const card = answer(7).textContent!;
  expect(card).toContain('Alliance');
  expect(card).not.toContain('Accepting ends your wars');
  expect(card).not.toContain('Every empire on both sides must agree');
});
