import { describe, expect, it } from 'vitest';
import { buildingText, corruptionRule, corruptionText, gainParts, type BuildingTextContext } from './buildingGain';
import { BUILDING_KINDS, FACTIONS, availableToPlayer, buildingStatsFor, isGreatWork, isProductionBuilding } from './data';
import { industryBuildingLine } from './data';
import type { BuildingGain, BuildingKind, CityCorruption, Faction, Yields } from './types';
import { YIELD_KEYS } from './ui/yieldKeys';

const y = (food = 0, production = 0, gold = 0, science = 0): Yields => ({ food, production, gold, science });
const gain = (total: Yields, won_back = y()): BuildingGain => ({ total, won_back });
const far: CityCorruption = { distance: 12, lost: y(2, 1, 4), at_minimum: false, at_limit: false, shares_food: false };
const text = (building: BuildingKind, faction: Faction, g: BuildingGain, ctx?: BuildingTextContext) => buildingText(building, faction, g, ctx)!;
const row = (building: BuildingKind, faction: Faction, g: BuildingGain, ctx?: BuildingTextContext) => buildingText(building, faction, g, ctx)?.row ?? null;

describe('what a building gives a city that loses yields to corruption', () => {
  const corrupt = (building: BuildingKind, g: BuildingGain, farms = 0) => row(building, 'India', g, { corrupt: true, farms });

  it('shows the Revenue Office’s own Gold and what it wins back', () => {
    const office = gain(y(2, 1, 7), y(2, 1, 4));
    expect(corrupt('Market', office)).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold');
    expect(corrupt('Market', { ...office, shares_food: true })).toBe('+3 Gold, and wins back 2 Food, 1 Production, 4 Gold (before Food is shared)');
    expect(corrupt('Market', gain(y(0, 0, 2), y(0, 0, -1)))).toBe('+2 Gold. Too little corruption here to win any back');
    expect(row('Market', 'India', gain(y(0, 0, 3)))).toBe('+3 Gold. No corruption here to halve');
  });

  it('never shows two parts that miss the total', () => {
    for (const won_back of [y(2, 0, 4), y(0, 0, -1), y(-1, 3, 0, 1)]) {
      const g = gain(y(1, 2, 3, 4), won_back);
      const { makes, back } = gainParts(g);
      for (const k of YIELD_KEYS) expect(makes[k] + back[k]).toBe(g.total[k]);
    }
  });

  it('keeps what else a building is for, also when it adds nothing', () => {
    expect(corrupt('Forge', gain(y(0, 1)))).toBe('+1 Production here; upgrades your Workshop');
    expect(corrupt('Workshop', gain(y()))).toBe('No extra Production here; needed for a Forge');
    expect(corrupt('Forge', gain(y()))).toBe('No extra Production here; needed for a Factory');
    expect(corrupt('Roadworks', gain(y()))).toBe('No extra Gold here; links cities within 8 tiles (12 with Railways)');
    expect(corrupt('Walls', gain(y()))).toBeNull();
  });

  it('gives the Fertilizer Works its real Food with the Farms it feeds', () => {
    expect(corrupt('FertilizerWorks', gain(y()), 2)).toBe('No extra Food here · 2 working Farms, +2 Food each before corruption');
    expect(corrupt('FertilizerWorks', gain(y(1)), 1)).toBe('+1 Food here · 1 working Farm, +2 Food each before corruption');
  });

  it('says what corruption takes, why, and which limits apply here', () => {
    expect(corruptionText('Agra', far)).toBe('Agra is 12 tiles from the capital, so corruption takes 2 Food, 1 Production and 4 Gold a turn.');
    expect(corruptionText('Agra', null)).toBeNull();
    expect(corruptionRule(far, false)).toEqual(['Corruption takes 10% per tile beyond 4 from the capital. A Revenue Office halves that rate.']);
    expect(corruptionRule({ ...far, at_minimum: true, at_limit: true }, true)).toEqual(['Corruption takes 10% per tile beyond 4 from the capital, up to 100%, leaving at least 3 Production. The Revenue Office here halves that rate.']);
  });

  it('names the bonuses included in the loss without changing the pinned line', () => {
    const uluru = { label: 'Uluru (+25%)', yields: y(0, 0, 1) };
    const project = { label: 'Gold project (25% of Production)', yields: y(0, 0, 1) };
    const delhi = { ...far, distance: 5, lost: y(1, 1, 2, 1), reduced: [uluru] };
    expect(corruptionText('Delhi', delhi)).toBe(corruptionText('Delhi', { ...delhi, reduced: [] }));
    expect(corruptionRule(delhi, true)).toEqual([
      'Corruption takes 10% per tile beyond 4 from the capital. The Revenue Office here halves that rate.',
      'The 2 Gold includes 1 less from Uluru.',
    ]);
    expect(corruptionRule({ ...far, reduced: [uluru, project], at_minimum: true, at_limit: true }, false)).toEqual([
      'Corruption takes 10% per tile beyond 4 from the capital, up to 100%, leaving at least 3 Production. A Revenue Office halves that rate.',
      'The 4 Gold includes 1 less from Uluru and 1 less from the Gold project.',
    ]);
  });

  it('names the governor and the conversion without repeating the converted yield', () => {
    const governor = { label: 'Governor (+10%)', yields: y(0, 1) };
    const food = { label: 'Science conversion: Food (50%)', conversion: true, yields: y(1) };
    const production = { label: 'Science conversion: Production (50%)', conversion: true, yields: y(0, 1) };
    expect(corruptionRule({ ...far, lost: y(2, 3), reduced: [governor, food] }, false).slice(1)).toEqual([
      'The 2 Food includes 1 less from converting Science.',
      'The 3 Production includes 1 less from the governor.',
    ]);
    expect(corruptionRule({ ...far, lost: y(0, 3), reduced: [governor, production] }, false).slice(1)).toEqual([
      'The 3 Production includes 1 less from the governor and 1 less from converting Science.',
    ]);
  });
});

