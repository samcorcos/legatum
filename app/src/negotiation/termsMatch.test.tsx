// @vitest-environment happy-dom
// What the negotiating table shows is exactly what Accept takes and what Send sends, for every kind of deal.
import { act, StrictMode } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { offerTerms } from '../dealDraft';
import { connectForTrade, FixtureClient, meetAll } from '../test/fixtureEngine';
import { paintAtOnce } from '../test/deliberateClicks';
import { useGame } from '../store';
import { EndTurnConfirmation } from '../ui/EndTurnConfirmation';
import { commitReady, confirmEndTurn, readyAndPass } from '../turnReady';
import type { ClaimView, DealSuggestion, Order, PeaceProposal, PlayerView, TreatyKind, WarFront } from '../types';
import { PeaceTalks } from './PeaceTalks';

let host: HTMLDivElement, root: Root, view: PlayerView, now = 1_000_000;
let quote: (kind: TreatyKind) => DealSuggestion;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  now += 1_000_000;
  vi.spyOn(performance, 'now').mockImplementation(() => now);
  paintAtOnce();
  host = document.body.appendChild(document.createElement('div')); root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  quote = () => ({ acceptable: true, gold: 0, affordable: true });
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

const tired = { total: 40, turns: 40, units: 0, cities: 0 };
const city = (id: number, legal: number, holder: number): ClaimView => ({ city: id, name: `City ${id}`, legal, holder, points: 1 });
const base = { id: 7, from: 1, to: 0, proposer: 2, created_turn: 1, respond_by: 3, relation_version: 0, consents: [1] };
/** A game with trades, an open offer of theirs, and (at War) the Limited wars front as the engine shows it to you. */
async function start({ offer, war, edit, answer = () => true }: { offer?: Partial<PeaceProposal>; war?: Partial<WarFront>; edit?(v: PlayerView): void; /** What they say to these cities. */ answer?(cities: number[]): boolean }) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  const s = client.debugState();
  meetAll(s); s.setup.deals = true; connectForTrade(s);
  s.players[0].gold = 500;
  if (war || offer?.kind === 'Peace') Object.assign(s.diplomacy!.relations.find((r) => r.a === 0 && r.b === 1)!, { state: 'War', war_id: 1, declarers: [1], effective_turn: 1, version: 0 });
  s.diplomacy!.proposals = offer ? [{ ...base, ...offer } as PeaceProposal] : [];
  view = client.view(0);
  // They have Iron to sell, and their offer can be accepted.
  view.diplomacy.spare_supply = Object.fromEntries(view.players.map((p) => [p.id, { Iron: 2 }]));
  for (const a of view.diplomacy.actions) if (a.order.type === 'RespondToProposal') a.blocked_reason = null;
  if (war) view.diplomacy.limited = { target: 1200, memory: 20, gold_percent: 0, conquests: [], wars: [{ enemy: 1, mine: tired, theirs: tired, joiners: [], enemy_joiners: [], cities: [], ...war }] };
  edit?.(view);
  const suggest = (_me: number, _to: number, kind: TreatyKind) => quote(kind);
  const priced = Object.assign(Object.create(Object.getPrototypeOf(client)), client, { suggestDealGold: suggest, suggestTradeGold: suggest, settlementAnswer: (_me: number, _to: number, cities: number[]) => ({ status: 'done' as const, value: answer(cities) }) });
  useGame.setState({ client: priced, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0,
    diplomacyTakeover: offer ? { mode: 'offer', id: 7 } : { mode: 'deal', team: 1, ...(war ? { kind: 'Peace' as const } : {}) } });
  act(() => root.render(<PeaceTalks />));
  now += 1000;
}
const $ = (id: string) => host.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
/** Their offer is read-only until you ask to change it. */
const openTerms = () => { now += 1000; act(() => $('answer-change')?.click()); };
/** A click made on purpose: well after the last change. On a city with a switch, its other side is pressed. */
const click = (id: string) => { if (id.startsWith('settle-')) openTerms(); now += 1000; act(() => ($(id)!.querySelector<HTMLButtonElement>('[aria-pressed=false]') ?? $(id)!).click()); };
const half = (title: string) => host.querySelector<HTMLElement>(`[aria-label="${title}"]`)!;
const press = (title: string, label: string) => { openTerms(); now += 1000; act(() => half(title).querySelector<HTMLButtonElement>(`button[aria-label^="${label}"]`)!.click()); };
const type = (title: string, label: string, text: string) => {
  openTerms();
  const box = half(title).querySelector<HTMLInputElement>(`input[aria-label*="${label}"]`)!;
  act(() => { Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(box, text); box.dispatchEvent(new Event('input', { bubbles: true })); });
  return box;
};
const orders = () => useGame.getState().orders[0]!;

