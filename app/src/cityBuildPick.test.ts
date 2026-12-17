import { describe, expect, it } from 'vitest';
import { advisorBuildPick } from './cityBuildPick';
import type { Order, PlayerView } from './types';

const view = (detail: Record<string, unknown>, owner = 0) => ({ me: 0, cities: [{ id: 7, owner, detail: { producing: null, production_queue: [], ...detail } }] }) as unknown as PlayerView;
const plan: Order[] = [{ type: 'SetProductionQueue', city: 7, queue: [{ kind: 'Building', building: 'Granary' }, { kind: 'Unit', unit: 'Spearman' }] }];

describe('the advisor pick for an idle city', () => {
  it("is the first item the plan starts in that city", () => {
    expect(advisorBuildPick(view({}), [], 7, plan)).toBe('b:Granary');
    expect(advisorBuildPick(view({}), [], 7, [{ type: 'SetProduction', city: 7, item: { kind: 'Unit', unit: 'Scout' } }])).toBe('u:Scout');
  });

  it('is nothing for a city already building, already queued, chosen this turn, a rival\'s, or with no plan', () => {
    expect(advisorBuildPick(view({ producing: { kind: 'Unit', unit: 'Spearman' } }), [], 7, plan)).toBeNull();
    expect(advisorBuildPick(view({ production_queue: [{ kind: 'Unit', unit: 'Spearman' }] }), [], 7, plan)).toBeNull();
    expect(advisorBuildPick(view({}), [{ type: 'SetProduction', city: 7, item: { kind: 'Unit', unit: 'Spearman' } }], 7, plan)).toBeNull();
    expect(advisorBuildPick(view({}, 1), [], 7, plan)).toBeNull();
    expect(advisorBuildPick(view({}), [], 7, null)).toBeNull();
    expect(advisorBuildPick(view({}), [], 8, plan)).toBeNull();
  });
});
