import { expect, it } from 'vitest';
import { choose, chooseGold, concessionOf, fitPayment, lockedPart, locksOf, NO_PAYMENT, payLimits, paymentOf, payPairs, sameConcession, type Payment } from './settlementPayment';
import type { ClaimView, PaymentView, PlayerView, WarFront } from './types';

// You (player 0) hold three cities of player 1's: Coal comes from 10 and from land elsewhere.
const claim = (city: number, legal: number, holder: number) => ({ city, name: `City ${city}`, legal, holder, points: 400 }) as ClaimView;
const row = (over: Partial<PaymentView> = {}) => ({ payer: 1, recipient: 0, elsewhere: { Coal: 2 }, cities: [[10, { Coal: 4 }], [11, { Coal: 1 }]], owed: {}, ...over }) as unknown as PaymentView;
const spare = { Coal: 90, Iron: 7 };
const view = (gold = 340) => ({ me: 0, team: 0, turn: 40, tiles: [], units: [], cities: [],
  players: [{ id: 0, team: 0, faction: 'Rome', alive: true, gold: 500 }, { id: 1, team: 1, faction: 'Germany', alive: true, gold }],
  diplomacy: { relations: [], actions: [], proposals: [], spare_supply: { 1: spare } } }) as unknown as PlayerView;
const front = (over: Partial<WarFront> = {}) => ({ enemy: 1, cities: [claim(10, 1, 0), claim(11, 1, 0), claim(12, 1, 0)], payments: [row()], ...over }) as unknown as WarFront;
const pair = { payer: 1, recipient: 0 };
const limits = (cities: number[], f = front(), v = view()) => payLimits(v, f, pair, cities, []);

it('limits a signed payment to what the cities handed back can carry', () => {
  // All three go back: seven Coal a turn, in the four allowed for each city.
  expect(limits([])).toMatchObject({ returned: 3, gold: 340, goods: { Coal: { rate: 7, once: 90 }, Iron: { rate: 0, once: 7 } } });
  // The city you keep takes its Coal with it.
  expect(limits([10])).toMatchObject({ returned: 2, goods: { Coal: { rate: 3 } } });
  expect(limits([10, 12]).goods.Coal!.rate).toBe(3);
  // Coal owed elsewhere is not theirs to promise again.
  expect(limits([], front({ payments: [row({ owed: { Coal: 5 } } as never)] })).goods.Coal!.rate).toBe(2);
});

it('counts what your other orders promise each turn once', () => {
  const mine = { payer: 0, recipient: 1 }, f = front({ cities: [claim(10, 0, 1)], payments: [row({ ...mine, elsewhere: { Coal: 8 }, cities: [] })] as never });
  const v = { ...view(), economy: { gold: 500 }, diplomacy: { ...view().diplomacy, spare_supply: { 0: spare, 1: spare } } } as unknown as PlayerView;
  const stream = (amount: number, at_once = false) => ({ type: 'ProposeSettlement', to: 2, cities: [], concession: { payer: 0, recipient: 3, resource: { resource: 'Coal', amount }, at_once } }) as never;
  const rate = (...orders: never[]) => payLimits(v, f, mine, [], orders).goods.Coal!;
  expect(rate()).toMatchObject({ makes: 8, rate: 4 });
  // Eight a turn and four promised: this city still allows four.
  expect(rate(stream(4))).toMatchObject({ makes: 4, rate: 4 });
  expect(rate(stream(6))).toMatchObject({ makes: 2, rate: 2 });
  expect(rate(stream(6, true)).makes).toBe(8);
});

it('takes no payment for no city', () => {
  expect(limits([10, 11, 12])).toMatchObject({ returned: 0, gold: 0, goods: { Coal: { rate: 0, once: 0 } } });
});

it('limits an imposed payment further: half their Gold and 100 for each city, 40 goods for each', () => {
  expect(limits([10, 11], front({ impose: true }))).toMatchObject({ gold: 100, goods: { Coal: { once: 40 } } });
  expect(limits([], front({ impose: true }))).toMatchObject({ gold: 170, goods: { Coal: { once: 90 } } });
});

it('names a resource one side has not revealed as unknown, not as none', () => {
  expect(limits([]).goods.Oil).toMatchObject({ known: false, rate: 0, once: 0 });
});

it('pairs the owner of a city that goes back with its holder', () => {
  const team = { ...view(), players: [...view().players, { id: 2, team: 1, faction: 'Mongols', alive: true, gold: 10 }] } as unknown as PlayerView;
  const f = front({ cities: [claim(10, 1, 0), claim(20, 2, 0)], payments: [row(), row({ payer: 2 })] as never });
  expect(payPairs(team, f, 'get', [10])).toEqual([{ payer: 2, recipient: 0 }]);
  expect(payPairs(team, f, 'get', [20])).toEqual([pair]);
  expect(payPairs(team, f, 'get', [])).toHaveLength(2);
  expect(payPairs(team, f, 'get', [10, 20]), 'nobody can pay yet').toHaveLength(2);
  expect(payPairs(team, f, 'pay', [])).toEqual([]);
  expect(payPairs(team, f, null, [])).toEqual([]);
});

const coal: Payment = { ...NO_PAYMENT, gold: 200, goldLock: true, resource: 'Coal', amount: 6, resourceLock: true };
it('lowers an amount to a limit that a switched city lowers, and drops what can’t be paid at all', () => {
  expect(fitPayment(coal, limits([]))).toBe(coal);
  expect(fitPayment(coal, limits([10]))).toMatchObject({ gold: 200, amount: 3, resource: 'Coal', resourceLock: true });
  expect(fitPayment(coal, limits([10, 11, 12]))).toMatchObject({ gold: 0, goldLock: false, resource: null, amount: 0, resourceLock: false });
});

