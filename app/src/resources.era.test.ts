// The era table the UI reads from the core's rules (strategic resources start in the Classical era).
import { expect, it } from 'vitest';
import { RULES } from './data';
import { RESOURCES, RESOURCE_INFO, STRATEGIC_RESOURCES, eraResource, isStrategic, unitCosts, resourceBenefitLines, supplyRuleText, supplyPerMine } from './resources';

it('the ten resources split into five bonus ones and five strategic ones in era order', () => {
  expect(RESOURCES).toHaveLength(10);
  expect(RESOURCES.filter(isStrategic).sort()).toEqual([...STRATEGIC_RESOURCES].sort());
  expect(STRATEGIC_RESOURCES).toEqual(['Iron', 'Niter', 'Coal', 'Oil', eraResource(8)]);
  expect(RESOURCE_INFO.Copper.class).toBe('Bonus');
  expect(RESOURCE_INFO.Fish.class).toBe('Bonus');
});

it('every era resource is strategic and every strategic resource is some era’s', () => {
  const eras = RULES.supply.eraResources as (string | null)[];
  // Nine eras; Oil covers the Machine Age, Electronic Age and Modern eras (user, 2026-11-14, and the ninth era's placeholder).
  expect(eras).toHaveLength(9);
  expect([eras[5], eras[6], eras[7]]).toEqual(['Oil', 'Oil', 'Oil']);
  for (const r of eras.filter(Boolean)) expect(RESOURCE_INFO[r as keyof typeof RESOURCE_INFO].class).toBe('Strategic');
  expect([...new Set(eras.filter(Boolean))].sort()).toEqual([...STRATEGIC_RESOURCES].sort());
  expect(eraResource(99)).toBe(eraResource(8));
  expect(eraResource(-1)).toBeNull();
});

it('turn-1 units and civilians are free, a Classical unit costs Iron, and a Renaissance one Niter', () => {
  for (const u of ['Spearman', 'Archer', 'Horseman', 'Settler', 'Scout'] as const) expect(unitCosts(u, false), u).toEqual([]);
  expect(unitCosts('Phalangite', false)).toEqual([{ kind: 'Iron', amount: 10 }]);
  expect(unitCosts('Musketman', false)).toEqual([{ kind: 'Niter', amount: 10 }]);
});

it('German deposit, tile, and improvement copy says twice as much', () => {
  expect(supplyRuleText('Iron', 'Germany', [], true)).toContain('gives 2 Iron a turn once it has a Mine');
  expect(resourceBenefitLines('Iron', ['IronWorking'], 'Germany')).toContain('+2 Iron a turn with a Mine');
  expect(resourceBenefitLines('Niter', ['Gunpowder'], 'Germany')).toContain('Used by your gunpowder units and Banks');
  for (const r of STRATEGIC_RESOURCES) expect(resourceBenefitLines(r, [], 'Rome').some((l) => l.startsWith('Used by your ')), r).toBe(true);
  expect(supplyPerMine('Germany')).toBe(2);
  // Steam Power doubles Iron in Industry, and nothing else.
  for (const [faction, n] of [['Germany', 4], ['Rome', 2]] as const) {
    expect(resourceBenefitLines('Iron', ['SteamPower'], faction, false, true)).toContain(`+${n} Iron a turn with a Mine`);
    expect(supplyRuleText('Iron', faction, ['SteamPower'], true)).toContain(`gives ${n} Iron a turn`);
    expect(resourceBenefitLines('Iron', ['SteamPower'], faction)).toContain(`+${n / 2} Iron a turn with a Mine`);
    expect(resourceBenefitLines('Niter', ['SteamPower'], faction, false, true)).toContain(`+${n / 2} Niter a turn with a Saltpetre Works`.replace('a Saltpetre', 'Saltpetre'));
  }
  expect(supplyRuleText('Iron', 'India', [], true)).toContain('gives 1 Iron a turn once it has a Mine');
});
