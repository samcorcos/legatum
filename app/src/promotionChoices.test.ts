import { describe, expect, it } from 'vitest';
import { cleanUnitName, promotionNamesUnit, promotionNote, promotionOffered, promotionTier, readyPromotions, unitNameDraftOk, unitNameFits } from './promotionChoices';
import { MAX_UNIT_NAME_CHARS, MAX_VETERAN_TIERS } from './promotion';
import type { Order, PlayerView } from './types';

const unit = (id: number, owner: number, ready: boolean, extra: object = {}) =>
  ({ id, owner, kind: 'Spearman', military: true, promotions: [], promotion_choices: ready ? ['Bulwark', 'Shock'] : null, ...extra });
const view = (units: object[], aircraft: object[] = []) => ({ me: 0, units, aircraft }) as unknown as PlayerView;

describe('readyPromotions', () => {
  it('lists own land units, then aircraft, each in id order, and skips one whose perk is queued', () => {
    const v = view([unit(9, 0, true), unit(3, 0, true), unit(4, 1, true), unit(5, 0, false)], [{ ...unit(2, 0, true), kind: 'Fighter' }]);
    expect(readyPromotions(v, []).map((p) => [p.id, p.air])).toEqual([[3, false], [9, false], [2, true]]);
    const queued: Order[] = [{ type: 'PromoteUnit', unit: 3, perk: 'Bulwark' }];
    expect(readyPromotions(v, queued).map((p) => p.id)).toEqual([9, 2]);
  });
});

describe('promotion tiers and naming', () => {
  it('counts the perks taken, and the last perk names an unnamed unit only', () => {
    expect(promotionTier({ promotions: [] })).toBe(1);
    expect(promotionTier({ promotions: ['Bulwark'] })).toBe(2);
    const last = { promotions: Array.from({ length: MAX_VETERAN_TIERS - 1 }, () => 'Bulwark' as const) };
    expect(promotionNamesUnit({ ...last, name: null })).toBe(true);
    expect(promotionNamesUnit({ ...last, name: 'The Iron Gate' })).toBe(false);
    expect(promotionNamesUnit({ promotions: [], name: null })).toBe(false);
  });

  it('says which promotion of how many in a quiet line, and what the last one brings', () => {
    expect(promotionNote({ promotions: [], air: false })).toBe(`1 of ${MAX_VETERAN_TIERS} · free, it still acts this turn`);
    expect(promotionNote({ promotions: [], air: true })).toBe(`1 of ${MAX_VETERAN_TIERS} · free, it still flies this turn`);
    const last = { promotions: Array.from({ length: MAX_VETERAN_TIERS - 1 }, () => 'Bulwark' as const), name: null };
    expect(promotionNote({ ...last, air: false })).toBe('The last one: it names the unit after its battles');
    // No tracked capitals and no "Tier" kicker on a phone.
    expect(promotionNote({ promotions: [], air: false })).not.toMatch(/Tier|[A-Z]{2}/);
  });
});

describe('promotionOffered', () => {
  it('opens by itself until put off this turn, and reopens when asked', () => {
    expect(promotionOffered(false, undefined, 10)).toBe(true);
    expect(promotionOffered(false, 9, 10)).toBe(true);
    expect(promotionOffered(false, 10, 10)).toBe(false);
    expect(promotionOffered(true, 10, 10)).toBe(true);
  });
});

describe('veteran names', () => {
  it('trims and closes up spaces, and takes a name only while it fits', () => {
    expect(cleanUnitName('  The   Iron  Gate ')).toBe('The Iron Gate');
    expect(unitNameFits('')).toBe(false);
    expect(unitNameFits('é'.repeat(MAX_UNIT_NAME_CHARS))).toBe(true);
    expect(unitNameFits('a'.repeat(MAX_UNIT_NAME_CHARS + 1))).toBe(false);
    const full = 'a'.repeat(MAX_UNIT_NAME_CHARS);
    expect(unitNameDraftOk(full, `${full}b`)).toBe(false);
    expect(unitNameDraftOk(full, full.slice(1))).toBe(true);
    // Trailing spaces do not count against the length while typing.
    expect(unitNameDraftOk(full, `${full}  `)).toBe(true);
  });
});
