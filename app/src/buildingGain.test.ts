import { describe, expect, it } from 'vitest';
import { corruptionText, gainClause, gainParts, gainText, lineHere, officeText } from './buildingGain';
import type { Yields } from './types';
import { YIELD_KEYS } from './ui/yieldKeys';

const y = (food = 0, production = 0, gold = 0, science = 0): Yields => ({ food, production, gold, science });

describe('what a building gives this city', () => {
  it('shows the Revenue Office’s own Gold and what it wins back', () => {
    const gain = { total: y(2, 1, 7), won_back: y(2, 1, 4) };
    expect(gainText(gain)).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold');
    expect(officeText(gain, true)).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold');
    expect(gainClause(gain)).toBe('adds 3 Gold and wins back 2 Food, 1 Production and 4 Gold');
  });

  it('says so when there is no corruption, or too little to win back', () => {
    expect(officeText({ total: y(0, 0, 3) }, false)).toBe('+3 Gold. No corruption here to halve');
    expect(officeText({ total: y(0, 0, 2), won_back: y(0, 0, -1) }, true)).toBe('+2 Gold. Too little corruption here to win any back');
  });

  it('never shows two parts that miss the total', () => {
    for (const won_back of [y(2, 0, 4), y(0, 0, -1), y(-1, 3, 0, 1), undefined]) {
      const gain = { total: y(1, 2, 3, 4), won_back };
      const { makes, back } = gainParts(gain);
      for (const k of YIELD_KEYS) expect(makes[k] + back[k]).toBe(gain.total[k]);
    }
  });

  it('puts this city’s number in place of the listed one only where they differ', () => {
    const forge = '+3 Production; upgrades your Workshop';
    expect(lineHere(forge, { production: 3 }, { total: y(0, 3) })).toBeNull();
    expect(lineHere(forge, { production: 3 }, { total: y(0, 1) })).toBe('+1 Production here; upgrades your Workshop');
    expect(lineHere(forge, { production: 3 }, { total: y() })).toBe('Adds nothing here; upgrades your Workshop');
    // Germany's Food cost is already on the row.
    expect(lineHere('+6 Production', { production: 6 }, { total: y(-1, 6) }, { food: -1 })).toBeNull();
    expect(lineHere('+6 Production', { production: 6 }, { total: y(-1, 7) }, { food: -1 })).toBe('−1 Food, +7 Production here');
  });

  it('says what corruption takes and why', () => {
    expect(corruptionText('Agra', { distance: 12, lost: y(2, 1, 4) })).toBe('Agra is 12 tiles from the capital, so corruption takes 2 Food, 1 Production and 4 Gold a turn.');
    expect(corruptionText('Agra', { distance: 5, lost: y() })).toBeNull();
    expect(corruptionText('Agra', null)).toBeNull();
  });
});
