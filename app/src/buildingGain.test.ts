import { describe, expect, it } from 'vitest';
import { beforeCorruption, corruptionRule, corruptionText, gainParts, officeNearCapital, rowHere } from './buildingGain';
import type { BuildingGain, CityCorruption, CityYields, Yields } from './types';
import { YIELD_KEYS } from './ui/yieldKeys';

const y = (food = 0, production = 0, gold = 0, science = 0): Yields => ({ food, production, gold, science });
const gain = (total: Yields, won_back = y()): BuildingGain => ({ total, won_back, after: {} as CityYields });
const far: CityCorruption = { distance: 12, lost: y(2, 1, 4), at_minimum: false, at_limit: false, shares_food: false };
const onRoad = { ...far, shares_food: true };

describe('what a building gives a city that loses yields to corruption', () => {
  it('shows the Revenue Office’s own Gold and what it wins back', () => {
    const office = gain(y(2, 1, 7), y(2, 1, 4));
    expect(rowHere('Market', office, far)).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold');
    expect(rowHere('Market', office, onRoad)).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold (before Food is shared)');
    expect(rowHere('Market', gain(y(0, 0, 2), y(0, 0, -1)), far)).toBe('+2 Gold. Too little corruption here to win any back');
    expect(officeNearCapital('+3 Gold')).toBe('+3 Gold. No corruption here to halve');
  });

  it('never shows two parts that miss the total', () => {
    for (const won_back of [y(2, 0, 4), y(0, 0, -1), y(-1, 3, 0, 1)]) {
      const g = gain(y(1, 2, 3, 4), won_back);
      const { makes, back } = gainParts(g);
      for (const k of YIELD_KEYS) expect(makes[k] + back[k]).toBe(g.total[k]);
    }
  });

  it('keeps what else a building is for, also when it adds nothing', () => {
    expect(rowHere('Forge', gain(y(0, 1)), far)).toBe('+1 Production here; upgrades your Workshop');
    expect(rowHere('Workshop', gain(y()), far)).toBe('No extra Production here; needed for a Forge');
    expect(rowHere('Forge', gain(y()), far)).toBe('No extra Production here; needed for a Factory');
    expect(rowHere('Roadworks', gain(y()), far)).toBe('No extra Gold here; links cities within 8 tiles (12 with Railways)');
    expect(rowHere('Walls', gain(y()), far)).toBeNull();
  });

  it('says that Food is counted before it is shared', () => {
    expect(rowHere('Granary', gain(y(2)), onRoad)).toBe('+2 Food here (before Food is shared)');
    expect(rowHere('Granary', gain(y(2)), far)).toBe('+2 Food here');
    expect(rowHere('Roadworks', gain(y(0, 0, 1)), onRoad)).toBe('+1 Gold here; links cities within 8 tiles (12 with Railways)');
  });

  it('gives the Fertilizer Works its real Food with the Farms it feeds', () => {
    expect(rowHere('FertilizerWorks', gain(y()), far, 2)).toBe('No extra Food here · 2 working Farms, +2 Food each before corruption');
    expect(rowHere('FertilizerWorks', gain(y(1)), far, 1)).toBe('+1 Food here · 1 working Farm, +2 Food each before corruption');
    expect(rowHere('FertilizerWorks', gain(y()), far)).toBe('No extra Food here · +2 Food for each working Farm before corruption');
  });

  it('marks the listed yields as what it makes before corruption', () => {
    expect(beforeCorruption('+3 Gold. Upgrades to the Bank.', 'Market', gain(y(0, 0, 2), y(0, 0, -1)))).toBe('+3 Gold before corruption. Upgrades to the Bank.');
  });

  it('says what corruption takes, why, and which limits apply here', () => {
    expect(corruptionText('Agra', far)).toBe('Agra is 12 tiles from the capital, so corruption takes 2 Food, 1 Production and 4 Gold a turn.');
    expect(corruptionText('Agra', null)).toBeNull();
    expect(corruptionRule(far, false)).toBe('A city loses 10% of its yields for every tile beyond 4 from the capital. A Revenue Office halves that rate.');
    expect(corruptionRule({ ...far, at_minimum: true, at_limit: true }, true)).toBe('A city loses 10% of its yields for every tile beyond 4 from the capital, up to 100%. The Revenue Office here halves that rate. Production never falls below 3.');
  });
});
