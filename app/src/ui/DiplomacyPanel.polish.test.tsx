// @vitest-environment happy-dom
// Diplomacy polish from live play: empires not met stay hidden (as in the rivals table), a waiting offer says whose
// answer it waits for, a turned-down or lapsed offer stays on its empire's row for a few turns, and an offer button
// says which queued order it would replace (one diplomatic order per empire per turn).
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame, type TurnReport } from '../store';
import { DiplomacyPanel } from './DiplomacyPanel';
import { PeaceTalks } from '../celebrate/PeaceTalks';
import { empireTitle } from '../empires';
import { hiddenEmpire, pendingOfferReason, recentOfferOutcomes, replacesText } from '../offerStatus';
import { possessiveName } from '../plural';
import type { Event, PeaceProposal, PlayerView } from '../types';

let container: HTMLDivElement, root: Root;
async function start({ proposals = [] as PeaceProposal[], edit = (_: PlayerView) => {} } = {}) {
  const client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = true;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  s.diplomacy!.proposals = proposals;
  for (const p of s.players) p.gold = 120;
  const view = client.view(0);
  edit(view);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, diplomacyOpen: true, diplomacyTeam: 1 });
  return view;
}
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const render = () => act(() => root.render(<DiplomacyPanel />));
const rowNames = () => [...container.querySelectorAll('.empire-pick-name')].map((e) => e.textContent);
const unmet = (view: PlayerView, ...teams: number[]) => { view.diplomacy.met = view.diplomacy.met!.filter((t) => !teams.includes(t)); };

describe('empires not met yet', () => {
  it('are hidden and counted on one line, as the rivals table shows them', async () => {
    let name = '';
    const view = await start({ edit: (v) => { name = empireTitle(v, 1); unmet(v, 1); } });
    render();
    expect(rowNames()).not.toContain(name);
    expect(container.textContent).not.toContain(name);
    expect(container.querySelector('[data-testid=unmet-empires]')!.textContent).toBe('?1 empire not met yet. Explore to meet them: offers need contact first.');
    // The panel opens on a met empire instead of the hidden one it was asked for.
    expect(container.querySelector('.empire-row.open .empire-pick-name')!.textContent).not.toBe(name);
    expect(hiddenEmpire(view, 1)).toBe(true);
    expect(hiddenEmpire(view, view.team)).toBe(false);
  });

  it('a War, or your own declaration, names an empire you have not met', async () => {
    const view = await start({ edit: (v) => unmet(v, 1) });
    expect(hiddenEmpire(view, 1, [{ type: 'DeclareWar', against: 1 }])).toBe(false);
    expect(hiddenEmpire(view, 1, [{ type: 'DeclareWar', against: 1 }], [{ index: 0 }])).toBe(true);
    expect(hiddenEmpire(view, 1, [{ type: 'DeclareWar', against: 1 }], [{ index: -1 }])).toBe(true);
    expect(hiddenEmpire(view, 1, [{ type: 'DeclareWar', against: 1 }, { type: 'SleepUnit', unit: 1 }], [{ index: 1 }])).toBe(false);
    const war = structuredClone(view);
    war.diplomacy.relations = war.diplomacy.relations.map((r) => (r.a === 1 || r.b === 1) && (r.a === view.team || r.b === view.team) ? { ...r, state: 'War' } : r);
    expect(hiddenEmpire(war, 1)).toBe(false);
    // A save from before first contact has no record: every empire counts as met.
    expect(hiddenEmpire({ ...view, diplomacy: { ...view.diplomacy, met: undefined } }, 1)).toBe(false);
  });

  it('every empire met: no unmet line', async () => {
    await start();
    render();
    expect(container.querySelector('[data-testid=unmet-empires]')).toBeNull();
  });
});