/** The terms on the board, read off the screen: goods by amount (positive you give), and the cities that change owner. */
function shown() {
  const goods: Record<string, number> = {}, cities: number[] = [];
  for (const [title, sign] of [['You give', 1], ['You get', -1]] as const) {
    for (const li of half(title)?.querySelectorAll<HTMLElement>('.nt-rows [data-testid="deal-term"]') ?? []) goods[li.dataset.term!.split(':')[1]!] = sign * Number(li.querySelector('input')?.value ?? li.querySelector('.nt-amount')!.textContent);
  }
  for (const el of host.querySelectorAll<HTMLElement>('.pt-city[data-on]')) cities.push(Number(el.dataset.testid!.slice(7)));
  return { goods, cities: cities.sort((a, b) => a - b) };
}
const goodsOf = (t: { gold?: number; gpt?: number; food?: number; resources?: { resource: string; amount: number }[] }) =>
  Object.fromEntries([['gold', t.gold], ['gpt', t.gpt], ['food', t.food], ...(t.resources ?? []).map((r) => [r.resource, r.amount])].filter(([, n]) => n));
const sentGoods = (o: Order) => (o.type === 'ProposeTreaty' ? goodsOf({ gold: o.gold, gpt: o.gold_per_turn, food: o.food_per_turn, resources: o.resources }) : {});

const goods = { gold: -40, gold_per_turn: 3, food_per_turn: 2, resources: [{ resource: 'Iron' as const, amount: 1 }] };
it.each([['Trade', goods], ['OpenBorders', goods], ['Alliance', { gold: 25 }], ['Peace', { gold: -40 }]] as const)('%s: their offer is all on the board, and a counter sends what the board shows', async (kind, terms) => {
  await start({ offer: { kind, ...terms } as Partial<PeaceProposal> });
  expect(shown()).toEqual({ goods: goodsOf(offerTerms(view, view.diplomacy.proposals[0]!)), cities: [] });
  expect($('answer-accept')).not.toBeNull();
  press(terms.gold < 0 ? 'You give' : 'You get', '10 Gold more');
  const board = shown().goods;
  click('deal-propose');
  expect(orders()).toEqual([expect.objectContaining({ type: 'ProposeTreaty', to: 1, kind })]);
  expect(sentGoods(orders()[0]!)).toEqual(board);
});

// Sparta asks for unoccupied Sendai (city 9): your own front never lists it, since you can't ask for it.
const demand = { kind: 'Peace' as const, settlement: { cities: [9, 11], claims: [{ city: 9, legal: 0, holder: 0 }, { city: 10, legal: 2, holder: 0 }, { city: 11, legal: 0, holder: 2 }] } };
const front = { cities: [city(10, 2, 0), city(11, 0, 2), city(13, 2, 2)] };
it('Peace: a city of yours they ask for is on the board before Accept, and after Back', async () => {
  await start({ offer: demand, war: front });
  expect(shown().cities).toEqual([9, 11]);
  expect($('settle-9')!.textContent).toMatch(/They get it$/);
  expect([$('answer-accept'), $('answer-decline')].every(Boolean)).toBe(true);
  // Asking for a city of theirs is a counter-offer: core never lets you offer Sendai yourself, so it leaves the deal.
  click('settle-13');
  expect($('answer-accept')).toBeNull();
  expect(shown().cities).toEqual([11, 13]);
  // Nor can you put it back.
  expect($('settle-9-yes')!.disabled).toBe(true);
  now += 1000;
  click('answer-back');
  expect(shown().cities).toEqual([9, 11]);
  now += 1000;
  click('answer-accept');
  expect(orders()).toEqual([expect.objectContaining({ type: 'RespondToProposal', proposal: 7, accept: true })]);
});

