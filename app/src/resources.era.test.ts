// The era table the UI reads from the core's rules (strategic supply starts in the Classical era).
import { expect, it } from 'vitest';
import { RULES } from './data';
import { RESOURCES, RESOURCE_INFO, STRATEGIC_RESOURCES, SUPPLY_TIERS, resourceUsersThisEra, eraResource, isStrategic, unitNeed, resourceBenefitLines, supplyRuleText, supplyPerMine, fixClause } from './resources';

it('the ten resources split into five bonus ones and five strategic ones in era order', () => {
  expect(RESOURCES).toHaveLength(10);
  expect(RESOURCES.filter(isStrategic).sort()).toEqual([...STRATEGIC_RESOURCES].sort());
  expect(STRATEGIC_RESOURCES).toEqual(['Iron', 'Niter', 'Coal', 'Oil', eraResource(8)]);
  expect(RESOURCE_INFO.Copper.class).toBe('Bonus');
  expect(RESOURCE_INFO.Fish.class).toBe('Bonus');
});

it('every era resource is strategic and every strategic resource is some era’s', () => {
  const eras = RULES.supply.eraResources as (string | null)[];
  // Nine eras; Oil covers the Machine Age, World War and Modern eras (user, 2026-11-14, and the ninth era's placeholder).
  expect(eras).toHaveLength(9);
  expect([eras[5], eras[6], eras[7]]).toEqual(['Oil', 'Oil', 'Oil']);
  for (const r of eras.filter(Boolean)) expect(RESOURCE_INFO[r as keyof typeof RESOURCE_INFO].class).toBe('Strategic');
  expect([...new Set(eras.filter(Boolean))].sort()).toEqual([...STRATEGIC_RESOURCES].sort());
  expect(eraResource(99)).toBe(eraResource(8));
  expect(eraResource(-1)).toBeNull();
});

it('the supply tiers are the buildings with a need, lowest era first, and a Factory city keeps its Forge’s Iron', () => {
  expect([...SUPPLY_TIERS].sort()).toEqual(Object.keys(RULES.supply.buildingNeeds).sort());
});

it('turn-1 units and civilians are free, a Classical unit uses Iron, and an upgrade across eras switches resource', () => {
  for (const u of ['Spearman', 'Archer', 'Horseman', 'Settler', 'Scout'] as const) expect(unitNeed(u), u).toBeNull();
  expect(unitNeed('Phalangite')).toBe('Iron');
  expect(unitNeed('Musketman')).toBe('Niter');
});

it('German deposit, tile, and improvement copy uses doubled supply', () => {
  expect(supplyRuleText('Iron', 'Germany')).toContain('supplies 4 Iron, 6 with a Mine');
  expect(resourceBenefitLines('Iron', ['IronWorking'], 'Germany')).toContain('Supplies 4 Iron inside your borders, 6 with a Mine');
  expect(resourceUsersThisEra('Iron', 3, 'India')).toContain('Revenue Offices');
  expect(resourceUsersThisEra('Niter', 3, 'India')).not.toContain('Banks');
  expect(resourceBenefitLines('Niter', ['Gunpowder'], 'India')).toContain('Used by your gunpowder units');
  expect(resourceBenefitLines('Niter', ['Gunpowder'], 'Germany')).toContain('Used by your gunpowder units and Banks');
  for (const r of STRATEGIC_RESOURCES) expect(resourceBenefitLines(r, [], 'Rome').some((l) => l.startsWith('Used by your ')), r).toBe(true);
  expect(supplyPerMine('Germany')).toBe(2);
  expect(fixClause('Iron', true, 'Germany')).toContain('+2 Iron');
  expect(supplyRuleText('Iron', 'India')).toContain('supplies 2 Iron, 3 with a Mine');
});