describe('an offer waiting for an answer', () => {
  it('our own: the other offers say whose answer they wait for, and by when', async () => {
    const view = await start({ proposals: [{ id: 1, kind: 'OpenBorders', from: 0, to: 1, proposer: 0, created_turn: 1, respond_by: 6, relation_version: 0 }] });
    render();
    const them = possessiveName(empireTitle(view, 1));
    expect(pendingOfferReason(view, 1)).toBe(`Waiting for ${them} answer to your Open Borders offer, due turn\u00a06.`);
    expect(container.querySelector('.empire-detail .diplomacy-unavailable')!.textContent)
      .toBe(`Not now: Alliance, Open Borders. Waiting for ${them} answer to your Open Borders offer, due turn\u00a06.`);
    expect(container.textContent).not.toContain('open offer with them');
  });

  it('theirs: the offers point to the Inbox', async () => {
    const view = await start({ proposals: [{ id: 1, kind: 'Peace', from: 1, to: 0, proposer: 2, created_turn: 1, respond_by: 3, relation_version: 0 }] });
    expect(pendingOfferReason(view, 1)).toBe(`${possessiveName(empireTitle(view, 1))} Peace offer waits for your answer under Empires, due turn\u00a03.`);
    expect(pendingOfferReason(view, 2)).toBeNull();
  });

  it('names the possessive of a name ending in s with the apostrophe alone', () => {
    expect(possessiveName('Athens')).toBe('Athens’');
    expect(possessiveName('Sparta')).toBe('Sparta’s');
  });
});

describe('a turned-down or lapsed offer', () => {
  const report = (turn: number, events: Event[]): TurnReport => ({ turn, hash: '', lines: [[]], events: [events] });
  const offer = (kind: PeaceProposal['kind'], turn: number): PeaceProposal => ({ id: 7, kind, from: 0, to: 1, proposer: 0, created_turn: turn - 2, respond_by: turn - 1, relation_version: 0 });

  it('shows on its empire row for a few turns', async () => {
    const view = await start();
    const t = view.turn;
    useGame.setState({ reportHistory: [
      report(t - 1, [{ type: 'ProposalRejected', proposal: offer('OpenBorders', t - 1), effective_turn: t - 1 }]),
      report(t, [{ type: 'ProposalExpired', proposal: offer('Alliance', t), effective_turn: t }]),
    ] });
    render();
    const lines = [...container.querySelectorAll('.empire-row [data-testid=offer-outcome]')].map((e) => e.textContent);
    expect(lines).toEqual([`Didn’t answer your Alliance offer · turn\u00a0${t}`, `Declined your Open Borders offer · turn\u00a0${t - 1}`]);
    // On that empire's row only.
    expect(container.querySelector('.empire-row.open [data-testid=offer-outcome]')).not.toBeNull();
  });

  it('says why an AI turned it down, on a line of its own', async () => {
    const view = await start();
    const proposal = { ...offer('Alliance', view.turn), explanation: { score: -45, reasons: ['Base score: -10', 'Wars we give up: -35'] } };
    useGame.setState({ reportHistory: [report(view.turn, [{ type: 'ProposalRejected', proposal, effective_turn: view.turn }])] });
    render();
    expect(container.querySelector('.empire-row.open [data-testid=offer-outcome]')!.innerHTML)
      .toBe(`Declined your Alliance offer · turn&nbsp;${view.turn}<br>They want to stay free to attack you.`);
  });

  it('fades after five turns, ignores other empires and offers made to us, and names why an offer ended', async () => {
    const view = await start();
    const t = view.turn;
    const reports = [
      report(t - 5, [{ type: 'ProposalRejected', proposal: offer('Peace', t - 5), effective_turn: t - 5 }]),
      report(t - 1, [
        { type: 'ProposalRejected', proposal: { ...offer('Alliance', t - 1), to: 2 }, effective_turn: t - 1 },
        { type: 'ProposalExpired', proposal: { ...offer('Alliance', t - 1), from: 1, to: 0 }, effective_turn: t - 1 },
        { type: 'ProposalInvalidated', proposal: offer('Peace', t - 1), effective_turn: t - 1, reason: 'War was declared' },
      ]),
    ];
    expect(recentOfferOutcomes(view, reports, 0, 1).map((o) => o.text)).toEqual([`Your Peace offer ended: War was declared · turn\u00a0${t - 1}`]);
  });

  it('gives way once the same offer is made again', async () => {
    const view = await start({ proposals: [{ ...offer('OpenBorders', 3), id: 9, respond_by: 9 }] });
    const reports = [report(view.turn, [{ type: 'ProposalRejected', proposal: offer('OpenBorders', view.turn), effective_turn: view.turn }])];
    expect(recentOfferOutcomes(view, reports, 0, 1)).toEqual([]);
  });
});