it('Peace: taking off the city they ask for sends a counter without it', async () => {
  await start({ offer: demand, war: front });
  click('settle-9');
  const board = shown().cities;
  expect(board).toEqual([11]);
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: board }]);
});

it('Peace: every settlement you send is the board', async () => {
  await start({ war: front });
  for (const id of ['settle-13', 'settle-10', 'settle-11', 'settle-11']) click(id);
  const board = shown().cities;
  expect(board).toEqual([10, 13]);
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: board }]);
});

it('asking for a city drops the Gold their offer carried, and says so', async () => {
  await start({ offer: { kind: 'Peace', gold: -40 }, war: { cities: [city(13, 2, 2)] } });
  expect(shown().goods).toEqual({ gold: 40 });
  click('settle-13');
  expect(shown()).toEqual({ goods: {}, cities: [13] });
  expect($('answer-theirs')!.textContent).toContain('You pay 40 Gold.');
});

it('Back clears every amount typed over, not only Gold', async () => {
  await start({ offer: { kind: 'Trade', ...goods, gold: 60 } });
  type('You get', 'Gold a turn', '1000'); type('You get', 'Food a turn', '');
  type('You get', 'Iron', 'x'); type('You get', ': Gold', '5');
  now += 1000;
  click('answer-back');
  expect(shown().goods).toEqual(goodsOf(offerTerms(view, view.diplomacy.proposals[0]!)));
  expect(host.querySelector('.nt-term.bad')).toBeNull();
  expect($('deal-term-error')).toBeNull();
  expect($('answer-accept')!.disabled).toBe(false);
});

