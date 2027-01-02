// @vitest-environment happy-dom
// What is paid on the peace table: locks, what the game fills in, the limits, and the buttons that follow (#4506).
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { deliberateClicks } from '../test/deliberateClicks';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import { useGame } from '../store';
import type { CityId, ClaimView, Concession, PeaceProposal, PlayerView, WarFront } from '../types';
import { PeaceTalks } from './PeaceTalks';

let host: HTMLDivElement, root: Root, view: PlayerView;
/** What they would sign, and what the engine would fill in. */
let signs: (cities: CityId[], pay: Concession | null) => boolean, fills: { concession: Concession | null; below_line?: boolean }, asked: unknown[];
const THEM = 2, tired = { total: 40, turns: 40, units: 0, cities: 0 };
const city = (id: number, legal: number, holder: number): ClaimView => ({ city: id, name: `City ${id}`, legal, holder, points: 400 });
const goods = { Coal: 8 };
const payments = (payer: number, recipient: number) => [{ payer, recipient, elsewhere: goods, cities: [], owed: {} }] as unknown as WarFront['payments'];
const demand = (concession: Concession): PeaceProposal => ({ id: 7, kind: 'Peace', from: 1, to: 0, proposer: THEM, created_turn: 1, respond_by: 4, relation_version: 0, consents: [1],
  settlement: { cities: [], claims: [{ city: 12, legal: 0, holder: THEM }], concession } }) as PeaceProposal;

beforeEach(async () => {
  deliberateClicks();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  host = document.body.appendChild(document.createElement('div')); root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
  signs = () => true; fills = { concession: null }; asked = [];
});
afterEach(() => { act(() => root.unmount()); host.remove(); vi.unstubAllGlobals(); });

async function open(front: Partial<WarFront>, offer?: PeaceProposal) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo'));
  meetAll(client.debugState());
  view = client.view(0);
  for (const p of view.players) { p.gold = 340; if (p.id === THEM) p.is_human = false; }
  view.diplomacy.spare_supply = { [THEM]: { Coal: 50, Iron: 0 } };
  view.diplomacy.relations = [{ a: 0, b: 1, state: 'War', effective_turn: 1, guarantee_until: 0, version: 0, war_id: 1, declarers: [0] }];
  view.diplomacy.actions = [{ order: { type: 'ProposeTreaty', to: 1, kind: 'Peace' }, effective_turn: 3, blocked_reason: null },
    ...(offer ? [true, false].map((accept) => ({ order: { type: 'RespondToProposal', proposal: 7, accept }, effective_turn: 3, blocked_reason: null })) : [])] as never;
  view.diplomacy.proposals = offer ? [offer] : [];
  view.diplomacy.limited = { target: 1200, memory: 20, gold_percent: 0, conquests: [], wars: [{ enemy: 1, mine: tired, theirs: tired, joiners: [], enemy_joiners: [], cities: [city(10, THEM, 0), city(11, THEM, 0)], payments: payments(THEM, 0), ...front }] };
  const answers = Object.assign(Object.create(Object.getPrototypeOf(client)), client, {
    settlementAnswer: (_me: number, _to: number, cities: CityId[], pay?: Concession | null) => ({ status: 'done' as const, value: signs(cities, pay ?? null) }),
    settlementFill: (_me: number, ask: unknown) => { asked.push(ask); return { status: 'done' as const, value: { kind: 'filled' as const, ...fills } }; },
  });
  useGame.setState({ client: answers, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0,
    diplomacyTakeover: offer ? { mode: 'offer', id: 7 } : { mode: 'deal', team: 1, kind: 'Peace' } });
  act(() => root.render(<PeaceTalks />));
}
const $ = (id: string) => host.querySelector<HTMLButtonElement>(`[data-testid="${id}"]`);
const click = (id: string) => act(() => $(id)!.click());
const amount = (id: string) => Number($(id)!.querySelector('input')!.value);
const locked = (id: string) => $(id)!.getAttribute('aria-pressed') === 'true';
const orders = () => useGame.getState().orders[0];
const pay = (over: Partial<Concession>): Concession => ({ payer: THEM, recipient: 0, ...over });
const coal = (n: number) => ({ resource: { resource: 'Coal' as const, amount: n } });

