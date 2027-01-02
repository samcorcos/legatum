// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient } from '../test/fixtureEngine';
import { meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { DiplomacySection } from '../test/sections';
import { offerForecast } from '../diplomacyTerms';
import { PeaceTalks } from '../negotiation/PeaceTalks';
import { DeclareWarPrompt } from '../ui/DeclareWarPrompt';
import { SeatBar } from '../ui/SeatBar';
import { VpTrack } from '../ui/VpTrack';
import { TurnReport } from '../ui/TurnReport';
import { contextFromViews, formatEvents } from '../format';
import type { DiplomaticAction, Event, Order, PlayerView } from '../types';
import { playerColor } from '../theme';
import { warLines } from '../diplomacyTerms';
import { allianceTerms } from '../treaties';
import { empireTitle } from '../empires';
import { openPanel, useEmpirePanel } from './empirePanelShown';
import { withThe } from '../resources';
import { offerDecisionLabel } from '../turnFlow';

let container: HTMLDivElement, root: Root;
beforeEach(async () => {
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  meetAll(client.debugState());
  client.debugState().diplomacy!.proposals = [
    { id: 1, kind: 'Alliance', from: 1, to: 0, proposer: 2, created_turn: 1, respond_by: 3, relation_version: 0 },
    { id: 2, kind: 'Alliance', from: 0, to: 2, proposer: 0, created_turn: 1, respond_by: 3, relation_version: 0 },
  ];
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const button = (prefix: string) => [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.startsWith(prefix))!;
/** The full-screen table that answers an offer, opened from its row. */
const card = () => container.querySelector<HTMLElement>('[data-testid=peace-talks]')!;
const open = () => { act(() => root.render(<><VpTrack /><SeatBar /><DiplomacySection /><PeaceTalks /></>)); act(() => container.querySelector<HTMLButtonElement>('[data-testid=answer-open]')!.click()); return card(); };
const tid = (id: string) => container.querySelector<HTMLButtonElement>(`[data-testid=${id}]`)!;
const labelled = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.getAttribute('aria-label') === label);

it('leaves out the AI level in diplomacy and the victory race when every AI plays the same level', () => {
  act(() => root.render(<><VpTrack /><DiplomacySection /></>));
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
  expect(container.querySelectorAll('.empire-pick-level')).toHaveLength(0);
  const tips = [...container.querySelectorAll('.rivals button.rv-row .rv-name')].map((e) => document.getElementById(e.closest('.tip-trigger')?.getAttribute('aria-describedby') ?? '')?.textContent);
  expect(tips).toContain('Click to open Diplomacy.');
});

it('a compact sent-offer action becomes a ready line with a separate Cancel', () => {
  act(() => root.render(<DiplomacySection />));
  const card = container.querySelector('.sent-offer')!;
  const withdraw = [...card.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.startsWith('Withdraw offer'))!;
  expect(withdraw).toBeTruthy();
  act(() => withdraw.click());
  const ready = card.querySelector('[data-testid=diplomacy-queued]')!;
  expect(ready.textContent?.trim()).toBe('Withdraw offer: happens when you end the turn. Cancel');
  expect(withdraw.isConnected).toBe(false);
  expect(document.activeElement).toBe(ready.querySelector('button'));
  act(() => (ready.querySelector('button') as HTMLButtonElement).click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

/** Our view with 120 Gold and +7 net Gold per turn, and the Alliance upkeep. */
function priced(accept: Partial<DiplomaticAction> = {}): PlayerView {
  const view = structuredClone(useGame.getState().views![0]);
  view.economy = { ...view.economy, gold: 120, gold_per_turn: { total: 7, parts: [['Cities', 9], ['Unit upkeep', -2]] } };
  for (const a of view.diplomacy.actions) if (a.order.type === 'RespondToProposal' && a.order.accept) Object.assign(a, { cost: 0, upkeep: 1, blocked_reason: null }, accept);
  return view;
}

type Priced = Pick<DiplomaticAction, 'order' | 'cost'> & Partial<DiplomaticAction>;
/** We are allied with team 1 (no offers pending); its actions are exactly `actions`. */
function allied(protectedUntil: number, actions: Priced[]): PlayerView {
  const view = priced();
  view.diplomacy.proposals = [];
  view.diplomacy.relations = view.diplomacy.relations.map((r) => (r.a === 0 && r.b === 1) || (r.a === 1 && r.b === 0)
    ? { ...r, state: 'Alliance', guarantee_until: 0, security: { id: 1, started_turn: view.turn, protected_until: protectedUntil } } : r);
  const withTeam1 = (o: DiplomaticAction['order']) => ('against' in o && o.against === 1) || ('with' in o && o.with === 1) || ('to' in o && o.to === 1) || ('ally' in o && o.ally === 1);
  view.diplomacy.actions = [
    ...view.diplomacy.actions.filter((a) => !('proposal' in a.order) && !withTeam1(a.order)),
    ...actions.map((a): DiplomaticAction => ({ effective_turn: view.turn + 1, blocked_reason: null, ...a })),
  ];
  return view;
}

it('counts only incoming offers, and an offer is one row whose Answer opens it', () => {
  act(() => root.render(<><VpTrack /><SeatBar /><DiplomacySection /><PeaceTalks /></>));
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
  expect(button('Diplomacy').textContent).toBe('Diplomacy (1)');
  expect(button('Answer offer')).toBeTruthy();
  const row = () => container.querySelector('.answer-row')!;
  expect(row().querySelector('h4')!.textContent).toMatch(/offers an Alliance$/);
  expect(row().textContent).toContain('Answer by turn 3');
  // Answer is the panel's one filled button: Make a deal steps back while an offer waits.
  expect([...container.querySelectorAll('.diplomacy-panel .btn.primary')].map((b) => b.textContent)).toEqual(['Answer']);
  act(() => tid('answer-open').click());
  expect([...card().querySelectorAll('.btn.primary')].map((b) => b.getAttribute('data-testid'))).toEqual(['answer-accept']);
  act(() => tid('answer-accept').click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RespondToProposal', proposal: 1, accept: true });
  expect(button('Answer offer')).toBeUndefined();
  // The badge counts offers still awaiting a response, like the primary action.
  expect(button('Diplomacy').textContent).toBe('Diplomacy');
  // G17: answering the last offer closes the table; a notice confirms it, with Undo.
  expect(useGame.getState()).toMatchObject({ diplomacyTakeover: null });
  expect(useGame.getState().notice?.text).toMatch(/^Alliance from .+ accepted$/);
  // The row is now the answer's ready line.
  expect(row().querySelector('[data-testid=diplomacy-queued]')!.textContent?.trim()).toBe('Accept Alliance: when you end the turn. Cancel');
  expect(row().querySelector('.diplomacy-queued-check')).not.toBeNull();
  expect(row().querySelector('.btn')).toBeNull();
  // The keyboard is not on its Cancel (Enter must not cancel by surprise).
  expect(document.activeElement).not.toBe(button('Cancel'));
  act(() => button('Cancel').click());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(tid('answer-open').classList.contains('primary')).toBe(true);
});

it('Decline closes the table with a notice; Undo restores the offer and opens it again (G17)', async () => {
  const { undoNotice } = await import('../notice');
  open();
  act(() => tid('answer-decline').click());
  expect(useGame.getState().diplomacyTakeover).toBeNull();
  expect(useGame.getState().notice?.text).toMatch(/^Alliance from .+ declined$/);
  expect(button('Answer offer')).toBeUndefined();
  act(() => undoNotice());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState()).toMatchObject({ notice: null, diplomacyTakeover: { mode: 'offer', id: 1 } });
  expect(card()).not.toBeNull();
  // Any other order edit ends the chance to undo from the notice.
  act(() => tid('answer-decline').click());
  act(() => useGame.getState().editOrders((o) => [...o, { type: 'SkipUnit', unit: 999 }]));
  expect(useGame.getState().notice).toBeNull();
});

it('A accepts and D declines while the offer is open; Z undoes while the notice shows (G19)', async () => {
  const { DecisionNotice } = await import('../ui/DecisionNotice');
  const deals = useGame.getState().client as FixtureClient;
  deals.debugState().setup.deals = true;
  useGame.setState({ views: [deals.view(0)] });
  act(() => root.render(<><DiplomacySection /><PeaceTalks /><DecisionNotice /></>));
  const press = (key: string, init: KeyboardEventInit = {}, target: Element = document.body) => {
    const e = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init });
    act(() => { target.dispatchEvent(e); });
    return e;
  };
  // The list answers nothing by key: only an open offer does.
  expect(press('a').defaultPrevented).toBe(false);
  act(() => tid('answer-open').click());
  expect([...card().querySelectorAll('.nt-reply .kbd')].map((k) => k.textContent)).toEqual(['A', 'D']);
  // Modified or typed letters are not answers.
  expect(press('d', { ctrlKey: true }).defaultPrevented).toBe(false);
  const input = container.appendChild(document.createElement('input'));
  expect(press('d', {}, input).defaultPrevented).toBe(false);
  expect(useGame.getState().orders[0]).toEqual([]);
  // While the terms are being changed, a stray letter answers nothing.
  act(() => tid('answer-change').click());
  act(() => tid('deal-kind-OpenBorders').click());
  expect(tid('answer-table').getAttribute('data-editing')).toBe('true');
  press('a'); press('d');
  expect(useGame.getState().orders[0]).toEqual([]);
  act(() => tid('answer-back').click());
  // For a moment their buttons take nothing: the second click of a double click must not answer.
  await new Promise((done) => setTimeout(done, 420));
  expect(press('d').defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 1, accept: false }]);
  expect(container.querySelector('.decision-notice')!.textContent).toMatch(/declined/);
  expect(press('a').defaultPrevented).toBe(false);
  expect(press('z').defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(press('a').defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 1, accept: true }]);
  expect(press('z', { metaKey: true }).defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('answering one of two offers goes straight to the next one', () => {
  const client = useGame.getState().client as FixtureClient;
  client.debugState().diplomacy!.proposals.push({ id: 3, kind: 'OpenBorders', from: 2, to: 0, proposer: 3, created_turn: 1, respond_by: 3, relation_version: 0 });
  useGame.setState({ views: [client.view(0)] });
  open();
  expect(container.querySelectorAll('.answer-row')).toHaveLength(2);
  act(() => tid('answer-decline').click());
  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'offer', id: 3 });
  expect(card().textContent).toContain('Open Borders');
});

it('opens the inbox from a received-offer report line', () => {
  const view = useGame.getState().views![0];
  const event: Event = { type: 'ProposalCreated', proposal: view.diplomacy.proposals[0] };
  useGame.setState({ reportOpen: true, report: { turn: 1, hash: '1', events: [[event]], lines: [formatEvents([event], contextFromViews(null, view))] } });
  act(() => root.render(<TurnReport />));
  expect(container.textContent).toContain('\u00a0· answer\u00a0by\u00a0turn\u00a0');
  act(() => button('Open Diplomacy').click());
  expect(useGame.getState()).toMatchObject({ diplomacyTeam: 1, reportOpen: false });
  expect(useEmpirePanel.getState()).toMatchObject({ beside: true, section: 'Diplomacy' });
});

it('an Alliance offer shows its upkeep as the cost, without a net income line', () => {
  useGame.setState({ views: [priced()] });
  const lines = [...open().querySelectorAll('.nt-terms-list li')];
  expect(lines[0].textContent).toBe('Cost: Upkeep 1 Gold a turn');
  expect(lines[0].classList.contains('cost')).toBe(true);
  // G16: costs are red-ringed medallions first, the gains green rings after them.
  expect(lines[0].querySelector('.rm.bad')).not.toBeNull();
  expect(lines.at(-1)!.querySelector('.rm.good')).not.toBeNull();
  expect(container.textContent).not.toContain('Net income');
  expect(card().textContent).toContain(`Leaving within ${allianceTerms().protectedTurns} turns costs`);
});

it('an active Alliance shows its protected window; leaving early and war on the ally are priced betrayals', () => {
  const view = allied(12, [
    { order: { type: 'BreakTreaty', with: 1, agreement: 'Security' }, cost: 60, betrayal: true },
    { order: { type: 'DeclareWar', against: 1, breach: true }, cost: 60, betrayal: true },
    { order: { type: 'DeclareWar', against: 1, breach: false }, cost: 0, blocked_reason: 'You are allied with Bo: leave the Alliance first, or betray it' },
  ]);
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  const detail = container.querySelector('.diplomacy-panel')!;
  const them = empireTitle(view, 1);
  expect(detail.querySelector('.ed-title .empire-relation')!.textContent).toBe('Alliance');
  expect(detail.textContent).toContain('Protected until turn 12');
  const leave = labelled('Leave the Alliance')!;
  expect(leave.querySelector('.cost-chip')!.textContent).toContain('−60');
  expect(labelled('Declare War on your ally')!.querySelector('.cost-chip')!.textContent).toContain('−60');
  expect(labelled('Declare War')).toBeUndefined();
  const betrayal = `Betrayal: ${them} won't ally with you for ${allianceTerms().betrayalTurns} turns`;
  expect([...detail.querySelectorAll('.for-you-line.cost')].filter((li) => li.textContent?.includes(betrayal))).toHaveLength(2);
  act(() => leave.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'BreakTreaty', with: 1, agreement: 'Security' }]);
});