it('locks a resource by choosing it, in a form it can be paid in', () => {
  expect(choose(NO_PAYMENT, limits([]), 'Coal')).toMatchObject({ resource: 'Coal', atOnce: false, amount: 1, resourceLock: true });
  expect(choose(NO_PAYMENT, limits([]), 'Iron')).toMatchObject({ resource: 'Iron', atOnce: true, amount: 7 });
  expect(choose(coal, limits([]), 'Coal', true)).toMatchObject({ atOnce: true, amount: 6 });
});

it('sends only the locked parts as locks, and an empty locked row as none', () => {
  expect(locksOf(NO_PAYMENT)).toEqual({});
  expect(locksOf({ ...NO_PAYMENT, goldLock: true, resourceLock: true })).toEqual({ gold: { amount: 0 }, resource: 'none' });
  expect(locksOf(coal)).toEqual({ gold: { amount: 200 }, resource: { term: { resource: 'Coal', amount: 6 } } });
  expect(lockedPart({ ...coal, goldLock: false })).toMatchObject({ gold: 0, resource: 'Coal', amount: 6 });
});

it('writes a payment as the order carries it, and reads it back', () => {
  expect(concessionOf(NO_PAYMENT, pair)).toBeNull();
  expect(concessionOf(coal, null)).toBeNull();
  const sent = concessionOf({ ...coal, atOnce: true }, pair)!;
  expect(sent).toEqual({ payer: 1, recipient: 0, gold: 200, resource: { resource: 'Coal', amount: 6 }, at_once: true });
  expect(concessionOf(paymentOf(sent, true), pair)).toEqual(sent);
  expect(sameConcession(sent, { ...sent })).toBe(true);
  expect(sameConcession(sent, { ...sent, at_once: false })).toBe(false);
  expect(sameConcession(null, undefined)).toBe(true);
});

it('limits Gold each turn by the cities handed back, and never by what a rival seems to earn', () => {
  expect(limits([])).toMatchObject({ goldRate: 15 });
  expect(limits([10, 11])).toMatchObject({ goldRate: 5 });
  expect(limits([10, 11, 12]).goldRate).toBe(0);
  // Imposed or signed, rich or broke: the same.
  expect(limits([10], front({ impose: true }), view(0))).toMatchObject({ gold: 0, goldRate: 10 });
});

it('limits Gold each turn that you offer by your own income, less what your other orders promise', () => {
  const mine = { payer: 0, recipient: 1 };
  const rate = (gold_free: number | undefined, ...orders: object[]) => payLimits({ ...view(), economy: { gold: 500 }, diplomacy: { ...view().diplomacy, spare_supply: { 0: spare, 1: spare } } } as unknown as PlayerView,
    front({ cities: [claim(10, 0, 1), claim(11, 0, 1)], payments: [row({ ...mine, gold_free })] as never }), mine, [], orders as never[]).goldRate;
  expect([rate(40), rate(7), rate(0), rate(undefined)]).toEqual([10, 7, 0, 0]);
  expect(rate(12, { type: 'ProposeTreaty', to: 3, gold_per_turn: 4 })).toBe(8);
  expect(rate(12, { type: 'ProposeSettlement', to: 3, cities: [], concession: { payer: 0, recipient: 3, gold_per_turn: 5 } })).toBe(7);
  expect(rate(12, { type: 'ProposeSettlement', to: 3, cities: [], concession: { payer: 3, recipient: 0, gold_per_turn: 5 } })).toBe(10);
});

it('pays Gold in one form at a time, and keeps the form in the order, the locks and back', () => {
  const l = limits([10, 11]), once: Payment = { ...NO_PAYMENT, gold: 200 };
  const each = chooseGold(once, l, true);
  expect(each).toMatchObject({ gold: 5, goldEach: true, goldLock: true });
  expect(chooseGold(each, l, false)).toMatchObject({ gold: 100, goldEach: false });
  // Nothing is asked for just by looking at the other form.
  expect(chooseGold(NO_PAYMENT, l, true)).toMatchObject({ gold: 0, goldEach: true, goldLock: false });
  const sent = concessionOf(each, pair)!;
  expect(sent).toEqual({ payer: 1, recipient: 0, gold_per_turn: 5 });
  expect(concessionOf(paymentOf(sent, true), pair)).toEqual(sent);
  expect(locksOf(each)).toEqual({ gold: { amount: 5, each_turn: true } });
  expect(sameConcession(sent, { ...pair, gold: 5 })).toBe(false);
  expect(fitPayment({ ...each, gold: 9 }, l)).toMatchObject({ gold: 5, goldEach: true });
});

it('leaves Gold in an unanswered offer out of what you can pay for a city, as the engine does', () => {
  const mine = { payer: 0, recipient: 1 }, f = front({ cities: [claim(20, 0, 1)], payments: [row(mine)] });
  const at = (proposals: unknown[]) => { const v = { ...view(), economy: { gold: 340 } } as PlayerView; v.diplomacy = { ...v.diplomacy, proposals } as never; return payLimits(v, f, mine, [], []).gold; };
  const all = at([]);
  expect(all).toBeGreaterThan(200);
  expect(at([{ id: 1, proposer: 0, from: 0, to: 2, gold: 200 }])).toBe(all - 200);
  expect(at([{ id: 1, proposer: 2, from: 2, to: 0, gold: 200 }])).toBe(all);
});
