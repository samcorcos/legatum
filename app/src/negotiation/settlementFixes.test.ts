// The one-click answers on the peace table: each fix really is a Peace they sign, and no whole treaty shows twice.
import { expect, it } from 'vitest';
import type { SettlementAnswer } from '../settlementDraft';
import { NO_PAYMENT, type Payment } from '../settlementPayment';
import type { CityId, ClaimView, Concession } from '../types';
import { quickTreaties, searchSettlementFix, type Fix } from './settlementFixes';

const city = (id: CityId, legal: number, holder: number, points = 1): ClaimView => ({ city: id, name: `City ${id}`, legal, holder, points });
const held = [city(1, 2, 1, 2), city(2, 2, 1)], lost = [city(3, 1, 2)], others = [city(4, 2, 2)];
const limits = { returned: 3, gold: 340, goldRate: 15, goldFree: 0, noGold: null, goods: { Coal: { rate: 6, once: 55, makes: 6, known: true } } };
const draft = (cities: CityId[], payment: Payment = NO_PAYMENT, side: 'get' | 'pay' = 'get') => ({ held, lost, others, cities, payment, side, limits, pair: { payer: 2, recipient: 1 } });
/** They sign whatever `yes` accepts. */
const they = (yes: (c: readonly CityId[], pay: Concession | null) => boolean) => (c: readonly CityId[], pay: Concession | null = null): SettlementAnswer => (yes(c, pay) ? 'yes' : 'no');
const foundFix = (d: Parameters<typeof searchSettlementFix>[0], ask: Parameters<typeof searchSettlementFix>[1]): Fix | null => {
  const res = searchSettlementFix(d, ask);
  return res.status === 'found' ? res.fix : null;
};

it('drops the one demand they refuse, and says which', () => {
  const ask = they((c) => !c.includes(4)), fix = foundFix(draft([1, 2, 3, 4]), ask)!;
  expect(fix).toEqual({ cities: [1, 2, 3], payment: NO_PAYMENT, label: 'Drop City 4', reason: 'They won’t give up City 4.' });
  expect(ask(fix.cities)).toBe('yes');
});

it('gives back the cheapest city that is enough', () => {
  expect(foundFix(draft([1, 2, 3]), they((c) => c.length <= 2))!.label).toBe('Give back City 2');
});

it('lets them keep a city they refuse to return', () => {
  expect(foundFix(draft([1, 2]), they((c) => c.includes(3)))).toMatchObject({ cities: [1, 2, 3], label: 'Let them keep City 3', reason: 'They won’t give City 3 back.' });
});

it('changes no more cities than they need when one is not enough', () => {
  const fix = foundFix(draft([1, 2, 3, 4]), they((c) => !c.includes(4) && !c.includes(1)))!;
  expect(fix.cities).toEqual([2, 3]);
  expect(fix.label).toBe('Change 2 cities');
});

it('offers nothing when no change would do, or when a player decides', () => {
  expect(searchSettlementFix(draft([1, 2, 3, 4]), they(() => false))).toEqual({ status: 'none' });
  expect(searchSettlementFix(draft([1, 2, 3, 4]), () => 'human')).toEqual({ status: 'unavailable' });
});

const worth = (pay: Concession | null) => (pay?.gold ?? 0) + (pay?.resource?.amount ?? 0) * 40;
const payment = (over: Partial<Payment>): Payment => ({ ...NO_PAYMENT, ...over });
it('changes the payment before any city, by as little as it takes', () => {
  const locked = payment({ gold: 300, goldLock: true, resource: 'Coal', amount: 6, resourceLock: true });
  const fix = foundFix(draft([1], locked), they((_, pay) => worth(pay) <= 340))!;
  expect(fix.label).toBe('Change locked Gold to 100');
  expect(fix.payment).toEqual({ ...locked, gold: 100 });
  expect(fix.cities).toEqual([1]);
  // No Gold to lower: the resource, and by name only when it is not locked.
  expect(foundFix(draft([1], payment({ resource: 'Coal', amount: 6 })), they((_, pay) => worth(pay) <= 130))!.label).toBe('Change Coal to 3 a turn');
  expect(foundFix(draft([1], payment({ gold: 25, goldLock: true })), they((_, pay) => worth(pay) < 25))!.label).toBe('Change locked Gold to 20');
  expect(foundFix(draft([1], payment({ gold: 20, goldLock: true })), they((_, pay) => !pay))!.label).toBe('Ask for no Gold');
  // The cities are the trouble.
  expect(foundFix(draft([1, 2], locked), they((c) => c.length < 2))!.label).toBe('Give back City 2');
});