it('a second early exit this turn is refused with its price, and the first can still be replaced or cancelled (#4798)', () => {
  const view = allied(12, [
    { order: { type: 'BreakTreaty', with: 1, agreement: 'Security' }, cost: 120, betrayal: true },
    { order: { type: 'DeclareWar', against: 1, breach: true }, cost: 120, betrayal: true },
  ]);
  const other = { type: 'BreakTreaty' as const, with: 2, agreement: 'Security' as const };
  view.economy = { ...view.economy, gold: 150 };
  view.diplomacy.actions = [...view.diplomacy.actions.filter((a) => !(a.order.type === 'BreakTreaty' && a.order.with === 2)), { order: other, cost: 120, effective_turn: view.turn + 1, blocked_reason: null }];
  const queue = (orders: Order[]) => act(() => useGame.setState({ views: [view], diplomacyTeam: 1, orders: [orders], errors: [[]] }));
  queue([other]);
  act(() => root.render(<DiplomacySection />));
  const why = 'Breaking the Alliance costs 120 Gold (30 left after your queued orders).', detail = () => container.querySelector('.diplomacy-panel')!.textContent!;
  expect(detail()).toContain(why);
  expect(detail()).not.toMatch(/[−-]90|debt/);
  act(() => labelled('Leave the Alliance')?.click());
  expect(useGame.getState().orders[0]).toEqual([other]);
  // Its own exit queued: War takes its place at the full treasury's price, and Cancel brings both back.
  queue([{ type: 'BreakTreaty', with: 1, agreement: 'Security' }]);
  expect(detail()).not.toContain('left after your queued orders');
  expect(labelled('Declare War on your ally')!.querySelector('.cost-chip')!.textContent).toMatch(/150.*30/);
  act(() => button('Cancel').click());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(labelled('Leave the Alliance')!.querySelector('.cost-chip')!.textContent).toMatch(/150.*30/);
  // Refused while the other exit has the Gold, it keeps its row, in red, with its Cancel.
  act(() => useGame.setState({ orders: [[other, { type: 'BreakTreaty', with: 1, agreement: 'Security' }]], errors: [[{ index: 1, message: 'Not enough Gold.' }]] }));
  expect(container.querySelector('.ed-do .diplomacy-queued.bad')).not.toBeNull();
  act(() => button('Cancel').click());
  expect(useGame.getState().orders[0]).toEqual([other]);
});