it('accepting an Alliance names the War and betrayal beside Accept, and a waived upkeep costs nothing', async () => {
  await start({ offer: { kind: 'Alliance' }, edit: (v) => {
    const accept = v.diplomacy.actions.find((a) => a.order.type === 'RespondToProposal' && a.order.accept)!;
    Object.assign(accept, { upkeep: 1, betrayal: true, betrayed_teams: [3], new_wars: [{ team: 0, enemy: 3 }] });
    v.diplomacy.upkeep_waivers = [[1, 3]];
  } });
  const foot = host.querySelector('.nt-foot')!;
  const seen = [...foot.querySelectorAll('p')].filter((p) => !p.closest('.sr-only')).map((p) => p.textContent).join(' ');
  expect(seen).toMatch(/join the war against/);
  expect(seen).toMatch(/Betrayal: .+ won't ally with you for 20 turns/);
  expect(half('You give').textContent).toContain('No upkeep for now');
  expect(half('You give').textContent).not.toContain('1 Gold a turn');
  expect(host.querySelector('section[aria-label="You"]')!.textContent).not.toContain('→');
});

it.each([['Gold they won’t pay', 0, null], ['Gold they would pay', -50, 'Drop Open Borders']] as const)('Drop a treaty only when they take the exact trade left: %s', async (_, price, label) => {
  quote = (kind) => (kind === 'Trade' ? { acceptable: true, gold: price, affordable: true } : { acceptable: false, gold: 0, affordable: false });
  await start({});
  expect($('deal-kind-OpenBorders')!.getAttribute('aria-pressed')).toBe('true');
  click('deal-they-give-add-gold');
  expect($('deal-drop')?.textContent ?? null).toBe(label);
  if (!label) return expect(host.textContent).not.toContain('still trade without it');
  click('deal-drop');
  expect($('deal-verdict')!.dataset.verdict).toBe('yes');
});

it('Drop a treaty works for Food on either side', async () => {
  quote = (kind) => (kind === 'Trade' ? { acceptable: true, gold: 0, affordable: true } : { acceptable: false, gold: 0, affordable: false });
  await start({});
  click('deal-they-give-add-food');
  expect($('deal-drop')!.textContent).toBe('Drop Open Borders');
});

it.each([true, false])('an ordinary Peace says Offer Peace (they would sign: %s)', async (acceptable) => {
  quote = () => ({ acceptable, gold: 0, affordable: true });
  await start({ war: {} });
  expect($('deal-propose')!.textContent).toBe('Offer Peace');
});

// One guard for every table: buttons that have just appeared, moved or changed take nothing for a moment, whatever changed them.
const foot = () => [...host.querySelectorAll<HTMLButtonElement>('.nt-foot .nt-acts button')];
const fix = () => { now += 1000; act(() => foot()[0]!.click()); };
/** The second click of a double click, on every button now under the table, and both answer keys. */
const secondClick = () => {
  now += 95;
  for (const b of foot()) act(() => b.click());
  for (const key of ['a', 'd']) act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true })); });
};
const again = () => { act(() => root.unmount()); root = createRoot(host); };
const gold40 = { offer: { kind: 'Peace' as const, gold: -40 }, war: { cities: [city(13, 2, 2)] } };
const routes: [string, () => Promise<unknown>, () => void][] = [
  ['Drop a treaty', async () => { quote = (k) => ({ acceptable: k === 'Trade', gold: -50, affordable: true }); await start({}); click('deal-they-give-add-gold'); }, () => click('deal-drop')],
  ['What would it take?', async () => { quote = () => ({ acceptable: true, gold: 20, affordable: true }); await start({}); }, () => click('deal-suggest')],
  ['Drop a city', async () => { await start({ war: { cities: [city(10, 2, 0), city(13, 2, 2)] }, answer: (cs) => cs.length < 2 }); click('settle-10'); click('settle-13'); }, fix],
  ['Drop the last city', async () => { await start({ ...gold40, answer: (cs) => !cs.length }); click('settle-13'); }, fix],
  ['× on the last city', async () => { await start(gold40); click('settle-13'); }, () => click('settle-13')],
  ['Back to their offer', async () => { await start({ offer: { kind: 'Trade', gold: 60 } }); press('You get', '10 Gold more'); }, () => click('answer-back')],
  ['a counter-offer begun', async () => { await start({ offer: { kind: 'Trade', gold: 60 } }); }, () => press('You get', '10 Gold more')],
  ['Change terms', async () => { await start({ offer: { kind: 'Trade', gold: 60 } }); }, () => click('answer-change')],
  ['the table opening', async () => { await start({ offer: { kind: 'Alliance' } }); }, () => { again(); act(() => root.render(<PeaceTalks />)); }],
];
it.each(routes)('%s: the second click of a double click sends nothing, and one more click sends one order', async (_, open, change) => {
  await open();
  now += 1000;
  change();
  secondClick();
  expect(orders()).toEqual([]);
  expect(host.querySelector('dialog.nt')).not.toBeNull();
  expect(foot().every((b) => b.getAttribute('aria-disabled') === 'true')).toBe(true);
  now += 1000;
  act(() => ($('answer-accept') ?? $('deal-propose') ?? $('settlement-propose'))!.click());
  expect(orders()).toHaveLength(1);
});

const mouse = (b: Element, type: string, detail: number) => act(() => { b.dispatchEvent(new (type === 'pointerdown' ? PointerEvent : MouseEvent)(type, { detail, bubbles: true, cancelable: true })); });
const send = () => $('settlement-propose')!;
/** A city too many on the table, and its fix just taken. */
const fixed = async () => { await routes[2]![1](); now += 1000; mouse(foot()[0]!, 'pointerdown', 0); mouse(foot()[0]!, 'mousedown', 1); mouse(foot()[0]!, 'click', 1); };

it('a slow double click never sends, and a press is judged by when it was made', async () => {
  await fixed();
  // The second click of the same double click, after the wait.
  now += 450;
  mouse(send(), 'pointerdown', 0); mouse(send(), 'mousedown', 2); mouse(send(), 'click', 2);
  expect(orders()).toEqual([]);
  // Pressed before the wait was over, let go after it.
  now += 100;
  mouse(send(), 'pointerdown', 0); mouse(send(), 'mousedown', 1);
  now += 1000;
  mouse(send(), 'click', 1);
  expect(orders()).toEqual([]);
  now += 1000;
  mouse(send(), 'pointerdown', 0); mouse(send(), 'mousedown', 1); mouse(send(), 'click', 1);
  expect(orders()).toHaveLength(1);
});