it('says what a mission of yours needs from this Peace, and nothing before the army did its part', async () => {
  const asks = (taken: CityId[], claimed?: CityId[]) => ({ player: 0, chapter: 5, route: 1, status: 'active', demand: { payer: THEM, gold: 100, gold_per_turn: 5, fought: true, taken, claimed } }) as never;
  await open({});
  expect($('settle-mission')).toBeNull();
  const show = (m: never) => act(() => useGame.setState({ views: [{ ...view, players: view.players.map((p) => (p.id === 0 ? { ...p, faction: 'Germany' } : p)), missions: [m] } as PlayerView] }));
  show(asks([]));
  expect($('settle-mission')).toBeNull();
  show(asks([10]));
  expect($('settle-mission')!.textContent).toMatch(/^Mission “Stay until they pay”: give back .+ for 100 Gold, or 5 Gold a turn\.$/);
  show(asks([10], [11]));
  expect($('settle-mission')!.textContent).toMatch(/, but not .+: that would count for an older mission\.$/);
});

it('keeps a city and what is locked, and fills in only the rest', async () => {
  await open({});
  expect($('deal-verdict')!.textContent).toContain('You ask for nothing yet.');
  click('settle-10-yes');
  click('pay-coal');
  expect([locked('lock-gold'), locked('lock-resource')]).toEqual([false, true]);
  // Four for the one city that goes back.
  for (let i = 0; i < 6; i++) act(() => $('pay-resource')!.querySelector<HTMLButtonElement>('button[aria-label="1 Coal more"]')?.click());
  expect(amount('pay-resource')).toBe(4);
  fills = { concession: pay({ gold: 180, ...coal(4) }) };
  click('settle-ask');
  expect(asked).toEqual([{ cities: [10], payer: THEM, recipient: 0, impose: false, locks: { resource: { term: { resource: 'Coal', amount: 4 } } } }]);
  expect([amount('pay-gold'), amount('pay-resource'), locked('lock-gold')]).toEqual([180, 4, false]);
  expect($('pay-gold')!.textContent).toContain('Added for you');
  expect($('deal-verdict')!.textContent).toContain('180 Gold added.');
  expect($('settle-ask')).toBeNull();
  expect($('settle-most')!.textContent).toBe('They won’t pay more');
  // Changing it by hand takes the tag off and locks it, and the question is back.
  act(() => $('pay-gold')!.querySelector<HTMLButtonElement>('button[aria-label="10 Gold less"]')!.click());
  expect($('pay-gold')!.textContent).not.toContain('Added for you');
  expect(locked('lock-gold')).toBe(true);
  expect($('settle-ask')).toBeNull();
  expect(host.querySelector('.nt-foot')!.textContent).toContain('Unlock a payment to ask for more');
  click('lock-gold');
  expect($('settle-ask')).not.toBeNull();
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10], concession: pay({ gold: 170, ...coal(4) }) }]);
});

it('asks for Gold each turn: a switch like the resource’s, its own limit, lock and terms', async () => {
  await open({});
  const switched = (id: string) => $(id)!.getAttribute('aria-pressed') === 'true';
  expect([switched('gold-once'), switched('gold-turn')]).toEqual([true, false]);
  expect($('pay-gold')!.textContent).toContain('up to 340');
  click('gold-turn');
  // Looking at the other form asks for nothing yet. Two cities go back, so ten a turn at most.
  expect([switched('gold-turn'), amount('pay-gold'), locked('lock-gold')]).toEqual([true, 0, false]);
  expect($('pay-gold')!.textContent).toContain('up to 10 a turn');
  for (let i = 0; i < 12; i++) act(() => $('pay-gold')!.querySelector<HTMLButtonElement>('button[aria-label="1 Gold more"]')?.click());
  expect([amount('pay-gold'), locked('lock-gold')]).toEqual([10, true]);
  expect($('pay-terms')!.textContent).toContain('10 Gold a turn for 30 turns, up to 300 Gold. It stops if War returns.');
  fills = { concession: pay({ gold_per_turn: 10, ...coal(4) }) };
  click('settle-ask');
  expect(asked).toMatchObject([{ locks: { gold: { amount: 10, each_turn: true } } }]);
  expect($('pay-terms')!.textContent).toContain('10 Gold and 4 Coal a turn for 30 turns. It stops if War returns.');
  click('settle-10-yes');
  expect(amount('pay-gold')).toBe(5);
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [10], concession: pay({ gold_per_turn: 5, ...coal(4) }) }]);
});

it('fills in Gold each turn when that is what they would pay, and names it', async () => {
  await open({});
  fills = { concession: pay({ gold_per_turn: 8 }) };
  click('settle-ask');
  expect($('gold-turn')!.getAttribute('aria-pressed')).toBe('true');
  expect($('deal-verdict')!.textContent).toContain('8 Gold a turn added.');
});