it('after the protected window, leaving is free and says so plainly', () => {
  useGame.setState({ views: [allied(1, [{ order: { type: 'BreakTreaty', with: 1, agreement: 'Security' }, cost: 0 }])], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  const detail = container.querySelector('.diplomacy-panel')!;
  expect(labelled('Leave the Alliance')!.querySelector('.cost-chip')).toBeNull();
  expect(detail.textContent).not.toContain('Betrayal');
  // Said once: "free" or "no cost" appears in one line only.
  expect(detail.textContent).toContain('You can leave now at no cost, but declaring War is a betrayal.');
  expect(detail.textContent!.match(/\bfree\b|no cost/gi) ?? []).toHaveLength(1);
  expect(detail.textContent).toContain(`through turn ${useGame.getState().views![0].turn + 10} is a betrayal`);
});

it('a rival’s page shows its public betrayals, and an Alliance offer it refuses says why; no trust numbers', () => {
  const view = priced();
  view.diplomacy.betrayals = [{ by: 1, against: 2, turn: 52, until: 72 }];
  const refused = 'Switzerland won’t ally with Ada until turn 72: betrayed on turn 52';
  view.diplomacy.proposals = view.diplomacy.proposals.filter((p) => p.to !== 2 && p.from !== 2);
  for (const a of view.diplomacy.actions) if (a.order.type === 'ProposeTreaty' && a.order.to === 2 && a.order.kind === 'Alliance') a.blocked_reason = refused;
  useGame.setState({ views: [view], diplomacyTeam: 2 });
  act(() => root.render(<DiplomacySection />));
  expect(container.querySelector('.betrayal-line')).toBeNull();
  expect(container.querySelector('.ed-do .diplomacy-unavailable')!.textContent).toContain(`Alliance. ${refused}`);
  const words = /\btrust\b|\bnotice\b|\bpacts?\b/;
  expect(container.textContent!.toLowerCase()).not.toMatch(words);
  act(() => useGame.setState({ diplomacyTeam: 1 }));
  expect(container.querySelector('.betrayal-line')!.textContent!.trim()).toBe(`Betrayal on turn 52: ${withThe(empireTitle(view, 2))} won't ally until turn 72`);
  expect(container.querySelectorAll('.betrayal-line')).toHaveLength(1);
  expect(container.textContent!.toLowerCase()).not.toMatch(words);
});

it('an Alliance deal shows its upkeep before you send it', () => {
  const view = priced();
  view.diplomacy.proposals = [];
  for (const a of view.diplomacy.actions) if (a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance') Object.assign(a, { cost: 0, upkeep: 1, blocked_reason: null });
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<><DiplomacySection /><PeaceTalks /></>));
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Alliance' } }));
  const table = container.querySelector('[data-testid=deal-table]')!;
  expect([...table.querySelectorAll('.nt-terms-list .cost')].map((li) => li.textContent)).toEqual(['Cost: Upkeep 1 Gold a turn']);
});

it('omits Gold alliance upkeep and Gold breach cost copy for moneyless Inca', () => {
  const view = priced();
  view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p));
  useGame.setState({ views: [view] });
  open();
  expect(card().textContent).not.toMatch(/costs \d+ Gold|Gold a turn/);
  expect(card().textContent).toContain('leaving is unavailable until then');
});

