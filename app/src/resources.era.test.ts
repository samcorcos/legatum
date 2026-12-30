// The era table the UI reads from the core's rules (strategic resources start in the Classical era).
import { expect, it } from 'vitest';
import { RULES } from './data';
import { RESOURCES, RESOURCE_INFO, STRATEGIC_RESOURCES, eraResource, isStrategic, unitSupplyKinds, resourceBenefitLines, supplyRuleText, supplyPerMine, fixClause } from './resources';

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

it('turn-1 units and civilians are free, a Classical unit costs Iron, and a Renaissance one Niter', () => {
  for (const u of ['Spearman', 'Archer', 'Horseman', 'Settler', 'Scout'] as const) expect(unitSupplyKinds(u, false), u).toEqual([]);
  expect(unitSupplyKinds('Phalangite', false)).toEqual(['Iron']);
  expect(unitSupplyKinds('Musketman', false)).toEqual(['Niter']);
});

it('German deposit, tile, and improvement copy says twice as much', () => {
  expect(supplyRuleText('Iron', 'Germany')).toContain('gives 4 Iron a turn, 6 with a Mine');
  expect(resourceBenefitLines('Iron', ['IronWorking'], 'Germany')).toContain('+4 Iron a turn inside your borders, +6 with a Mine');
  expect(resourceBenefitLines('Niter', ['Gunpowder'], 'Germany')).toContain('Used by your gunpowder units and Banks');
  for (const r of STRATEGIC_RESOURCES) expect(resourceBenefitLines(r, [], 'Rome').some((l) => l.startsWith('Used by your ')), r).toBe(true);
  expect(supplyPerMine('Germany')).toBe(2);
  expect(fixClause('Iron', true, 'Germany')).toContain('+2 Iron');
  expect(supplyRuleText('Iron', 'India')).toContain('gives 2 Iron a turn, 3 with a Mine');
});
