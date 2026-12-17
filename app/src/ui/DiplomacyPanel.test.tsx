// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import { DiplomacyPanel, offerForecast } from './DiplomacyPanel';
import { PeaceTalks } from '../celebrate/PeaceTalks';
import { DeclareWarPrompt } from './DeclareWarPrompt';
import { SeatBar } from './SeatBar';
import { VpTrack } from './VpTrack';
import { TurnReport } from './TurnReport';
import { contextFromViews, formatEvents } from '../format';
import type { DiplomaticAction, Event, PlayerView } from '../types';
import { FACTION_INFO } from '../data';
import { playerColor } from '../theme';
import { ALLIANCE_SHARES, allianceTerms } from '../treaties';
import { empireTitle } from '../empires';
import { offerDecisionLabel } from '../turnFlow';

let container: HTMLDivElement, root: Root;
beforeEach(async () => {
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
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: true });
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const button = (prefix: string) => [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.startsWith(prefix))!;
const labelled = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.getAttribute('aria-label') === label);

it('leaves out the AI level in diplomacy and the victory race when every AI plays the same level', () => {
  act(() => root.render(<><VpTrack /><DiplomacyPanel /></>));
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
  expect(container.querySelectorAll('.empire-pick-level')).toHaveLength(0);
  const tips = [...container.querySelectorAll('.rivals button.rv-row .rv-name')].map((e) => document.getElementById(e.closest('.tip-trigger')?.getAttribute('aria-describedby') ?? '')?.textContent);
  expect(tips).toContain('Click to open Diplomacy.');
});