it('answers an offer on one card: who, what each side gives, what it costs, and the three answers', () => {
  const view = priced();
  useGame.setState({ views: [view] });
  const from = view.players.find((p) => p.team === 1)!;
  open();
  // The row's swatch is the empire's crest and seat number in its map color.
  expect(container.querySelector<HTMLElement>('.answer-row .empire-mark .player-badge')!.style.background).toBe(playerColor(from.id));
  expect(card().querySelector('h1')!.textContent).toBe(`${empireTitle(view, from.team)} offers an Alliance`);
  expect([...card().querySelectorAll('.nt-sign')].map((p) => p.textContent)).toEqual(['Alliance 1 Gold a turnYou defend them', 'AllianceThey defend you']);
  expect([...card().querySelectorAll('.nt-acts button > span:not([aria-hidden])')].map((b) => b.textContent)).toEqual(['Accept', 'Decline', 'Decide later']);
  expect(card().textContent).toContain('Answer by turn 3.');
  expect(container.querySelector<HTMLDetailsElement>('details.diplomacy-rules')!.open).toBe(false);
});

it('opens an empire’s page with its name, relation and VP, and collapses unusable actions to one line', () => {
  useGame.setState({ diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  const detail = container.querySelector('.diplomacy-panel')!;
  const view = useGame.getState().views![0];
  expect(detail.querySelector('.ed-title h3')!.textContent).toBe(empireTitle(view, 1));
  expect(detail.querySelector('.ed-title .empire-relation')!.textContent).toBe('Peace');
  expect(detail.querySelector('.ed-standing .vh-pips')!.getAttribute('aria-label')).toMatch(/^\d+ of \d+ VP$/);
  expect(detail.querySelectorAll('.ed-standing .vh-pips i')).toHaveLength(Number(detail.querySelector('.ed-standing .vh-pips')!.getAttribute('aria-label')!.split(' of ')[1].split(' ')[0]));
  // One sentence says what Peace means in its detail (the generic definition is not repeated above it).
  expect(detail.querySelector('.treaty-definition')).toBeNull();
  expect(detail.textContent).toContain('No combat or captures; closed borders.');
  // Team 1's open offer to us blocks none of ours (a counter-offer replaces it), and no disabled buttons are listed.
  expect([...detail.querySelectorAll('button')].some((b) => b.textContent?.startsWith('Offer'))).toBe(false);
  expect(detail.querySelector('.diplomacy-unavailable')?.textContent ?? '').not.toContain('open offer');
  act(() => button('‹ All empires').click());
  expect(useGame.getState().diplomacyTeam).toBeNull();
  expect(container.querySelectorAll('[data-testid=met-empire]').length).toBeGreaterThan(1);
});

it('opens the War plate for a protected Peace and shows the refusal there', () => {
  const view = structuredClone(useGame.getState().views![0]);
  const through = view.turn + 9;
  const relation = view.diplomacy.relations.find((r) => (r.a === 0 && r.b === 1) || (r.a === 1 && r.b === 0))!;
  relation.state = 'Peace';
  relation.guarantee_until = through + 1;
  view.diplomacy.actions = [
    ...view.diplomacy.actions.filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === 1)),
    { order: { type: 'DeclareWar', against: 1, breach: false }, cost: 0,
      effective_turn: through + 1, blocked_reason: `Peace with ${empireTitle(view, 1)} holds through turn ${through}; earliest War: turn ${through + 1}` },
  ];
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  const detail = container.querySelector('.diplomacy-panel')!;
  expect(detail.textContent).toContain(`Earliest War: turn ${through + 1}`);
  const war = [...detail.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Declare War') as HTMLButtonElement;
  expect(war.disabled).toBe(false);
  act(() => war.click());
  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'war', team: 1 });
});