it('a key held from before never presses a new button, and a screen reader’s press does', async () => {
  await fixed();
  const key = (type: string, name: string, repeat = false) => { const e = new KeyboardEvent(type, { key: name, repeat, bubbles: true, cancelable: true }); send().dispatchEvent(e); return e.defaultPrevented; };
  for (const name of ['Enter', ' ']) {
    now += 1000;
    expect(key('keydown', name)).toBe(false);
    expect(key('keydown', name, true)).toBe(true);
    expect(key('keyup', name)).toBe(false);
  }
  // No pointer and no key: only the press itself.
  mouse(send(), 'click', 0);
  expect(orders()).toHaveLength(1);
});

const press1 = (b: Element) => { mouse(b, 'pointerdown', 0); mouse(b, 'mousedown', 1); mouse(b, 'click', 1); };

it.each(['a', 'd'])('%s waits for the answers whatever has the focus, which keeps its own keys', async (name) => {
  await start(gold40);
  openTerms();
  const plus = () => [...host.querySelectorAll<HTMLButtonElement>('.nt-term button')].find((b) => b.textContent === '+' || /more/.test(b.getAttribute('aria-label') ?? ''))!;
  const key = (k: string) => { const e = new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }); act(() => { plus().dispatchEvent(e); }); return e.defaultPrevented; };
  now += 1000;
  press1(plus());
  // The amount set back to theirs: their offer is there to answer again, with its fields still open.
  press('You give', '10 Gold less');
  now += 95;
  key(name);
  expect(orders()).toEqual([]);
  expect(key('Enter')).toBe(false);
  now += 1000;
  key(name);
  expect(orders()).toEqual([expect.objectContaining({ type: 'RespondToProposal', accept: name === 'a' })]);
});

it('a click too early leaves the wait as it was', async () => {
  await fixed();
  now += 175;
  press1(send());
  now += 200;
  press1(send());
  expect(orders()).toHaveLength(1);
});

it('End turn anyway waits after a deal and explains a press begun too soon', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    await start({ offer: { kind: 'Alliance', gold: 25 } });
    press('You get', '10 Gold more');
    click('deal-propose');
    expect(orders()).toEqual([expect.objectContaining({ type: 'ProposeTreaty', kind: 'Alliance' })]);
    const toggleReady = vi.fn(async () => {});
    useGame.setState({ toggleReady });
    now += 95;
    act(readyAndPass);
    act(() => root.render(<EndTurnConfirmation onConfirm={confirmEndTurn} />));
    const confirm = host.querySelector<HTMLButtonElement>('.end-turn-actions button:last-child')!;
    expect.soft(confirm.disabled).toBe(true);
    mouse(confirm, 'pointerdown', 0); mouse(confirm, 'mousedown', 1);
    now += 250;
    act(() => vi.advanceTimersByTime(250));
    expect(confirm.disabled).toBe(false);
    mouse(confirm, 'click', 1);
    expect(toggleReady).not.toHaveBeenCalled();
    expect(useGame.getState().error).toMatch(/turn.*try again/i);
    act(readyAndPass);
    press1(host.querySelector('.end-turn-actions button:last-child')!);
    expect(toggleReady).toHaveBeenCalledTimes(1);
  } finally { vi.useRealTimers(); }
});

it('behind a table that has just closed, a new press works at once, the one that closed it does not, and ending the turn waits', async () => {
  await start({ offer: { kind: 'Alliance' } });
  const toggleReady = vi.fn(async () => {});
  useGame.setState({ toggleReady });
  const behind = document.body.appendChild(document.createElement('button')), pressed = vi.fn(() => commitReady(0));
  behind.addEventListener('click', pressed);
  now += 1000;
  const later = $('answer-later')!;
  mouse(later, 'pointerdown', 0); mouse(later, 'mousedown', 1);
  now += 60;
  mouse(later, 'click', 1);
  expect(host.querySelector('dialog.nt')).toBeNull();
  now += 95;
  mouse(behind, 'pointerdown', 0); mouse(behind, 'mousedown', 2); mouse(behind, 'click', 2);
  const held = new KeyboardEvent('keydown', { key: 'Enter', repeat: true, bubbles: true, cancelable: true });
  behind.dispatchEvent(held);
  expect(held.defaultPrevented).toBe(true);
  expect(pressed).not.toHaveBeenCalled();
  press1(behind);
  expect(pressed).toHaveBeenCalledTimes(1);
  expect(toggleReady).not.toHaveBeenCalled();
  now += 250;
  press1(behind);
  expect(toggleReady).toHaveBeenCalledTimes(1);
  behind.remove();
});