it('an imposed Peace can ask an empire without Gold to pay each turn', async () => {
  await open({ impose: true });
  act(() => { view = { ...view, players: view.players.map((p) => (p.id === THEM ? { ...p, gold: 0 } : p)) }; useGame.setState({ views: [view] }); });
  expect($('pay-gold')).toBeNull();
  click('settle-10-no'); click('settle-11-no');
  click('gold-turn');
  act(() => $('pay-gold')!.querySelector<HTMLButtonElement>('button[aria-label="1 Gold more"]')!.click());
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [], impose: true, concession: pay({ gold_per_turn: 1 }) }]);
});

it('an empty row can be locked: it is not asked for', async () => {
  await open({});
  click('lock-gold');
  expect($('pay-gold')!.textContent).toContain('You won’t ask for Gold');
  click('settle-ask');
  expect(asked).toMatchObject([{ locks: { gold: { amount: 0 } } }]);
  click('lock-resource');
  expect($('pay-resource')!.textContent).toContain('You won’t ask for one');
});

it('says so when the coalition line stops it, not that they won’t pay more', async () => {
  await open({});
  fills = { concession: pay({ gold: 200 }), below_line: true };
  click('settle-ask');
  expect($('deal-verdict')!.textContent).toContain('More payment would take you over the coalition line.');
  expect($('settle-most')!.textContent).toBe('Stopped below the coalition line');
});

it('offers the smallest change to a locked amount they won’t pay', async () => {
  signs = (_c, p) => (p?.gold ?? 0) <= 100;
  await open({});
  const input = $('pay-gold')!.querySelector('input')!;
  act(() => { Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input, '160'); input.dispatchEvent(new Event('input', { bubbles: true })); });
  expect($('deal-verdict')!.textContent).toContain('Your locked terms are already too much');
  expect($('settle-fix')!.textContent).toBe('Change locked Gold to 100');
  click('settle-fix');
  expect(amount('pay-gold')).toBe(100);
  expect($('deal-verdict')!.dataset.verdict).toBe('yes');
});

it('lowers an amount when a kept city lowers its limit, and brings it back', async () => {
  await open({});
  click('pay-coal');
  for (let i = 0; i < 9; i++) act(() => $('pay-resource')!.querySelector<HTMLButtonElement>('button[aria-label="1 Coal more"]')?.click());
  expect(amount('pay-resource')).toBe(8);
  click('settle-10-yes');
  expect(amount('pay-resource')).toBe(4);
  click('settle-11-yes');
  expect($('pay-terms')!.textContent).toBe('Give back at least one city to ask for payment.');
  expect($('pay-coal')!.disabled).toBe(true);
  click('settle-10-no'); click('settle-11-no');
  expect(amount('pay-resource')).toBe(8);
});

it('imposes a payment without asking them, and says it can come in short', async () => {
  signs = () => false;
  await open({ impose: true });
  click('settle-10-no'); click('settle-11-no');
  act(() => $('pay-gold')!.querySelector<HTMLButtonElement>('button[aria-label="10 Gold more"]')!.click());
  expect($('pay-terms')!.textContent).toContain('Up to 10 Gold at once.');
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [], impose: true, concession: pay({ gold: 10 }) }]);
});

it('has nothing to fill in, and no locks, against a player', async () => {
  await open({});
  act(() => { view = { ...view, players: view.players.map((p) => (p.id === THEM ? { ...p, is_human: true } : p)) }; useGame.setState({ views: [view] }); });
  expect(host.querySelector('.pt-lock')).toBeNull();
  expect($('settle-ask')).toBeNull();
});