it('shows the truce refusal with no Declare War button in the attack takeover', () => {
  const view = structuredClone(useGame.getState().views![0]);
  const through = view.turn + 9;
  view.diplomacy.actions = view.diplomacy.actions.filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === 1));
  view.diplomacy.actions.push({ order: { type: 'DeclareWar', against: 1, breach: false }, cost: 0,
    effective_turn: through + 1, blocked_reason: `Peace with ${empireTitle(view, 1)} holds through turn ${through}; earliest War: turn ${through + 1}` });
  useGame.setState({ views: [view], warPrompt: { seat: 0, view, unit: null, target: null, team: 1 } });
  act(() => root.render(<DeclareWarPrompt />));
  const dialog = container.querySelector('[data-testid="war-takeover"]')!;
  const war = [...dialog.querySelectorAll('button')].find((b) => b.textContent === 'Declare War');
  expect(war).toBeUndefined();
  expect(dialog.textContent).toContain(`holds through turn ${through}`);
});

it('shows an empire on the map from its known location', () => {
  const view = structuredClone(useGame.getState().views![0]);
  const their = view.players.find((p) => p.team === 1)!;
  // Isolate a known home city and a remembered rival city six tiles east.
  const settler = view.units.find((u) => u.owner === view.me)!;
  const mine = { id: 998, owner: view.me, name: 'Astra', pos: settler.pos, population: 1, hp: 100, max_hp: 100, strength: 10, is_capital: true, walls: false, great_works: [], visible: true, detail: null };
  view.cities = [mine, { ...mine, id: 999, owner: their.id, name: 'Harmonia', pos: { q: mine.pos.q + 6, r: mine.pos.r }, visible: false }];
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => { openPanel('Diplomacy'); root.render(<DiplomacySection />); });
  const where = container.querySelector('.empire-where')!;
  expect(where.textContent).toContain(`Nearest city Harmonia about 6 tiles E of ${mine.name}`);
  act(() => (where.querySelector('button') as HTMLButtonElement).click());
  expect(useGame.getState().focus?.hex).toEqual({ q: mine.pos.q + 6, r: mine.pos.r });
  expect(useEmpirePanel.getState().beside).toBe(false);
});