it('a compact sent-offer action becomes a ready line with a separate Cancel', () => {
  act(() => root.render(<DiplomacyPanel />));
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

it('counts only incoming offers, prioritizes responding, and makes Accept primary', () => {
  act(() => root.render(<><VpTrack /><SeatBar /><DiplomacyPanel /></>));
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="leader-ribbon-toggle"]')?.click());
  expect(button('Diplomacy').textContent).toBe('Diplomacy (1)');
  expect(button('Respond to offer')).toBeTruthy();
  expect(button('Accept Alliance').classList.contains('primary')).toBe(true);
  expect(button('Decline').classList.contains('primary')).toBe(false);
  act(() => button('Accept Alliance').click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RespondToProposal', proposal: 1, accept: true });
  expect(button('Respond to offer')).toBeUndefined();
  // The badge counts offers still awaiting a response, like the primary action.
  expect(button('Diplomacy').textContent).toBe('Diplomacy');
  // G17: answering the last offer closes the inbox; a notice confirms it, with Undo.
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(useGame.getState().notice?.text).toMatch(/^Alliance from .+ accepted$/);
  // Reopened, the card shows the answer as its state; the other choice is no longer a primary.
  act(() => useGame.setState({ diplomacyOpen: true }));
  const card = container.querySelector('.offer-card')!;
  expect(card.querySelector('[data-testid=diplomacy-queued]')!.textContent?.trim()).toMatch(/^Accept Alliance: you accept when you end the turn\. It starts turn \d+\. Cancel$/);
  expect(card.querySelector('.diplomacy-queued-check')).not.toBeNull();
  expect(card.querySelector('.btn.primary')).toBeNull();
  expect([...card.querySelectorAll('.offer-answered button')].map((b) => b.getAttribute('aria-label') ?? b.textContent)).toEqual(['Cancel', 'Decline instead']);
  // Reopening the panel focuses Close, not a queued line's Cancel (Enter must not cancel by surprise).
  expect(document.activeElement?.getAttribute('aria-label')).toBe('Close diplomacy');
  act(() => button('Cancel').click());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(button('Accept Alliance').classList.contains('primary')).toBe(true);
});

it('Decline closes the inbox with a notice; Undo from the notice restores the offer and reopens the inbox (G17)', async () => {
  const { undoNotice } = await import('../notice');
  act(() => root.render(<><SeatBar /><DiplomacyPanel /></>));
  act(() => button('Decline').click());
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(useGame.getState().notice?.text).toMatch(/^Alliance from .+ declined$/);
  expect(button('Respond to offer')).toBeUndefined();
  act(() => undoNotice());
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState()).toMatchObject({ notice: null, diplomacyOpen: true, diplomacyTeam: 1 });
  expect(button('Respond to offer')).toBeTruthy();
  // Any other order edit ends the chance to undo from the notice (the card and dock still can).
  act(() => button('Decline').click());
  act(() => useGame.getState().editOrders((o) => [...o, { type: 'SkipUnit', unit: 999 }]));
  expect(useGame.getState().notice).toBeNull();
});

it('A accepts and D declines the offer awaiting a reply; Z undoes while the notice shows (G19)', async () => {
  const { DecisionNotice } = await import('./DecisionNotice');
  act(() => root.render(<><DiplomacyPanel /><DecisionNotice /></>));
  const card = container.querySelector('.offer-card')!;
  expect([...card.querySelectorAll('.offer-actions .kbd')].map((k) => k.textContent)).toEqual(['A', 'D']);
  const press = (key: string, init: KeyboardEventInit = {}, target: Element = document.body) => {
    const e = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init });
    act(() => { target.dispatchEvent(e); });
    return e;
  };
  // Modified or typed letters are not answers.
  expect(press('d', { ctrlKey: true }).defaultPrevented).toBe(false);
  const input = container.appendChild(document.createElement('input'));
  expect(press('d', {}, input).defaultPrevented).toBe(false);
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(press('d').defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 1, accept: false }]);
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(container.querySelector('.decision-notice')!.textContent).toMatch(/declined/);
  // The inbox is closed: A does nothing now.
  expect(press('a').defaultPrevented).toBe(false);
  expect(press('z').defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().diplomacyOpen).toBe(true);
  expect(press('a').defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([{ type: 'RespondToProposal', proposal: 1, accept: true }]);
  expect(press('z', { metaKey: true }).defaultPrevented).toBe(true);
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('answering one of two offers goes straight to the next one', () => {
  const client = useGame.getState().client as FixtureClient;
  client.debugState().diplomacy!.proposals.push({ id: 3, kind: 'Peace', from: 2, to: 0, proposer: 3, created_turn: 1, respond_by: 3, relation_version: 0 });
  useGame.setState({ views: [client.view(0)] });
  act(() => root.render(<DiplomacyPanel />));
  expect(container.querySelectorAll('.offer-card')).toHaveLength(2);
  act(() => ([...container.querySelectorAll<HTMLButtonElement>('.offer-card button')].find((b) => b.getAttribute('aria-label') === 'Decline'))!.click());
  expect(useGame.getState().diplomacyOpen).toBe(true);
  expect(useGame.getState().diplomacyTeam).toBe(2);
  expect(container.querySelectorAll('.offer-answered')).toHaveLength(1);
});

it('opens the inbox from a received-offer report line', () => {
  const view = useGame.getState().views![0];
  const event: Event = { type: 'ProposalCreated', proposal: view.diplomacy.proposals[0] };
  useGame.setState({ diplomacyOpen: false, reportOpen: true, report: { turn: 1, hash: '1', events: [[event]], lines: [formatEvents([event], contextFromViews(null, view))] } });
  act(() => root.render(<TurnReport />));
  expect(container.textContent).toContain('arrived');
  act(() => button('Open Diplomacy').click());
  expect(useGame.getState()).toMatchObject({ diplomacyOpen: true, diplomacyTeam: 1, reportOpen: false });
});

it('an Alliance offer shows its upkeep as the cost, without a net income line', () => {
  useGame.setState({ views: [priced()] });
  act(() => root.render(<DiplomacyPanel />));
  const card = container.querySelector('.offer-card')!;
  const lines = [...card.querySelectorAll('.offer-for-you li')];
  expect(lines.slice(0, 1).map((li) => li.textContent)).toEqual(['Cost: Upkeep 1 Gold a turn']);
  expect(container.textContent).not.toContain('Net income');
  expect(lines[0].classList.contains('cost')).toBe(true);
  expect(card.textContent).not.toContain('Each empire pays 1 Gold a turn for each city it owns');
  expect(card.textContent).toContain(`Leaving within ${allianceTerms().protectedTurns} turns of signing costs`);
  // The itemised lines carry the cost once; both decision buttons stay short.
  expect(labelled('Accept Alliance')!.querySelector('.cost-chip')).toBeNull();
  expect(labelled('Decline')!.querySelector('.cost-chip')).toBeNull();
});

it('an active Alliance shows its protected window; leaving early and war on the ally are priced betrayals', () => {
  const view = allied(12, [
    { order: { type: 'BreakTreaty', with: 1, agreement: 'Security' }, cost: 60, betrayal: true },
    { order: { type: 'DeclareWar', against: 1, breach: true }, cost: 60, betrayal: true },
    { order: { type: 'DeclareWar', against: 1, breach: false }, cost: 0, blocked_reason: 'You are allied with Bo: leave the Alliance first, or betray it' },
  ]);
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  const row = container.querySelector('.empire-row.open')!;
  const detail = container.querySelector('.empire-detail')!;
  const them = empireTitle(view, 1);
  expect(row.querySelector('.empire-relation')!.textContent).toBe('Alliance');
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

it('after the protected window, leaving is free and says so plainly', () => {
  useGame.setState({ views: [allied(1, [{ order: { type: 'BreakTreaty', with: 1, agreement: 'Security' }, cost: 0 }])], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  const detail = container.querySelector('.empire-detail')!;
  expect(labelled('Leave the Alliance')!.querySelector('.cost-chip')).toBeNull();
  expect(detail.textContent).not.toContain('Betrayal');
  // Said once: "free" or "no cost" appears in one line only.
  expect(detail.textContent).toContain('You can leave now at no cost.');
  expect(detail.textContent!.match(/\bfree\b|no cost/gi) ?? []).toHaveLength(1);
});

it('a rival row shows its public betrayals, and an Alliance offer it refuses says why; no trust numbers', () => {
  const view = priced();
  view.diplomacy.betrayals = [{ by: 1, against: 2, turn: 52, until: 72 }];
  const refused = 'Switzerland won’t ally with Ada until turn 72: betrayed on turn 52';
  view.diplomacy.proposals = view.diplomacy.proposals.filter((p) => p.to !== 2 && p.from !== 2);
  for (const a of view.diplomacy.actions) if (a.order.type === 'ProposeTreaty' && a.order.to === 2 && a.order.kind === 'Alliance') a.blocked_reason = refused;
  useGame.setState({ views: [view], diplomacyTeam: 2 });
  act(() => root.render(<DiplomacyPanel />));
  const rows = [...container.querySelectorAll('.empire-row')];
  const betrayer = rows.find((r) => r.querySelector('.empire-pick-name')!.textContent === empireTitle(view, 1))!;
  expect(betrayer.querySelector('.betrayal-line')!.textContent!.trim()).toBe(`Broke an Alliance on turn 52: ${empireTitle(view, 2)} won't ally until turn 72`);
  expect(container.querySelectorAll('.betrayal-line')).toHaveLength(1);
  expect(container.querySelector('.empire-detail .diplomacy-unavailable')!.textContent).toContain(`Alliance. ${refused}`);
  expect(container.textContent!.toLowerCase()).not.toMatch(/\btrust\b|\bnotice\b|\bpacts?\b/);
});

it('an Alliance deal shows its upkeep before you send it', () => {
  const view = priced();
  view.diplomacy.proposals = [];
  for (const a of view.diplomacy.actions) if (a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance') Object.assign(a, { cost: 0, upkeep: 1, blocked_reason: null });
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
  act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Alliance' } }));
  const table = container.querySelector('[data-testid=deal-table]')!;
  expect([...table.querySelectorAll('.dt-consequences .cost')].map((li) => li.textContent)).toEqual(['Cost: Upkeep 1 Gold a turn']);
});

it('omits Gold alliance upkeep and Gold breach cost copy for moneyless Inca', () => {
  const view = priced();
  view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p));
  useGame.setState({ views: [view] });
  act(() => root.render(<DiplomacyPanel />));
  const card = container.querySelector<HTMLElement>('.offer-card')!;
  expect(card.textContent).not.toContain('Gold/turn');
  expect(card.textContent).not.toMatch(/costs \d+ Gold/);
  expect(card.textContent).toContain('leaving is unavailable until then');
  expect(card.textContent).toContain('is always a betrayal');
});

it('opened for one empire, scrolls to its row and actions unless an offer awaits a reply', () => {
  const scroll = vi.fn();
  const original = window.Element.prototype.scrollIntoView;
  window.Element.prototype.scrollIntoView = scroll;
  try {
    useGame.setState({ diplomacyTeam: 1 });
    act(() => root.render(<DiplomacyPanel />));
    // The inbox holds an offer to us: the reply is the decision, so the panel stays at the inbox.
    expect(scroll).not.toHaveBeenCalled();
    act(() => root.unmount());
    root = createRoot(container);
    const view = structuredClone(useGame.getState().views![0]);
    view.diplomacy.proposals = view.diplomacy.proposals.filter((p) => p.to !== view.team);
    useGame.setState({ views: [view], diplomacyOpen: true, diplomacyTeam: 2 });
    act(() => root.render(<DiplomacyPanel />));
    expect(scroll).toHaveBeenCalledTimes(1);
    // The empire's own row is scrolled into view, and its detail stage renders in the takeover.
    const row = scroll.mock.contexts[0] as HTMLElement;
    expect(row.classList.contains('empire-row') && row.classList.contains('open')).toBe(true);
    expect(container.querySelector('.empire-detail')).not.toBeNull();
  } finally { window.Element.prototype.scrollIntoView = original; }
});

it('turns an incoming offer into one decision card: who, what it means, what it costs, Accept or Decline', () => {
  const view = priced();
  useGame.setState({ views: [view] });
  const from = view.players.find((p) => p.team === 1)!;
  act(() => root.render(<DiplomacyPanel />));
  const card = container.querySelector<HTMLElement>('.offer-card')!;
  const headline = card.querySelector('.offer-headline')!;
  expect(headline.querySelector(':scope > span:last-child')!.textContent).toBe(`${empireTitle(view, from.team)} offers an Alliance`);
  // The swatch is the empire's crest and seat number in its map color.
  expect(headline.querySelector<HTMLElement>('.empire-mark .player-badge')!.style.background).toBe(playerColor(from.id));
  expect(card.querySelector('.empire-where')!.textContent).toMatch(/^(Nearest city|City not seen yet|Location unknown)/);
  expect(card.querySelector('.offer-meaning')!.textContent).toBe(ALLIANCE_SHARES);
  // The proposer is a face: their leader's portrait, the treaty's emblem on it, and their motto as the quote.
  expect(card.querySelector('.offer-portrait img')).not.toBeNull();
  expect(card.querySelector('.offer-portrait .te.alliance')).not.toBeNull();
  expect(card.querySelector('.offer-quote')!.textContent).toBe(`“${FACTION_INFO[from.faction].motto}”`);
  // Upkeep and net income are red-ringed gold medallions; the gains are green rings.
  expect(card.querySelectorAll('.offer-for-you .for-you-line.cost .rm.bad').length).toBeGreaterThanOrEqual(1);
  expect(card.querySelector('.offer-for-you .for-you-line.cost .rm.bad .rm-sign')).not.toBeNull();
  expect(card.querySelectorAll('.offer-for-you .for-you-line.gain .rm.good').length).toBeGreaterThanOrEqual(1);
  // G16: costs are red − lines (Gold first), gains green + lines.
  const lines = [...card.querySelectorAll('.offer-for-you li')];
  expect(lines[0].classList.contains('cost')).toBe(true);
  expect(lines[0].textContent).toBe('Cost: Upkeep 1 Gold a turn');
  expect(lines.at(-1)!.classList.contains('gain')).toBe(true);
  expect([...card.querySelectorAll('.offer-actions button')].map((b) => b.getAttribute('aria-label'))).toEqual(['Accept Alliance', 'Decline']);
  expect(card.querySelectorAll('.offer-actions .cost-chip')).toHaveLength(0);
  expect(card.querySelector('.offer-deadline')!.textContent).toBe('Respond by turn 3');
  // Every rule stays reachable, collapsed.
  const rules = card.querySelector<HTMLDetailsElement>('details.rules-details')!;
  expect(rules.open).toBe(false);
  expect(rules.textContent).toContain('A betrayed team won’t ally with its betrayer');
  expect(rules.textContent).toContain('Teammates share diplomacy');
  expect(container.querySelector<HTMLDetailsElement>('details.diplomacy-rules')!.open).toBe(false);
});

it('lists empires with mark, faction name, relation and VP, and collapses unusable actions to one line', () => {
  useGame.setState({ diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  const rows = [...container.querySelectorAll('.empire-row')];
  expect(rows.length).toBeGreaterThan(1);
  const open = container.querySelector('.empire-row.open')!;
  const detail = container.querySelector('.empire-detail')!;
  const view = useGame.getState().views![0];
  expect(open.querySelector('.empire-pick-name')!.textContent).toBe(empireTitle(view, 1));
  expect(open.querySelector('.empire-relation')!.textContent).toBe('Peace');
  expect(open.querySelector('.empire-vp .vh-pips')!.getAttribute('aria-label')).toMatch(/^\d+ of \d+ VP$/);
  expect(open.querySelectorAll('.empire-vp .vh-pips i')).toHaveLength(Number(open.querySelector('.empire-vp .vh-pips')!.getAttribute('aria-label')!.split(' of ')[1].split(' ')[0]));
  // One sentence says what Peace means in its detail (the generic definition is not repeated above it).
  expect(detail.querySelector('.treaty-definition')).toBeNull();
  expect(detail.textContent).toContain('No combat or captures; closed borders.');
  // Team 1 has an outstanding proposal to us: its offers are one muted line, not disabled buttons.
  expect([...detail.querySelectorAll('button')].some((b) => b.textContent?.startsWith('Offer'))).toBe(false);
  // Its reason says whose answer the offers wait for, and by when (not core's bare "outstanding proposal").
  expect(detail.querySelector('.diplomacy-unavailable')!.textContent).toBe(`Not now: Alliance. ${empireTitle(view, 1)}’${empireTitle(view, 1).endsWith('s') ? '' : 's'} Alliance offer waits for your answer under Empires, due turn 3.`);
  act(() => (rows.find((r) => r !== open)!.querySelector('.empire-pick') as HTMLButtonElement).click());
  expect(useGame.getState().diplomacyTeam).not.toBe(1);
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
  act(() => root.render(<DiplomacyPanel />));
  const row = container.querySelector('.empire-row.open')!;
  const detail = container.querySelector('.empire-detail')!;
  expect(row.querySelector('.empire-relation')!.textContent).toContain(`truce through turn ${through}`);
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

// Both guarantee refusals, the direct truce and an ally's that the war would break, read alike (#2131): Declare War
// stays among the leader's actions and opens the war takeover, which gives the reason and no Declare War button; neither
// lands in a "Not now" line. Nothing matches the refusal's words.
for (const kind of ['direct', 'ally'] as const) it(`a ${kind} guarantee keeps Declare War in place and gives its reason in the takeover`, () => {
  const view = structuredClone(useGame.getState().views![0]);
  const through = view.turn + 9;
  const reason = kind === 'direct'
    ? `Peace with ${empireTitle(view, 1)} holds through turn ${through}; earliest War: turn ${through + 1}`
    : `Byzantium can't join the War on ${empireTitle(view, view.team)}: their Peace holds through turn ${through}`;
  view.diplomacy.actions = [
    ...view.diplomacy.actions.filter((a) => !(a.order.type === 'DeclareWar' && a.order.against === 1)),
    { order: { type: 'DeclareWar', against: 1, breach: false }, cost: 0, effective_turn: through + 1, blocked_reason: reason },
  ];
  useGame.setState({ views: [view], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  const detail = container.querySelector('.empire-detail')!;
  expect([...detail.querySelectorAll('.diplomacy-unavailable')].map((p) => p.textContent).join(' ')).not.toContain('Declare War');
  const war = [...detail.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Declare War') as HTMLButtonElement;
  expect(war.disabled).toBe(false);
  act(() => war.click());
  expect(useGame.getState().diplomacyTakeover).toEqual({ mode: 'war', team: 1 });
  useGame.setState({ warPrompt: { seat: 0, view, unit: null, target: null, team: 1 } });
  act(() => root.render(<DeclareWarPrompt />));
  const dialog = container.querySelector('[data-testid="war-takeover"]')!;
  expect([...dialog.querySelectorAll('button')].find((b) => b.textContent === 'Declare War')).toBeUndefined();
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
  act(() => root.render(<DiplomacyPanel />));
  const where = container.querySelector('.offer-card .empire-where')!;
  expect(where.textContent).toContain(`Nearest city Harmonia about 6 tiles E of ${mine.name}`);
  act(() => (where.querySelector('button') as HTMLButtonElement).click());
  expect(useGame.getState().focus?.hex).toEqual({ q: mine.pos.q + 6, r: mine.pos.r });
  expect(useGame.getState().diplomacyOpen).toBe(false);
});

it('renders standalone Trade offers without Peace or truce fallbacks in pending decisions and Rules details', () => {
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
  act(() => root.render(<DiplomacyPanel />));
  const card = container.querySelector('.offer-card')!;
  expect(card.textContent).toContain('You get 1 Iron for 30 turns.');
  expect(card.textContent).toContain('You pay 30 Gold.');
  expect(card.textContent).toContain('Diplomatic relations do not change; no truce is created');
  expect(card.textContent).not.toContain('Peace guaranteed');
  const rules = card.querySelector<HTMLDetailsElement>('details.rules-details')!;
  expect(rules.textContent).toContain('without changing diplomatic relations or creating a truce');
  expect(rules.textContent).not.toContain('Borders close');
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
  act(() => root.render(<DiplomacyPanel />));
  const sent = container.querySelector('.sent-offer')!;
  expect(sent.textContent).not.toContain('pay upkeep');
  expect(sent.textContent).not.toContain('Gold/turn');
  const rules = container.querySelector('.offer-card details.rules-details')!;
  expect(rules.textContent).toContain('leaving is unavailable until then');
  expect(rules.textContent).toContain('betrayal');
  expect(rules.textContent).not.toContain('Each empire pays');

  // Active Alliance during protected window vs after protected window expires.
  const activeBefore = structuredClone(incaView);
  activeBefore.diplomacy.proposals = [];
  activeBefore.diplomacy.actions = [];
  activeBefore.diplomacy.relations = [
    { a: 0, b: 1, state: 'Alliance', effective_turn: activeBefore.turn, guarantee_until: 0, declarers: [], version: 0, war_id: null,
      security: { id: 1, started_turn: activeBefore.turn, protected_until: activeBefore.turn + 10 } },
  ];
  useGame.setState({ views: [activeBefore], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  expect(container.textContent).toContain('leaving is unavailable until then');
  expect(container.textContent).toContain('Declaring war on an ally is a betrayal');
  expect(container.textContent).not.toContain('Each of you pays');

  const activeAfter = structuredClone(activeBefore);
  activeAfter.turn = activeBefore.turn + 10;
  useGame.setState({ views: [activeAfter], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  expect(container.textContent).toContain('You can leave now at no cost.');

  // 2. Gold-using viewer with an all-Inca ally/proposer sees "You pay", not "Each of you pays" or "Each empire pays".
  const goldView = structuredClone(useGame.getState().views![0]);
  goldView.players = goldView.players.map((p) => (p.team === 1 ? { ...p, faction: 'Inca' } : { ...p, faction: 'Rome' }));
  goldView.diplomacy.proposals = [incomingAlliance];
  goldView.diplomacy.actions = [
    { order: { type: 'RespondToProposal', proposal: 88, accept: true }, cost: 0, effective_turn: goldView.turn + 1, blocked_reason: null },
    { order: { type: 'RespondToProposal', proposal: 88, accept: false }, cost: 0, effective_turn: goldView.turn + 1, blocked_reason: null },
  ];
  useGame.setState({ views: [goldView], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  const goldRules = container.querySelector('.offer-card details.rules-details')!;
  expect(goldRules.textContent).toContain('You pay 1 Gold a turn for each of your own cities.');
  expect(goldRules.textContent).not.toContain('Each empire pays');

  goldView.diplomacy.proposals = [];
  goldView.diplomacy.actions = [];
  goldView.diplomacy.relations = [
    { a: 0, b: 1, state: 'Alliance', effective_turn: goldView.turn, guarantee_until: 0, declarers: [], version: 0, war_id: null,
      security: { id: 2, started_turn: goldView.turn, protected_until: goldView.turn + 10 } },
  ];
  useGame.setState({ views: [goldView], diplomacyTeam: 1 });
  act(() => root.render(<DiplomacyPanel />));
  expect(container.textContent).toContain('You pay 1 Gold a turn for each of your own cities.');
  expect(container.textContent).not.toContain('Each of you pays');
});