it('the loser reads the payment asked of them, and can offer less', async () => {
  signs = (_c, p) => (p?.resource?.amount ?? 0) >= 3;
  const theirs: Concession = { payer: 0, recipient: THEM, ...coal(4) };
  await open({ cities: [city(12, 0, THEM)], payments: payments(0, THEM) }, demand(theirs));
  expect(host.querySelector('#answer-headline')!.textContent).toMatch(/demands? payment$/);
  // Read first: only what they ask for, with nothing to press or choose (#4611).
  expect(host.querySelectorAll('.pt-terms :is(button, input)')).toHaveLength(0);
  expect($('settle-12')!.textContent).toContain('Returns to you');
  // The first line says the whole deal (#5029).
  expect($('offer-deal')!.textContent).toBe('You pay 4 Coal a turn for 30 turns to get City 12 back.');
  expect($('settle-count')!.textContent).toBe('1 returns to you');
  expect($('pay-gold')).toBeNull();
  expect($('pay-resource')!.textContent).toMatch(/^Coal ?a turn for 30 turns\. You make 8 a turn4$/);
  click('answer-change');
  expect(document.activeElement!.closest('.pt-terms')).not.toBeNull();
  expect(host.querySelector('.pt-lock')).toBeNull();
  // Never how the winner stands among those it knows.
  expect(host.querySelector('.pt-risk')!.textContent).not.toContain('empires you know');
  act(() => $('pay-resource')!.querySelector<HTMLButtonElement>('button[aria-label="1 Coal less"]')!.click());
  expect($('pay-resource')!.textContent).toMatch(/asked for 4\. You make 8 a turn/);
  expect($('deal-verdict')!.textContent).toContain('You offer 3 Coal a turn instead of 4.');
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [], concession: { payer: 0, recipient: THEM, ...coal(3) } }]);
});

it('the loser reads what its own income leaves free, and the limit for each city apart', async () => {
  const mine = (gold_free: number) => ({ cities: [city(12, 0, THEM)], payments: payments(0, THEM)!.map((r) => ({ ...r, gold_free })) });
  const note = () => $('pay-gold')!.querySelector('small')!.textContent;
  await open(mine(40), demand({ payer: 0, recipient: THEM, gold_per_turn: 5 }));
  expect(note()).toBe('a turn for 30 turns. You have 40 a turn free');
  click('answer-change');
  expect(note()).toBe('Up to 5 a turn');
  act(() => $('pay-gold')!.querySelector<HTMLButtonElement>('button[aria-label="1 Gold less"]')!.click());
  expect(note()).toMatch(/ asked for 5 a turn\. Up to 5 a turn$/);
});

it('the loser with less income than the limit reads what it has', async () => {
  await open({ cities: [city(12, 0, THEM)], payments: payments(0, THEM)!.map((r) => ({ ...r, gold_free: 3 })) }, demand({ payer: 0, recipient: THEM, ...coal(4) }));
  click('answer-change');
  click('gold-turn');
  more('pay-gold', '1 Gold');
  expect($('pay-gold')!.querySelector('small')!.textContent).toMatch(/ asked for no Gold\. You have 3 a turn free$/);
});

/** Their offer to hand your city back, asking for nothing. */
const gift = (cities: CityId[] = [], more: object[] = []) => ({ ...demand(pay({})), settlement: { cities, claims: [{ city: 12, legal: 0, holder: THEM }, ...more] } }) as PeaceProposal;
const more = (row: string, what: string) => act(() => $(row)!.querySelector<HTMLButtonElement>(`button[aria-label="${what} more"]`)!.click());

it.each([['Gold', () => more('pay-gold', '10 Gold'), { gold: 10 }], ['a resource', () => click('pay-coal'), coal(1)]])('adding only %s to an offer without a payment is a counter-offer', async (_, edit, sent) => {
  await open({ cities: [city(12, 0, THEM)], payments: payments(0, THEM) }, gift());
  expect($('settlement-propose')).toBeNull();
  expect($('pay-terms')).toBeNull();
  click('answer-change');
  edit();
  expect(host.querySelector('#answer-headline')!.textContent).toContain('Your counter-offer');
  click('settlement-propose');
  expect(orders()).toEqual([{ type: 'ProposeSettlement', to: 1, cities: [], concession: { payer: 0, recipient: THEM, ...sent } }]);
});

it('a counter-offer never holds a free city of yours that they asked for', async () => {
  await open({ cities: [city(12, 0, THEM)], payments: payments(0, THEM) }, gift([30], [{ city: 30, legal: 0, holder: 0 }]));
  expect($('settlement-propose')).toBeNull();
  click('answer-change');
  more('pay-gold', '10 Gold');
  click('settlement-propose');
  expect(orders()).toMatchObject([{ cities: [], concession: { gold: 10 } }]);
});

it('says the War goes on without a deal, whatever you offer to pay', async () => {
  await open({ cities: [city(10, THEM, 0), city(12, 0, THEM)], payments: [...payments(THEM, 0)!, ...payments(0, THEM)!] }, gift());
  click('answer-change');
  more('pay-gold', '10 Gold');
  expect($('settle-no-deal')!.textContent).toBe('Without a deal, the War goes on.');
});