it('renders standalone Trade offers without Peace or truce fallbacks in pending decisions and on the table', () => {
  const view = structuredClone(useGame.getState().views![0]);
  const tradeProposal = {
    id: 77,
    kind: 'Trade' as const,
    from: 1,
    to: 0,
    proposer: 1,
    gold: -30,
    gold_per_turn: 0,
    resources: [{ resource: 'Iron' as const, amount: 1 }],
    created_turn: view.turn,
    respond_by: view.turn + 2,
    relation_version: 0,
    required_teams: [0],
    consents: [1],
  };
  view.diplomacy.proposals = [tradeProposal];
  view.diplomacy.actions = [
    { order: { type: 'RespondToProposal', proposal: 77, accept: true }, cost: 0, effective_turn: view.turn + 1, blocked_reason: null },
    { order: { type: 'RespondToProposal', proposal: 77, accept: false }, cost: 0, effective_turn: view.turn + 1, blocked_reason: null },
  ];
  expect(offerDecisionLabel(view, tradeProposal)).toContain('Trade offer with');
  expect(offerDecisionLabel(view, tradeProposal)).not.toContain('Peace');

  useGame.setState({ views: [view], diplomacyTeam: 1 });
  open();
  expect(tid('deal-they-give').textContent).toContain('Irononce');
  // No Trade of yours can be offered here: their terms are only read.
  expect(tid('deal-you-give').querySelector('.nt-amount')!.textContent).toBe('30');
  expect(card().textContent).not.toMatch(/Peace|truce/);
});

