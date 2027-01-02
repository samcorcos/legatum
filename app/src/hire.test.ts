import { describe, expect, it } from 'vitest';
import { campHex, campId, hireChoices, hireGold, hireSiteAt, isHired, nearestSite, noCampLine, withHire, withoutHire } from './hire';
import { freeGold, queuedGift } from './deals';
import { goldAfterPurchases, pendingSpend } from './ui/productionPurchases';
import { tileCycle } from './map/tileCycle';
import type { Order, PlayerView } from './types';

const camp = { q: 3, r: 2 }, far = { q: 7, r: 2 };
const view = (gold = 60) => ({
  me: 0, team: 0, width: 20, height: 10, turn: 4, gold, units: [], cities: [], players: [], research: { known: [] },
  economy: { gold, gold_per_turn: { total: 5 } },
  hire: { sites: [{ at: camp, soldier_at: { q: 4, r: 2 } }, { at: far }], soldiers: [{ unit: 'Spearman', gold: 40 }, { unit: 'Archer', gold: 90 }, { unit: 'Swordsman', gold: 50, blocker: 'Needs 10 Iron' }] },
}) as unknown as PlayerView;

describe('Celtic soldiers for hire', () => {
  it('a camp is a selection of its own, known by its tile', () => {
    expect(campHex(view(), campId(view(), camp))).toEqual(camp);
    expect(hireSiteAt(view(), camp)?.soldier_at).toEqual({ q: 4, r: 2 });
    expect(nearestSite(view(), { q: 6, r: 2 })?.at).toEqual(far);
    expect(tileCycle(view(), camp)).toEqual([{ kind: 'camp', id: campId(view(), camp) }]);
  });
  it('hires one soldier at a camp: a second choice replaces the first', () => {
    const one = withHire([], camp, 'Spearman');
    expect(withHire(one, camp, 'Archer')).toEqual([{ type: 'HireUnit', camp, kind: 'Archer' }]);
    expect(withHire(one, far, 'Archer')).toHaveLength(2);
    expect(withoutHire(one, camp)).toEqual([]);
  });
  it('says why a soldier cannot be hired, and counts Gold already promised at another camp', () => {
    const at = view().hire!.sites[0];
    const reasons = (orders: Order[], gold?: number) => hireChoices(view(gold), at, orders).rows.map((r) => r.reason);
    expect(reasons([])).toEqual([null, 'Needs 30 more Gold: 6 turns', 'Needs 10 Iron']);
    expect(reasons(withHire([], far, 'Spearman'))[0]).toBe('Needs 20 more Gold: 4 turns');
    // The camp's own hire is set aside: the choice there replaces it.
    expect(reasons(withHire([], camp, 'Spearman'))[0]).toBeNull();
    expect(hireChoices(view(), view().hire!.sites[1], []).rows[0].reason).toBe('No free tile beside the camp');
  });
  it('the treasury counts a hire as spent', () => {
    const orders = withHire([], camp, 'Spearman');
    expect(hireGold(view(), orders[0])).toBe(40);
    expect(freeGold(view(), orders)).toBe(20);
  });
  it('counts every hire the treasury can pay, in Gold and materials, before a gift', () => {
    const rich = view(110);
    rich.hire!.soldiers = [{ unit: 'Spearman', gold: 40, costs: [{ kind: 'Iron', amount: 10 }] }];
    rich.stockpiles = [{ kind: 'Iron', held: 25, set_aside: 0, income: 0, coming: [], works: [], hint: '' }] as unknown as PlayerView['stockpiles'];
    const two = withHire(withHire([], camp, 'Spearman'), far, 'Spearman');
    expect(goldAfterPurchases(rich, two)).toBe(30);
    expect(pendingSpend(rich, two).stock[0].held).toBe(5);
    expect(queuedGift(rich, 1, [...two, { type: 'GiveGold', to: 1, amount: 50 }])).toEqual({ promised: 50, arrives: 30 });
    // Gold for one only: the second hire is not paid, so it takes nothing.
    expect(goldAfterPurchases({ ...rich, economy: { ...rich.economy, gold: 60 } }, two)).toBe(20);
    expect(goldAfterPurchases(rich, two, [{ index: 0, message: 'Refused' }])).toBe(70);
  });
  it('a material freed this turn is there for a hire, and one still short says so', () => {
    const at = (held: number) => {
      const v = view();
      v.hire!.soldiers = [{ unit: 'Phalangite', gold: 50, costs: [{ kind: 'Iron', amount: 10 }], blocker: 'Needs 10 Iron: you have 0', short: true }];
      v.stockpiles = [{ kind: 'Iron', held, set_aside: 0, income: 0, coming: [], works: [], hint: '' }] as unknown as PlayerView['stockpiles'];
      return hireChoices(v, v.hire!.sites[0], []).rows[0].reason;
    };
    expect(at(10)).toBeNull();
    expect(at(0)).toContain('Iron');
  });
  it('the capital’s own reason names the city', () => {
    const v = view(200);
    v.hire!.sites = [{ at: camp, capital: true }];
    expect(hireChoices(v, v.hire!.sites[0], []).rows[0].reason).toBe('No free tile in or beside the city');
  });
  it('the city hides the core refusal only for soldiers on hire', () => {
    const row = { item: { kind: 'Unit', unit: 'Spearman' }, reason: 'Hire soldiers at a barbarian camp instead' } as const;
    expect(isHired(view(), row)).toBe(true);
    expect(isHired({}, row)).toBe(false);
    expect(noCampLine({ turn: 4, hire: { sites: [], soldiers: [], next_camp: 6 } })).toBe('No camp is near your cities. A camp may appear in your land at the end of turn 6.');
  });
});
