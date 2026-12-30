import { expect, it } from 'vitest';
import {
  DEFAULT_DECADENCE_SLOPE, ERA_NAMES, FACTIONS, ageName, BUILDING_KINDS, BUILDING_STATS, RULES, buildingStatsFor, itemDescription, itemSummary, decadenceCurveText, decadencePercent, decadenceRules, isProductionBuilding, itemName, pluralUnit,
} from './data';

it('writes unit plurals the way the turn report and alarms say them', () => {
  expect(itemName({ kind: 'Unit', unit: 'Phalangite' }, 'Rome')).toBe('Legionary');
  expect(['Legionary', 'Spearman', 'Infantry', 'Archer', 'Combat Drones'].map(pluralUnit))
    .toEqual(['Legionaries', 'Spearmen', 'Infantry', 'Archers', 'Combat Drones']);
});

// The same list as `PRIZE_PLURALS` in crates/core/src/missions/tests.rs, which fails if a mission gives a unit that is not on it.
it.each([
  ['Archer', 'Archers'],
  ['Arquebusier', 'Arquebusiers'],
  ['Artillery', 'Artillery'],
  ['Autonomous Armour', 'Autonomous Armour'],
  ['Cataphract', 'Cataphracts'],
  ['Cavalry', 'Cavalry'],
  ['Chariot Archer', 'Chariot Archers'],
  ['Combat Drone', 'Combat Drones'],
  ['Cossack', 'Cossacks'],
  ['Crossbowman', 'Crossbowmen'],
  ['Cuirassier', 'Cuirassiers'],
  ['Eagle Warrior', 'Eagle Warriors'],
  ['Early Tank', 'Early Tanks'],
  ['Field Cannon', 'Field Cannons'],
  ['Gaesatae', 'Gaesatae'],
  ['Howitzer', 'Howitzers'],
  ['Hunter-Killer', 'Hunter-Killers'],
  ['Infantry', 'Infantry'],
  ['Keshig', 'Keshigs'],
  ['Knight', 'Knights'],
  ['Legionary', 'Legionaries'],
  ['Main Battle Tank', 'Main Battle Tanks'],
  ['Mechanised Infantry', 'Mechanised Infantry'],
  ['Panzer', 'Panzers'],
  ['Phalangite', 'Phalangites'],
  ['Pikeman', 'Pikemen'],
  ['Reisläufer', 'Reisläufer'],
  ['Rifleman', 'Riflemen'],
  ['Rocket Artillery', 'Rocket Artillery'],
  ['Spartan Hoplite', 'Spartan Hoplites'],
  ['Spearman', 'Spearmen'],
  ['Tagmatic Soldier', 'Tagmatic Soldiers'],
  ['Tank', 'Tanks'],
  ['Trench Infantry', 'Trench Infantry'],
  ['War Elephant', 'War Elephants'],
  ["Warak'aq", "Warak'aqs"],
])('writes the plural of a mission prize: %s, %s', (one, many) => {
  expect(pluralUnit(one)).toBe(many);
});

it("upgrades a faction's renamed Walls under that name, so one build reads one name everywhere (#2152)", () => {
  const upgrade = { kind: 'Building', building: 'UpgradeWalls' } as const;
  expect(itemName(upgrade, 'Switzerland')).toBe('Upgrade Alpine Redoubt');
  expect(itemName(upgrade, 'Rome')).toBe('Upgrade Castrum');
  expect(itemName(upgrade, 'India')).toBe('Upgrade Walls');
  expect(itemName(upgrade)).toBe('Upgrade Walls');
});

it('derives German Industry cost eligibility from each building stat line', () => {
  expect(BUILDING_KINDS.filter(isProductionBuilding)).toEqual(['Workshop', 'HighlandParkFordPlant', 'Fab18', 'Forge', 'Factory', 'VenetianArsenal']);
  expect(BUILDING_STATS.Forge.yields.food).toBeUndefined();
});