it('Return to the map works behind a closed table however slowly the screen is drawn, and neither ends the turn nor presses a button there', async () => {
  await start({ offer: { kind: 'Alliance' } });
  const toggleReady = vi.fn(async () => {});
  useGame.setState({ toggleReady });
  const map = document.body.appendChild(document.createElement('div')), row = document.body.appendChild(document.createElement('button')), got = vi.fn();
  for (const e of [map, row]) e.addEventListener('keydown', got);
  const enter = (at: Element, repeat = false) => { const e = new KeyboardEvent('keydown', { key: 'Enter', repeat, bubbles: true, cancelable: true }); act(() => { at.dispatchEvent(e); }); return e.defaultPrevented; };
  now += 1000;
  // No frame comes after the table has closed.
  vi.stubGlobal('requestAnimationFrame', () => 0);
  press1($('answer-later')!);
  expect(host.querySelector('dialog.nt')).toBeNull();
  now += 20;
  expect(enter(map, true)).toBe(true);
  expect(enter(row)).toBe(true);
  expect(got).not.toHaveBeenCalled();
  expect(enter(map)).toBe(false);
  expect(got).toHaveBeenCalledTimes(1);
  act(() => commitReady(0));
  expect(toggleReady).not.toHaveBeenCalled();
  expect(useGame.getState().error).toMatch(/turn.*try again/i);
  map.remove(); row.remove();
});

it.each([-40, 0])('the last city asked for goes back to their whole offer, by × or by the fix (%s Gold)', async (gold) => {
  for (const take of [() => click('settle-13'), fix]) {
    again();
    await start({ offer: { kind: 'Peace', gold }, war: { cities: [city(13, 2, 2)] }, answer: (cs) => !cs.length });
    click('settle-13');
    now += 1000;
    expect(foot()[0]!.textContent).toBe('Drop City 13');
    take();
    expect(host.querySelector('#answer-headline')!.textContent).not.toContain('counter-offer');
    expect([$('answer-accept'), $('answer-decline')].every(Boolean)).toBe(true);
    expect(shown()).toEqual({ goods: gold ? { gold: 40 } : {}, cities: [] });
  }
});

const theirGold = () => host.querySelector('.nt-lead.them')!.textContent!;
it('their treasury is the one that pays: the member who made the offer, and nobody’s until someone accepts yours', async () => {
  const rich = (v: PlayerView) => { v.players.find((p) => p.id === 3)!.team = 1; v.players.find((p) => p.id === 2)!.gold = 7; v.players.find((p) => p.id === 3)!.gold = 123; };
  await start({ offer: { kind: 'Peace', gold: 40, proposer: 3 }, edit: rich });
  expect(theirGold()).toContain('123 → 83 Gold');
  expect(theirGold()).not.toContain('7 Gold');
  // Your counter is for whichever of them accepts.
  press('You get', '10 Gold more');
  expect(theirGold()).not.toContain('→');
  for (const n of ['7 Gold', '123 Gold']) expect(theirGold()).toContain(n);
  again();
  await start({ edit: rich });
  expect($('deal-they-give-add-gold')!.textContent).not.toContain('up to');
  click('deal-they-give-add-gold');
  expect(theirGold()).not.toContain('→');
});

it('says a counter-offer is possible only when something can change', async () => {
  const says = () => host.querySelector('.nt-foot')!.textContent;
  await start({ offer: { kind: 'Peace' }, war: { cities: [] }, edit: (v) => { v.diplomacy.deals = false; } });
  expect(says()).not.toMatch(/Change any/);
  expect($('answer-change')).toBeNull();
  // Their offer can be signed, but no other Peace can be offered now.
  const shut = (v: PlayerView) => { v.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === 1)!.blocked_reason = 'The War ends this turn'; };
  for (const offer of [{ kind: 'Peace' as const, gold: -40 }, demand]) {
    again();
    await start({ offer, war: offer === demand ? front : { cities: [city(13, 2, 2)] }, edit: shut });
    expect(says()).not.toMatch(/Change any/);
    expect($('answer-change')).toBeNull();
    expect(host.querySelectorAll(':is(.nt-halves, .pt-terms) :is(button, input)')).toHaveLength(0);
    if (offer === demand) { expect(shown().cities).toEqual([9, 11]); expect($('settle-13')).toBeNull(); }
    else expect(half('You give').textContent).toContain('40');
    expect($('answer-accept')!.disabled).toBe(false);
  }
});