describe('what a building gives any other city', () => {
  it('gives the strength and health of new Walls', () => {
    const walls = text('Walls', 'Rome', { ...gain(y()), new_walls: { strength: 15, health: 500, standard: 15 } });
    expect(walls.row).toBe('Finished defenses give +15 city strength and 500 Walls health. Fires at enemies');
    expect(walls.tip).toEqual(['Finished defenses give +15 city strength and 500 Walls health.', 'Hits land on the Walls first; the city fires at enemies within 2 tiles.', 'Castrum replaces Walls.']);
    expect(walls.sentence('Roma')).toBe('With Castrum complete, Roma has +15 city strength and 500 Walls health and can fire.');
  });

  it('has no text of its own without a number, or for a building that makes no yields', () => {
    expect(buildingText('Granary', 'Rome', undefined)).toBeNull();
    expect(row('Walls', 'Rome', gain(y()))).toBeNull();
    expect(row('Workshop', 'Egypt', gain(y()))).toBeNull(); // Industry says "0 Production" and what it is for
  });

  it('puts the engine’s yields in place of the listed ones and keeps the rest', () => {
    expect(row('Forge', 'Rome', gain(y(0, 4)))).toBe('+4 Production; upgrades your Workshop');
    expect(row('Forge', 'Rome', gain(y(0, 4)), { recipe: 'Makes 1 Steel each turn' })).toBe('+4 Production · Makes 1 Steel');
    expect(row('Workshop', 'Germany', gain(y(-1, 3)))).toBe('+3 Production · −1 Food');
    expect(row('Workshop', 'Rome', gain(y()))).toBe('No extra Production here; needed for a Forge');
    expect(row('Granary', 'Rome', { ...gain(y(2)), shares_food: true })).toBe('+2 Food (before Food is shared)');
    expect(row('Library', 'Rome', { ...gain(y(0, 0, 0, 3)), shares_food: true })).toBe('+3 Science');
    expect(row('Roadworks', 'Mongols', { ...gain(y(0, 0, 2)), silk_road: 1 })).toBe('+2 Gold; links cities within 8 tiles (12 with Railways)');
    expect(row('FertilizerWorks', 'Rome', gain(y(6)), { farms: 3, farmFood: 6 })).toBe('+6 Food from 3 Farms · +2 per working Farm');
  });

  it('says that Egypt’s surplus Food builds, and still that it is shared', () => {
    expect(row('Granary', 'Egypt', gain(y(6)))).toBe('+6 Food. Surplus Food builds');
    const shared = text('Granary', 'Egypt', { ...gain(y(6)), shares_food: true });
    expect(shared.row).toBe('+6 Food (before Food is shared). Surplus Food builds');
    expect(shared.tip).toEqual(['+6 Food (before Food is shared). Surplus Food builds.', 'Royal Granary replaces Granary.']);
    expect(shared.sentence('Memphis')).toBe('Royal Granary adds 6 Food in Memphis, before Food is shared. Surplus Food builds.');
  });

  it('says what new roads bring, each amount once', () => {
    const roads = { ...gain(y(0, 0, 2)), silk_road: 1, road_food: 2, shares_food: true };
    expect(text('Roadworks', 'Mongols', roads).tip).toEqual([
      '+2 Gold. Includes 1 Gold from the Silk Road.', 'Roads link cities within 8 tiles (12 with Railways).', 'Your cities would gain about 2 Food a turn from sharing.']);
  });

  it('gives an industrial building its own population need and recipe', () => {
    const tip = (industry: boolean) => text('Forge', 'Rome', gain(y(0, 4)), { industry, recipe: industry ? 'Makes 1 Steel each turn' : null }).tip;
    expect(tip(true)).toEqual(['+4 Production.', 'Upgrades your Workshop. Needs 3 population.', 'Makes 1 Steel each turn.']);
    expect(tip(false)).toEqual(['+4 Production.', 'Upgrades your Workshop. Needs 4 population.']);
  });

  it('compares peoples in listed values, whatever this city makes', () => {
    // Printing Press gives every Market 1 more, so the city's number must not stand in the comparison.
    const tip = text('Market', 'Athens', gain(y(0, 0, 2))).tip;
    expect(tip).toEqual(['+2 Gold.', 'Athens Markets make 2 Gold less than a standard Market.', 'Upgrades to the Bank with Banking.']);
  });
});