describe('one diplomatic order per empire per turn', () => {
  it('with an offer queued, the other offers say they replace it', async () => {
    const view = await start();
    act(() => root.render(<><DiplomacyPanel /><PeaceTalks /></>));
    act(() => useGame.getState().editOrders(() => [{ type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' }]));
    // The queued offer shows as queued in its price; Declare War says it replaces it.
    expect(container.querySelector('[data-testid=leader-agree] [data-status=queued]')).not.toBeNull();
    const war = [...container.querySelectorAll('.empire-detail .diplomacy-action')].find((a) => a.querySelector('button')?.textContent?.startsWith('Declare War'));
    expect(war?.querySelector('[data-testid=diplomacy-replaces]')?.textContent).toBe(' Replaces your Open Borders offer');
    // A deal for another agreement says so before it is proposed, and proposing it replaces the queued one.
    act(() => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Alliance' } }));
    expect(container.querySelector('[data-testid=deal-replaces]')!.textContent).toBe('Replaces your Open Borders offer');
    act(() => container.querySelector<HTMLButtonElement>('[data-testid=deal-propose]')!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'ProposeTreaty', to: 1, kind: 'Alliance' }]);
    expect(replacesText(view, useGame.getState().orders[0], { type: 'DeclareWar', against: 1 })).toBe('Replaces your Alliance offer');
    expect(replacesText(view, useGame.getState().orders[0], { type: 'DeclareWar', against: 2 })).toBeNull();
  });
});

it('opening the replies brings the newest into view; closing them, or opening a score inside, does not scroll', async () => {
  const proposal: PeaceProposal = { id: 1, kind: 'Alliance', from: 0, to: 1, proposer: 0, created_turn: 2, respond_by: 5, relation_version: 0 };
  await start({ edit: (v) => { v.diplomacy.replies = [{ accepted: false, effective_turn: 3, proposal: { ...proposal, explanation: { score: -10, reasons: ['Base score: -10'] } } }, { accepted: false, effective_turn: 4, proposal: { ...proposal, id: 2 } }]; } });
  render();
  const replies = container.querySelector<HTMLDetailsElement>('.diplomatic-replies')!, newest = replies.querySelector('article')!;
  const scroll = newest.scrollIntoView = vi.fn();
  act(() => { replies.open = true; });
  expect(scroll).toHaveBeenCalledWith({ block: 'nearest' });
  // An older reply's score keeps its place: React bubbles the inner toggle up to the list.
  const score = replies.querySelector('details')!;
  act(() => { score.open = true; });
  act(() => { score.open = false; });
  expect(scroll).toHaveBeenCalledTimes(1);
  act(() => { replies.open = false; });
  expect(scroll).toHaveBeenCalledTimes(1);
});

it('gives a reply one plain line and keeps the AI score, in plain words, behind How they decided', async () => {
  const explanation = { score: -45, reasons: ['Base score: -10', 'Wars we give up: -35', 'Final score -45; accept at zero or higher'] };
  await start({ edit: (v) => { v.diplomacy.replies = [{ accepted: false, effective_turn: 3, proposal: { id: 1, kind: 'Alliance', from: 0, to: 1, proposer: 0, created_turn: 2, respond_by: 5, relation_version: 0, explanation } }]; } });
  render();
  const item = container.querySelector('.diplomatic-replies article')!;
  expect([...item.querySelectorAll(':scope > p')].map((p) => p.textContent)).toEqual(['They want to stay free to attack you.']);
  const why = item.querySelector('details')!;
  expect(why.open).toBe(false);
  expect([...why.querySelectorAll('.bd-row')].map((r) => [...r.children].map((c) => c.textContent))).toEqual([
    ['Starting score', '−10'], ['Giving up attacks on you', '−35'], ['Total', '−45']]);
  expect(why.querySelector('p')!.textContent).toBe('They accept at 0 or more.');
  expect(item.querySelector('strong')!.textContent).toMatch(/ declined your Alliance offer · turn 3$/);
  expect(item.querySelector('strong .neg')).not.toBeNull();
  // While the replies are closed, Tab goes round past the scoring they hide.
  const tabs = container.querySelector<HTMLElement>('[role=tab]')!, replies = container.querySelector<HTMLElement>('.diplomatic-replies > summary')!;
  const tab = (from: HTMLElement, shiftKey: boolean) => act(() => { from.focus(); from.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey, bubbles: true, cancelable: true })); });
  tab(replies, false);
  expect(document.activeElement).toBe(tabs);
  tab(tabs, true);
  expect(document.activeElement).toBe(replies);
});