/** Their team is two empires, 2 and 3, and you hold a city of each. */
async function two(human: number[] = [], over: Partial<WarFront> = {}) {
  await open({});
  const said: number[] = [];
  act(() => {
    const third = { ...view.players.find((p) => p.id === THEM)!, id: 3, faction: 'Rome' as const, gold: 200 };
    view = { ...view, players: [...view.players.filter((p) => p.id !== 3), third].map((p) => (p.id === THEM || p.id === 3 ? { ...p, team: 1, alive: true, is_human: human.includes(p.id) } : p)),
      diplomacy: { ...view.diplomacy, spare_supply: { [THEM]: { Coal: 50 }, 3: { Coal: 50 } } as never, limited: { ...view.diplomacy.limited!, wars: [{ ...view.diplomacy.limited!.wars![0]!,
        cities: [city(10, THEM, 0), city(11, THEM, 0), city(20, 3, 0)], payments: [...payments(THEM, 0)!, ...payments(3, 0)!], ...over }] } } } as PlayerView;
    const client = useGame.getState().client!;
    useGame.setState({ views: [view], client: Object.assign(Object.create(client), { settlementAnswer: (_m: number, to: number, cs: CityId[], p?: Concession | null) => { said.push(to); return { status: 'done' as const, value: signs(cs, p ?? null) }; } }) });
  });
  // Another client closes the table.
  act(() => useGame.setState({ diplomacyTakeover: { mode: 'deal', team: 1, kind: 'Peace' } }));
  return said;
}
const pressed = () => $('pay-between')!.querySelector('[aria-pressed="true"]')!.textContent;

it('asks the empire that pays, and keeps the payment with it until you choose another', async () => {
  const said = await two();
  const first = pressed();
  more('pay-gold', '10 Gold');
  expect(said.at(-1)).toBe(THEM);
  // Two of three cities kept: the other empire now gets as many back, and the payment stays where it was.
  click('settle-10-yes');
  expect([pressed(), amount('pay-gold')]).toEqual([first, 10]);
  // None of theirs goes back: the payment is gone, not asked of the other one.
  click('settle-11-yes');
  expect(amount('pay-gold')).toBe(0);
  click('settle-11-no');
  expect(amount('pay-gold')).toBe(10);
  click('pay-between-3-0');
  expect(amount('pay-gold')).toBe(0);
  more('pay-gold', '10 Gold');
  expect(said.at(-1)).toBe(3);
  click('settle-ask');
  expect(asked.at(-1)).toMatchObject({ payer: 3 });
  click('settlement-propose');
  expect(orders()).toMatchObject([{ concession: { payer: 3, gold: 10 } }]);
});

it('gives no forecast for a player who would pay, though an AI empire is on their team', async () => {
  const said = await two([3]);
  click('pay-between-3-0');
  said.length = 0;
  more('pay-gold', '10 Gold');
  expect(said).not.toContain(3);
  expect($('deal-verdict')!.textContent).toMatch(/^Another player leads Rome/);
  expect($('settle-ask')).toBeNull();
});

it('blames the deal for the coalition line only when the deal crosses it', async () => {
  await open({});
  const points = (n: number) => act(() => { view = { ...view, diplomacy: { ...view.diplomacy, limited: { ...view.diplomacy.limited!, conquests: [{ team: 0, points: n, at_signing: n, at_answer: n }] as never } } }; useGame.setState({ views: [view] }); });
  const foot = () => host.querySelector('.nt-window')!.textContent;
  points(1300);
  expect($('risk-total')!.textContent).toBe('13 of 12');
  expect(foot()).not.toContain('takes you over');
  points(900);
  expect(foot()).not.toContain('takes you over');
  click('settle-10-yes');
  expect($('risk-total')!.textContent).toBe('13 of 12');
  expect(foot()).toContain('This deal takes you over the coalition line.');
});

it('names the teammate who gets a city back, in the sentence and on its row (#5029)', async () => {
  const mate = { ...city(12, 1, THEM) }, offer = demand({ payer: 0, recipient: THEM, gold: 40 });
  offer.settlement!.claims = [mate];
  await open({ cities: [mate], payments: payments(0, THEM) }, offer);
  expect($('offer-deal')!.textContent).toBe('You pay 40 Gold, and City 12 returns to Byzantium.');
  expect($('settle-12')!.textContent).toContain('Returns to Byzantium');
  expect($('settle-count')!.textContent).toBe('1 returns to Byzantium');
});