const WORDS = 25, SENTENCES = 2;
describe('every building of every people', () => {
  const made = BUILDING_KINDS.filter((b) => !isGreatWork(b));
  const cases = FACTIONS.flatMap((faction) => made.filter((b) => availableToPlayer(faction, { kind: 'Building', building: b }, true)).map((b) => [faction, b] as const));
  /** The listed yields, and the same with a technology's bonus: what the engine would send. */
  const gains = (faction: Faction, b: BuildingKind): BuildingGain[] => {
    const listed = buildingStatsFor(faction, b).yields;
    const total = y(listed.food, faction === 'Egypt' ? 0 : listed.production, listed.gold, listed.science);
    if (b === 'FertilizerWorks') total.food = 6;
    if (faction === 'Germany' && isProductionBuilding(b)) total.food -= 1;
    const more = y(...YIELD_KEYS.map((k) => total[k] + Math.sign(Math.max(0, total[k]))));
    const roads = b === 'Roadworks' ? { road_food: 7, silk_road: faction === 'Mongols' ? 1 : undefined } : {};
    return [total, more, y()].flatMap((t) => [false, true].map((shares_food) => ({ total: t, shares_food, ...(t === total ? {} : roads) })));
  };

  it('says the engine’s number in the row, the details and the advisor’s words, and says it once', () => {
    const wrong: string[] = [];
    for (const [faction, b] of cases) for (const g of gains(faction, b)) for (const industry of [true, false]) {
      const t = buildingText(b, faction, g, { industry, recipe: industry ? industryBuildingLine(b, []) : null, farms: 3, farmFood: 6 });
      if (!t) continue;
      const where = `${faction} ${b}: `;
      for (const k of YIELD_KEYS) {
        const label = { food: 'Food', production: 'Production', gold: 'Gold', science: 'Science' }[k], n = g.total[k];
        const said = (s: string) => [...s.matchAll(new RegExp(`([+−])(\\d+) ${label}`, 'g'))].map((m) => (m[1] === '+' ? 1 : -1) * Number(m[2]));
        for (const s of [t.row, t.tip.join(' ')]) if (JSON.stringify(said(s)) !== JSON.stringify(n ? [n] : [])) wrong.push(`${where}${label} ${n} in "${s}"`);
        if (n && !t.sentence('Agra').includes(`${Math.abs(n)} ${label}`)) wrong.push(`${where}${t.sentence('Agra')}`);
      }
      for (const line of t.tip) {
        if (line.split(/\s+/).length > WORDS || (line.match(/[.!?](\s|$)/g) ?? []).length > SENTENCES) wrong.push(`${where}too long: ${line}`);
      }
      if (new Set(t.tip).size !== t.tip.length) wrong.push(`${where}repeats: ${t.tip.join(' ')}`);
    }
    expect([...new Set(wrong)]).toEqual([]);
    expect(new Set(cases.map(([f]) => f)).size).toBe(13);
  });
});