it('changes Gold each turn one at a time, and says so', () => {
  const each = (pay: Concession | null) => pay?.gold_per_turn ?? 0;
  expect(foundFix(draft([1], payment({ gold: 9, goldEach: true, goldLock: true })), they((_, pay) => each(pay) <= 7))!.label).toBe('Change locked Gold to 7 a turn');
  expect(foundFix(draft([3], payment({ gold: 2, goldEach: true }), 'pay'), they((_, pay) => each(pay) >= 6))!.label).toBe('Change Gold to 6 a turn');
});

it('the loser is told what more would do', () => {
  expect(foundFix(draft([3], payment({ gold: 180, resource: 'Coal', amount: 3 }), 'pay'), they((_, pay) => worth(pay) >= 340))).toMatchObject({ label: 'Change Gold to 220', reason: 'They want more.' });
  expect(foundFix(draft([3], payment({ gold: 340, resource: 'Coal', amount: 3 }), 'pay'), they((_, pay) => worth(pay) >= 540))!.label).toBe('Change Coal to 5 a turn');
});

it('the buttons beside the list keep or give back every city you hold, and change no other', () => {
  const at = (over: object) => quickTreaties({ held, lost: [], others: [], cities: [], undecided: [], impose: false, ...over }).map((t) => [t.label, t.cities, t.on]);
  expect(at({})).toEqual([['Keep all', [1, 2], false], ['Give all back', [], true]]);
  expect(at({ others, cities: [1, 4] })).toEqual([['Keep all 2 you hold', [1, 2, 4], false], ['Give all 2 back', [4], false]]);
  expect(at({ lost, cities: [1, 2, 3] })).toEqual([['Get yours back', [1, 2], false], ['Keep all 2', [1, 2, 3], true], ['Give all 2 back', [3], false]]);
  // Imposed, yours come home anyway.
  expect(at({ lost, others, impose: true }).map(([label]) => label)).toEqual(['Keep all', 'Give all back']);
  // With cities still to choose, neither button is on yet.
  expect(at({ impose: true, undecided: [1, 2] })).toEqual([['Keep all', [1, 2], false], ['Give all back', [], false]]);
  expect(at({ held: [held[0]] })).toEqual([]);
});

it('stops at the first unanswered probe instead of misreading it as a refusal, and measures real worst-case probe counts', () => {
  // Single demanded city: stops on probe 1 while asking.
  const calls: string[] = [];
  expect(searchSettlementFix(draft([4]), (c) => { calls.push(c.join(',')); return 'asking'; })).toEqual({ status: 'asking' });
  expect(calls).toEqual(['']);
  expect(searchSettlementFix(draft([4]), () => 'no_reply')).toEqual({ status: 'no_reply' });
  expect(searchSettlementFix(draft([4]), () => 'unsupported')).toEqual({ status: 'unavailable' });

  // Count distinct cached questions in real worst cases (accepting only near the far end of each search).
  const countDistinct = (d: Parameters<typeof searchSettlementFix>[0], yes: (c: readonly CityId[], pay: Concession | null) => boolean) => {
    const seen = new Set<string>();
    const res = searchSettlementFix(d, (c, pay = null) => {
      seen.add(JSON.stringify([[...c].sort((a, b) => a - b), pay]));
      return yes(c, pay) ? 'yes' : 'no';
    });
    return { res, distinct: seen.size };
  };

  // 2,000 Gold asked, only 10 accepted (full binary search over 200 ten-Gold steps).
  const goldDraft = { ...draft([1], payment({ gold: 2000, goldLock: true })), limits: { ...limits, gold: 2000 } };
  const goldCase = countDistinct(goldDraft, (_, pay) => (pay?.gold ?? 0) <= 10);
  expect(goldCase.res.status === 'found' && goldCase.res.fix.payment.gold).toBe(10);
  expect(goldCase.distinct).toBe(9);

  // N demanded cities where every city must be dropped (linear probes + pruning).
  const multiCity = (n: number) => {
    const free = Array.from({ length: n }, (_, i) => city(100 + i, 2, 2));
    const ids = free.map((c) => c.city);
    return countDistinct({ held: [], lost: [], others: free, cities: ids, payment: NO_PAYMENT, side: null, limits, pair: null }, (c) => c.length === 0);
  };
  expect(multiCity(3).distinct).toBe(7);
  expect(multiCity(6).distinct).toBe(16);
  expect(multiCity(10).distinct).toBe(28);
});
