import { describe, expect, it } from 'vitest';
import { beforeCorruption, corruptionRule, corruptionText, gainParts, officeNearCapital, realYields, roadText, rowHere, withRealYields } from './buildingGain';
import { MONGOLS_SILK_ROAD } from './data';
import type { BuildingGain, BuildingKind, CityCorruption, CityYields, Faction, Yields } from './types';
import { YIELD_KEYS } from './ui/yieldKeys';

const y = (food = 0, production = 0, gold = 0, science = 0): Yields => ({ food, production, gold, science });
const gain = (total: Yields, won_back = y()): BuildingGain => ({ total, won_back });
const far: CityCorruption = { distance: 12, lost: y(2, 1, 4), at_minimum: false, at_limit: false, shares_food: false };

describe('what a building gives a city that loses yields to corruption', () => {
  it('shows the Revenue Office’s own Gold and what it wins back', () => {
    const office = gain(y(2, 1, 7), y(2, 1, 4));
    expect(rowHere('Market', office)).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold');
    expect(rowHere('Market', { ...office, shares_food: true })).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold (before Food is shared)');
    expect(rowHere('Market', gain(y(0, 0, 2), y(0, 0, -1)))).toBe('+2 Gold. Too little corruption here to win any back');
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
    expect(rowHere('Forge', gain(y(0, 1)))).toBe('+1 Production here; upgrades your Workshop');
    expect(rowHere('Workshop', gain(y()))).toBe('No extra Production here; needed for a Forge');
    expect(rowHere('Forge', gain(y()))).toBe('No extra Production here; needed for a Factory');
    expect(rowHere('Roadworks', gain(y()))).toBe('No extra Gold here; links cities within 8 tiles (12 with Railways)');
    expect(rowHere('Walls', gain(y()))).toBeNull();
  });

  it('says that Food is counted before it is shared', () => {
    expect(rowHere('Granary', { ...gain(y(2)), shares_food: true })).toBe('+2 Food here (before Food is shared)');
    expect(rowHere('Granary', gain(y(2)))).toBe('+2 Food here');
    expect(rowHere('Roadworks', gain(y(0, 0, 1)))).toBe('+1 Gold here; links cities within 8 tiles (12 with Railways)');
  });

  it('gives the Fertilizer Works its real Food with the Farms it feeds', () => {
    expect(rowHere('FertilizerWorks', gain(y()), 2)).toBe('No extra Food here · 2 working Farms, +2 Food each before corruption');
    expect(rowHere('FertilizerWorks', gain(y(1)), 1)).toBe('+1 Food here · 1 working Farm, +2 Food each before corruption');
    expect(rowHere('FertilizerWorks', gain(y()))).toBe('No extra Food here · +2 Food for each working Farm before corruption');
  });

  it('marks the listed yields as what it makes before corruption', () => {
    expect(beforeCorruption('+3 Gold. Upgrades to the Bank.', 'Market', gain(y(0, 0, 2), y(0, 0, -1)))).toBe('+3 Gold before corruption. Upgrades to the Bank.');
  });

  it('says what corruption takes, why, and which limits apply here', () => {
    expect(corruptionText('Agra', far)).toBe('Agra is 12 tiles from the capital, so corruption takes 2 Food, 1 Production and 4 Gold a turn.');
    expect(corruptionText('Agra', null)).toBeNull();
    expect(corruptionRule(far, false)).toBe('Corruption takes 10% per tile beyond 4 from the capital. A Revenue Office halves that rate.');
    expect(corruptionRule({ ...far, at_minimum: true, at_limit: true }, true)).toBe('Corruption takes 10% per tile beyond 4 from the capital, up to 100%, leaving at least 3 Production. The Revenue Office here halves that rate.');
  });
});

describe('what a building gives any other city', () => {
  const row = (text: string, building: BuildingKind, faction: Faction, g: BuildingGain) => {
    const real = realYields(building, faction, g);
    return real ? withRealYields(text, building, faction, real.yields + real.note) : text;
  };

  it('leaves the row alone when the listed yields are right, or there is no number', () => {
    expect(realYields('Granary', 'Rome', gain(y(2)))).toBeNull();
    expect(realYields('Workshop', 'Germany', gain(y(-1, 2)))).toBeNull(); // its row adds the 1 Food itself
    expect(realYields('Granary', 'Rome', undefined)).toBeNull();
    expect(realYields('Walls', 'Rome', gain(y()))).toBeNull();
    // Never "+0": a building whose yields are taken still says what it is for.
    expect(realYields('Workshop', 'Egypt', gain(y()))).toBeNull();
  });

  it('puts the engine’s yields in place of the listed ones and keeps the rest', () => {
    expect(row('+3 Production; upgrades your Workshop', 'Forge', 'Rome', gain(y(0, 4)))).toBe('+4 Production; upgrades your Workshop');
    expect(row('+2 Production', 'Workshop', 'Germany', gain(y(-1, 3)))).toBe('+3 Production, −1 Food');
    expect(row('+3 Food', 'Granary', 'Egypt', gain(y(4)))).toBe('+4 Food (or build progress)');
    expect(row('+2 Food', 'Granary', 'Rome', { ...gain(y(2)), shares_food: true })).toBe('+2 Food (before Food is shared)');
    expect(row('+1 Gold; links cities within 8 tiles', 'Roadworks', 'Mongols', { ...gain(y(0, 0, 2)), after: {} as CityYields })).toBe('+2 Gold; links cities within 8 tiles');
    expect(roadText(`+2 Gold. ${MONGOLS_SILK_ROAD}`, { ...gain(y(0, 0, 2)), after: {} as CityYields })).toBe('+2 Gold. This includes the Silk Road: each city joined by road to another of your cities earns +1 Gold.');
  });

  it('says how much Food sharing by road would add instead of a percentage', () => {
    const blurb = '+1 Gold. Roads link cities for trade, cheaper technologies and shared Food, starting at +10%.';
    expect(roadText(blurb, { ...gain(y(0, 0, 1)), road_food: 2 })).toBe('+1 Gold. Roads link cities for trade, cheaper technologies and shared Food. At today’s harvest, sharing would add about 2 Food a turn across your cities.');
    expect(roadText(blurb, gain(y(0, 0, 1)))).toBe(blurb);
  });
});