it.each([
  ['a plain Peace', { offer: { kind: 'Peace' as const } }],
  ['a Peace while they hold cities you could ask for', { offer: { kind: 'Peace' as const }, war: { cities: [city(13, 2, 2)] } }],
  ['a settlement', { offer: demand, war: front }],
  ['Open Borders', { offer: { kind: 'OpenBorders' as const } }],
  ['a Trade', { offer: { kind: 'Trade' as const, gold: 60 } }],
])('%s shows only their terms until you change them', async (_, game) => {
  await start(game);
  const theirs = shown(), text = () => host.querySelector('.nt-deal')!.textContent;
  expect(host.querySelectorAll(':is(.nt-halves, .pt-terms) :is(button, input), .nt-pact')).toHaveLength(0);
  expect(text()).not.toMatch(/You could|Change any|Ask for it/);
  openTerms();
  expect(text()).toMatch(/You could|Ask for it/);
  expect($('answer-change')).toBeNull();
  expect(document.activeElement!.matches(':is(.nt-pacts, .nt-halves, .pt-terms) :is(button, input)')).toBe(true);
  // Nothing has changed yet, so their offer can still be accepted.
  expect($('answer-accept')).not.toBeNull();
  expect(shown()).toEqual(theirs);
});

it('when no treaty can be offered back, Change terms still lets you answer with a Trade', async () => {
  await start({ offer: { kind: 'Alliance', gold: 25 }, edit: (v) => {
    for (const a of v.diplomacy.actions) if (a.order.type === 'ProposeTreaty' && a.order.to === 1 && a.order.kind !== 'Trade') a.blocked_reason = 'Not now';
  } });
  expect(host.querySelector('.nt-halves button')).toBeNull();
  openTerms();
  expect(document.activeElement?.getAttribute('aria-label')).toMatch(/^Remove Alliance/);
  press('You give', 'Remove Alliance');
  expect($('deal-propose')).not.toBeNull();
  expect(host.querySelector('.nt-rows .nt-sign')).toBeNull();
});

it('an Alliance you can only accept or decline has no agreement button', async () => {
  await start({ offer: { kind: 'Alliance' }, edit: (v) => { v.diplomacy.deals = false; } });
  expect($('deal-kind-Alliance')).toBeNull();
  expect(half('You give').textContent).toContain('Alliance');
});

it('a changed Peace still says Offer Peace, and warns that it ends their offer', async () => {
  await start({ offer: { kind: 'Peace', gold: -40 } });
  press('You give', '10 Gold less');
  expect($('deal-propose')!.textContent).toBe('Offer Peace');
  expect(host.querySelector('#answer-headline')!.textContent).toContain('Your counter-offer');
  expect($('answer-note')!.textContent).toBe('Sending a counter-offer ends their offer.');
  again();
  // Every city goes home: a counter to their demands that asks for nothing.
  await start({ offer: demand, war: front });
  click('settle-9'); click('settle-11');
  expect($('settlement-propose')!.textContent).toBe('Send counter-offer');
  expect(host.querySelector('#answer-headline')!.textContent).toContain('Your counter-offer');
  expect($('deal-window')!.textContent).toMatch(/^Sent when you end the turn\. It replaces .+ offer\./);
});

it.each([false, true])('the buttons are on again after a moment (mounted twice: %s)', async (twice) => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  try {
    await start({ offer: { kind: 'Alliance' } });
    again();
    act(() => root.render(twice ? <StrictMode><PeaceTalks /></StrictMode> : <PeaceTalks />));
    expect($('answer-accept')!.getAttribute('aria-disabled')).toBe('true');
    vi.advanceTimersByTime(250);
    expect($('answer-accept')!.getAttribute('aria-disabled')).toBeNull();
  } finally { vi.useRealTimers(); }
});