it('mirrors the core decadence rate: L * c / 100 to the nearest percent, nothing at or below the average', () => {
  expect(DEFAULT_DECADENCE_SLOPE).toBe(0);
  expect(decadencePercent(10_000)).toBe(0);
  const on = { decadenceSlope: 45 };
  expect([-50, 0].map((l) => decadencePercent(l, on))).toEqual([0, 0]);
  expect([1, 2, 10, 30, 45, 60, 100, 200, 250].map((l) => decadencePercent(l, on))).toEqual([0, 1, 5, 14, 20, 27, 45, 90, 113]);
  expect(decadencePercent(10_000, on)).toBe(4_500);
  // Twice as far ahead pays twice the rate, to the nearest percent, with no maximum.
  for (let l = 2; l <= 2000; l += 2) expect(Math.abs(decadencePercent(2 * l, on) - 2 * decadencePercent(l, on))).toBeLessThanOrEqual(1);
  // Other slopes follow the same integer maths; 0 is off.
  expect(decadencePercent(37, { decadenceSlope: 100 })).toBe(37);
  expect(decadencePercent(500, { decadenceSlope: 0 })).toBe(0);
});

it('writes the decadence rate from the same function, never typed numbers', () => {
  const text = decadenceCurveText();
  for (const l of [30, 60, 100, 200]) expect(text).toContain(`${l}% ahead cuts ${decadencePercent(l)}%`);
  expect(text).toContain("no maximum");
});

it('reads the decadence slope from the rule switches', () => {
  expect(decadenceRules()).toEqual({ decadenceSlope: 0 });
  expect(decadenceRules({ decadence_slope: 25 })).toEqual({ decadenceSlope: 25 });
});

it('the building price table is the core price table', () => {
  for (const [kind, stats] of Object.entries(RULES.buildingStats)) {
    expect(BUILDING_STATS[kind as keyof typeof BUILDING_STATS].cost, kind).toBe(stats.cost);
  }
});

it('an Age is named once: the Machine Age era is not the "Machine Age Age"', () => {
  expect(ageName('Medieval')).toBe('Medieval Age');
  expect(ageName('Machine Age')).toBe('Machine Age');
  expect(ERA_NAMES).toContain('Machine Age');
  for (const era of ERA_NAMES) expect(ageName(era)).not.toMatch(/Age Age/);
});

it('shows Egypt’s base Gold on both trade cards and descriptions', () => {
  for (const [building, gold] of [['Market', 2], ['Bank', 3]] as const) {
    for (const industry of [false, true]) {
      const item = { kind: 'Building', building } as const;
      expect(itemSummary(item, 'Egypt', industry)).toContain(`+${gold} Gold`);
      expect(itemDescription(item, 'Egypt', industry)).toContain(`+${gold} Gold`);
    }
  }
});

it("says each faction's own building yields on its build card, not the standard building's", () => {
  // A card summary that opens with yields ("+3 Food; upgrades your Granary") must give this faction's numbers.
  const lead = /^((?:\+\d+ [A-Z][a-z]+)(?:,? (?:and )?\+\d+ [A-Z][a-z]+)*)(?:;|$)/;
  const parse = (text: string) => Object.fromEntries([...text.matchAll(/\+(\d+) ([A-Z][a-z]+)/g)].map(([, n, y]) => [y.toLowerCase(), Number(n)]));
  const wrong: string[] = [];
  for (const faction of FACTIONS) for (const building of BUILDING_KINDS) {
    if (building === 'RiceStorehouse' || !lead.test(BUILDING_STATS[building].summary)) continue; // no people can build the Rice Storehouse
    const said = itemSummary({ kind: 'Building', building }, faction).match(lead);
    const real = Object.fromEntries(Object.entries(buildingStatsFor(faction, building).yields).filter(([, n]) => (n ?? 0) > 0));
    if (!said || JSON.stringify(parse(said[1])) !== JSON.stringify(Object.fromEntries(Object.keys(parse(said[1])).map((k) => [k, real[k]])))
      || Object.keys(real).some((k) => !(k in parse(said[1])))) wrong.push(`${faction} ${building}: "${said?.[1]}" vs ${JSON.stringify(real)}`);
  }
  expect(wrong).toEqual([]);
});