it('omits Gold upkeep/breach copy for Inca sent/incoming/active Alliances, clarifies protected exit before/after expiry, and adapts active upkeep when allied with Inca', () => {
  // 1. Inca viewer: incoming Alliance proposal + sent Alliance offer + active Alliance before/after protected window.
  const incaView = structuredClone(useGame.getState().views![0]);
  incaView.players = incaView.players.map((p) => (p.id === incaView.me ? { ...p, faction: 'Inca' } : p));
  const incomingAlliance = {
    id: 88, kind: 'Alliance' as const, from: 1, to: 0, proposer: 1,
    gold: 0, gold_per_turn: 0, resources: [], created_turn: incaView.turn, respond_by: incaView.turn + 2,
    relation_version: 0, required_teams: [0], consents: [1],
  };
  const sentAlliance = {
    id: 89, kind: 'Alliance' as const, from: 0, to: 1, proposer: 0,
    gold: 0, gold_per_turn: 0, resources: [], created_turn: incaView.turn, respond_by: incaView.turn + 2,
    relation_version: 0, required_teams: [1], consents: [0],
  };
  incaView.diplomacy.proposals = [incomingAlliance, sentAlliance];
  incaView.diplomacy.actions = [
    { order: { type: 'RespondToProposal', proposal: 88, accept: true }, cost: 0, effective_turn: incaView.turn + 1, blocked_reason: null },
    { order: { type: 'RespondToProposal', proposal: 88, accept: false }, cost: 0, effective_turn: incaView.turn + 1, blocked_reason: null },
    { order: { type: 'WithdrawProposal', proposal: 89 }, cost: 0, effective_turn: incaView.turn + 1, blocked_reason: null },
  ];
  const forecast = offerForecast(incomingAlliance, incaView, incaView.diplomacy.actions[0]);
  expect(forecast.some((l) => l.text.includes('leaving is unavailable until then'))).toBe(true);
  expect(forecast.some((l) => l.text.includes('Gold'))).toBe(false);

  useGame.setState({ views: [incaView], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  const sent = container.querySelector('.sent-offer')!;
  expect(sent.textContent).not.toContain('pay upkeep');
  expect(sent.textContent).not.toContain('Gold/turn');

  // Active Alliance during protected window vs after protected window expires.
  const activeBefore = structuredClone(incaView);
  activeBefore.diplomacy.proposals = [];
  activeBefore.diplomacy.actions = [];
  activeBefore.diplomacy.relations = [
    { a: 0, b: 1, state: 'Alliance', effective_turn: activeBefore.turn, guarantee_until: 0, declarers: [], version: 0, war_id: null,
      security: { id: 1, started_turn: activeBefore.turn, protected_until: activeBefore.turn + 10 } },
  ];
  useGame.setState({ views: [activeBefore], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  expect(container.textContent).toContain('leaving is unavailable until then');
  expect(container.textContent).toContain('and declaring War is a betrayal');
  expect(container.textContent).not.toContain('Each of you pays');

  const activeAfter = structuredClone(activeBefore);
  activeAfter.turn = activeBefore.turn + 10;
  useGame.setState({ views: [activeAfter], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  expect(container.textContent).toContain('You can leave now at no cost, but declaring War is a betrayal.');

  // 2. Gold-using viewer with an all-Inca ally/proposer sees "You pay", not "Each of you pays" or "Each empire pays".
  const goldView = structuredClone(useGame.getState().views![0]);
  goldView.players = goldView.players.map((p) => (p.team === 1 ? { ...p, faction: 'Inca' } : { ...p, faction: 'Rome' }));
  goldView.diplomacy.proposals = [incomingAlliance];
  goldView.diplomacy.actions = [
    { order: { type: 'RespondToProposal', proposal: 88, accept: true }, cost: 0, effective_turn: goldView.turn + 1, blocked_reason: null },
    { order: { type: 'RespondToProposal', proposal: 88, accept: false }, cost: 0, effective_turn: goldView.turn + 1, blocked_reason: null },
  ];
  useGame.setState({ views: [goldView], diplomacyTeam: 1 });
  open();
  expect(card().textContent).not.toContain('Each empire pays');
  act(() => useGame.setState({ diplomacyTakeover: null }));

  goldView.diplomacy.proposals = [];
  goldView.diplomacy.actions = [];
  goldView.diplomacy.relations = [
    { a: 0, b: 1, state: 'Alliance', effective_turn: goldView.turn, guarantee_until: 0, declarers: [], version: 0, war_id: null,
      security: { id: 2, started_turn: goldView.turn, protected_until: goldView.turn + 10 } },
  ];
  goldView.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 1, kind: 'Alliance' }, cost: 0, upkeep: 4, effective_turn: goldView.turn + 1, blocked_reason: 'Already allied' }];
  useGame.setState({ views: [goldView], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  expect(container.textContent).toContain('Shared sight, open borders and mutual defence; you pay 4 Gold a turn: 1 for each city of the smallest empire in it.');
  expect(container.textContent).not.toContain('Each of you pays');
  // At War with an empire close to winning, the upkeep is waived, and the line says so.
  useGame.setState({ views: [{ ...goldView, diplomacy: { ...goldView.diplomacy, upkeep_waivers: [[1, 2]] } }] });
  act(() => root.render(<DiplomacySection />));
  expect(container.textContent).toMatch(/mutual defence \(no upkeep for now: one of you is at War with .+?\)\./);
  // An Alliance you agreed to (they proposed it) says so too while it waits for the others.
  const agreed = { ...incomingAlliance, respond_by: goldView.turn + 2, needs: [2], consents: [0, 1] };
  useGame.setState({ views: [{ ...goldView, diplomacy: { ...goldView.diplomacy, relations: [], proposals: [agreed], upkeep_waivers: [[1, 2]] } }], diplomacyTeam: null });
  act(() => root.render(<DiplomacySection />));
  expect(container.querySelector('.sent-offer')!.textContent).toMatch(/You agreed to .+No upkeep for now: one of you is at War with .+\. Later, you pay \d+ Gold a turn\./);
});



it('names the former ally when joining a different team’s war', () => {
  const view = priced();
  const lines = warLines({
    order: { type: 'RespondToProposal', proposal: 1, accept: true },
    effective_turn: view.turn + 1, cost: 0, blocked_reason: null, betrayal: true, betrayed_teams: [2], new_wars: [{ team: view.team, enemy: 2 }],
  }, view);
  expect(lines[0].text).toContain(`Betrayal: ${withThe(empireTitle(view, 2))} won't ally`);
  expect(lines[1].text).toBe("Other AI empires will ask more for an Alliance and won't lend you Gold for 20 turns.");
});

it('shows active betrayal records even after the betrayed empire is eliminated', () => {
  const view = priced();
  for (const p of view.players) if (p.team === 2) p.alive = false;
  view.diplomacy.betrayals = [{ by: 1, against: 2, turn: 52, until: 72 }];
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacySection />));
  const line = container.querySelector('.betrayal-line')!.textContent!.trim();
  expect(line).toBe(`Betrayed ${withThe(empireTitle(view, 2))} on turn 52. Other AI empires remember until turn 72.`);
});

it('shows third-party Wars and Alliances inline, on empire pages, and in the Relations tab without leaking unmet empires', () => {
  const view = structuredClone(useGame.getState().views![0]);
  // Ensure 4 distinct teams (0 = viewer, 1 & 2 = met, 3 = unmet) so fog masking is exercised too.
  view.players = [
    { ...view.players[0], id: 0, team: 0, name: 'Byzantium', faction: 'Byzantium', alive: true },
    { ...view.players[1], id: 1, team: 1, name: 'Rome', faction: 'Rome', alive: true },
    { ...view.players[2], id: 2, team: 2, name: 'Egypt', faction: 'Egypt', alive: true },
    { ...view.players[2], id: 3, team: 3, name: 'Celts', faction: 'Celts', alive: true },
  ];
  view.standings = [0, 1, 2, 3].map((team) => ({ ...view.standings[0], team, vp: team + 1, target: 10 }));
  view.diplomacy.met = [1, 2];
  view.diplomacy.proposals = [];
  view.diplomacy.relations = [
    { a: 0, b: 1, state: 'Peace', effective_turn: 1, guarantee_until: 0, declarers: [], version: 0, war_id: null },
    { a: 0, b: 2, state: 'Peace', effective_turn: 1, guarantee_until: 0, declarers: [], version: 0, war_id: null },
    { a: 1, b: 2, state: 'War', effective_turn: 42, guarantee_until: 0, declarers: [1], version: 1, war_id: 9 },
    // Unmet empire (team 3) is at War with Rome: must never leak.
    { a: 1, b: 3, state: 'War', effective_turn: 44, guarantee_until: 0, declarers: [3], version: 1, war_id: 10 },
  ];
  useGame.setState({ views: [view], diplomacyTeam: null });
  useEmpirePanel.setState({ relations: undefined, wide: false });
  act(() => root.render(<DiplomacySection />));

  // 1. Inline third-party War on Rome's row, with unmet Celts hidden.
  const romeRow = container.querySelector('[data-testid="met-empire"][data-team="1"]')!;
  expect(romeRow.querySelector('[data-testid="empire-third-party-ties"]')!.textContent).toBe('At War with Egypt');
  expect(romeRow.textContent).not.toContain('Celts');

  // 2. Rome's detail page lists its War with Egypt and clicking Egypt jumps to Egypt's page.
  act(() => (romeRow as HTMLButtonElement).click());
  const ties = container.querySelector('[data-testid="empire-other-ties"]')!;
  expect(ties.querySelector('h4')!.textContent).toBe('Other Wars and Alliances');
  expect(ties.textContent).toContain('At War with Egypt since turn 42.');
  expect(ties.textContent).not.toContain('Celts');
  act(() => (ties.querySelector('button.link') as HTMLButtonElement).click());
  expect(useGame.getState().diplomacyTeam).toBe(2);
  expect(container.querySelector('[data-testid="empire-other-ties"]')!.textContent).toContain('At War with Rome since turn 42.');

  // 3. Back to Empires, then switch to Relations tab: Active Wars pair list + table + keyboard tab focus.
  act(() => button('‹ All empires').click());
  const tab = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find((b) => b.textContent === label)!;
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }));
    tab('Relations').focus();
    tab('Relations').click();
  });
  const relPanel = container.querySelector('[data-testid="empire-relations"]')!;
  expect(relPanel).not.toBeNull();
  expect(relPanel.textContent).toContain('since turn 42');
  expect(relPanel.textContent).not.toContain('Celts');
  expect(relPanel.querySelectorAll('.relations-table tbody tr')).toHaveLength(4);
  // Switching back to Empires via keyboard keeps focus on the Empires tab rather than stealing it to a rival row.
  act(() => {
    tab('Relations').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowLeft', bubbles: true }));
  });
  expect(useEmpirePanel.getState().relations).toBeUndefined();
  expect(document.activeElement).toBe(tab('Empires'));
  // ArrowRight switches back to Relations and focuses the Relations tab; clicking Rome opens Rome's page.
  act(() => {
    tab('Empires').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
  });
  expect(document.activeElement).toBe(tab('Relations'));
  const romeLink = [...container.querySelectorAll<HTMLButtonElement>('.ed-pairs button.link')].find((b) => b.textContent === 'Rome')!;
  act(() => romeLink.click());
  expect(useGame.getState().diplomacyTeam).toBe(1);
  expect(useEmpirePanel.getState().relations).toBeUndefined();

  // 4. Observer watching one empire never sees "you"/"your" or unmet empires in the Relations tab.
  useGame.setState({ diplomacyTeam: null, observer: { ...useGame.getState().observer, active: true, perspective: 0 } });
  useEmpirePanel.setState({ relations: true });
  act(() => root.render(<DiplomacySection />));
  const obsPanel = container.querySelector('[data-testid="empire-relations"]')!;
  expect(obsPanel.textContent).not.toMatch(/\byou(rs?)?\b/i);
  expect(obsPanel.textContent).not.toContain('Celts');
  expect(obsPanel.textContent).toContain('Rome');
  expect(obsPanel.textContent).toContain('Egypt');
});
