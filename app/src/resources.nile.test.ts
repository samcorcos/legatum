import { describe, expect, it } from 'vitest';
import { RULES } from './data';
import { nileYields, resourceBenefitLines, resourceUsers, tileYields } from './resources';

// The Nile (core `economy::nile`): Egypt sees +50% Food and no Production on its tiles and cards.
describe('Egypt sees no Production', () => {
  it('adds 50% Food and drops Production on a worked tile', () => {
    const tile = { terrain: 'Plains', resource: null, improvement: null, landmark: null } as const;
    const plain = tileYields('India', tile);
    expect(plain.production).toBeGreaterThan(0);
    expect(tileYields('Egypt', tile)).toEqual({ ...plain, food: Math.floor((plain.food * RULES.egyptNileFoodPercent) / 100), production: 0 });
  });

  it('uses the 150% rule and floors odd per-tile Food without adding Production', () => {
    expect(RULES.egyptNileFoodPercent).toBe(150);
    for (const [food, expected] of [[0, 0], [1, 1], [2, 3], [3, 4], [5, 7]]) {
      expect(nileYields('Egypt', { food, production: 4, gold: 2, science: 1 }))
        .toEqual({ food: expected, production: 0, gold: 2, science: 1 });
    }
  });

  it('passes other factions through', () => {
    const y = { food: 1, production: 2, gold: 3, science: 0 };
    expect(nileYields('Germany', y)).toBe(y);
  });

  it('says a Quarry gives Egypt nothing, and a strategic deposit only its material', () => {
    expect(resourceBenefitLines('Stone', [], 'Egypt')).toEqual(['Nothing to build here: you have no Production']);
    // The Inca use no Gold: Copper gives them nothing until Steam Power adds +1 Production to Mines.
    expect(resourceBenefitLines('Copper', [], 'Inca')).toEqual(['Nothing to build here until Steam Power: the Inca use no Gold']);
    expect(resourceBenefitLines('Copper', ['SteamPower'], 'Inca')[0]).toMatch(/Production/);
    expect(resourceBenefitLines('Stone', [], 'India')[0]).toContain('Production');
    const iron = resourceBenefitLines('Iron', [], 'Egypt');
    expect(iron.join(' ')).not.toContain('Production');
    expect(iron[0]).toBe('+2 Iron a turn inside your borders, +3 with a Mine');
    expect(resourceBenefitLines('Wheat', [], 'Egypt')[0]).toMatch(/^\+3 Food/);
  });
});

describe('tileYields for non-resource terrain improvements', () => {
  it('adds flat +1 yields for terrain improvements (no auto-upgrade or Railways bonus) and ignores pillaged tiles', () => {
    const bareGrass = tileYields('India', { terrain: 'Grassland', resource: null, improvement: null, landmark: null });
    const farmGrass = tileYields('India', { terrain: 'Grassland', resource: null, improvement: { kind: 'Farm', upgraded: false }, landmark: null });
    const irrGrass = tileYields('India', { terrain: 'Grassland', resource: null, improvement: { kind: 'Farm', upgraded: true }, landmark: null });
    const pillagedGrass = tileYields('India', { terrain: 'Grassland', resource: null, improvement: { kind: 'Farm', upgraded: true, pillaged: true }, landmark: null });
    expect(farmGrass.food).toBe(bareGrass.food + 1);
    expect(irrGrass.food).toBe(bareGrass.food + 1);
    expect(pillagedGrass).toEqual(bareGrass);

    const bareHill = tileYields('India', { terrain: 'Hills', resource: null, improvement: null, landmark: null });
    const deepMine = tileYields('India', { terrain: 'Hills', resource: null, improvement: { kind: 'Mine', upgraded: true }, landmark: null });
    const railMine = tileYields('India', { terrain: 'Hills', resource: null, improvement: { kind: 'Mine', upgraded: true, railways: true }, landmark: null });
    expect(deepMine.production).toBe(bareHill.production + 1);
    expect(railMine.production).toBe(bareHill.production + 1);

    const bareCoast = tileYields('India', { terrain: 'Coast', resource: null, improvement: null, landmark: null });
    const aquaCoast = tileYields('India', { terrain: 'Coast', resource: null, improvement: { kind: 'Aquaculture', upgraded: false }, landmark: null });
    expect(aquaCoast.food).toBe(bareCoast.food + 1);
  });
});


it('adds fertilizer on top of ordinary and Wheat Farm yields only when the engine supplies it', () => {
  for (const resource of [null, 'Wheat'] as const) {
    const farm = { terrain: 'Grassland', resource, improvement: { kind: 'Farm', upgraded: true } } as const;
    const enriched = { ...farm, improvement: { ...farm.improvement, fertilizer_food: 2 } };
    expect(tileYields('India', enriched).food).toBe(tileYields('India', farm).food + 2);
  }
  expect(resourceUsers('Niter', 'India', true)).toContain('Fertilizer Works');
  expect(resourceUsers('Niter', 'India')).toContain('Banks');
});
