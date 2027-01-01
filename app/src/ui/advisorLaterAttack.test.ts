// The advisor names no fight result for a melee attack that lands on a later turn (#1551).
import { describe, expect, it } from 'vitest';
import { advisorWhy, type AdvisorContext } from './advisorModel';
import { laterAttackFixture } from '../test/laterAttackFixture';
import { viewFromFixture } from '../test/fixtureEngine';
import type { Order } from '../types';

const stub = (win: number) => (() => ({ win_chance: win })) as unknown as AdvisorContext['forecast'];

describe('advisor on a melee attack that lands on a later turn', () => {
  const { fixture, far, near, target } = laterAttackFixture();
  const view = viewFromFixture(fixture, 0);
  const farUnit = view.units.find((u) => u.id === far)!;
  const nearUnit = view.units.find((u) => u.id === near)!;
  const farMove: Order = { type: 'MoveUnit', unit: far, to: target };
  const nearMove: Order = { type: 'MoveUnit', unit: near, to: target };

  it('explains the move toward the target, with no odds and no combined result', () => {
    for (const why of [advisorWhy(farMove, view, undefined, farUnit, stub(100), [nearMove]), advisorWhy(farMove, view, undefined, farUnit, stub(0))]) {
      expect(why).toBe("Your Spearman can't reach the enemy Spearman this turn. It moves closer, then needs a new order.");
      expect(why).not.toMatch(/combined|destroys|survives/);
    }
  });

  it('a reachable attack still says its result, and a later partner is not a combined attack', () => {
    expect(advisorWhy(nearMove, view, undefined, nearUnit, stub(100))).toBe('This attack destroys the target.');
    expect(advisorWhy(nearMove, view, undefined, nearUnit, stub(100), [farMove])).toBe('This attack destroys the target.');
  });
});
