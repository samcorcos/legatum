import { describe, expect, it } from 'vitest';
import { namingMoments } from './naming';
import { heldMoment, planMoments } from './moments';
import type { Event, PlayerView } from '../types';

const view = (units: unknown[]) => ({ me: 0, turn: 12, players: [{ id: 0, faction: 'Athens' }], units } as unknown as PlayerView);
const named = (owner: number, unit: number): Event => ({ type: 'UnitNamed', unit, owner, unit_kind: 'Spearman', name: 'Tridents of Amyclae', deed: 'Destroyed', place: 'Amyclae', at: { q: 1, r: 2 } });

describe('naming ceremony moments', () => {
  it('holds one card for each of your own units named this turn, never a rival', () => {
    const after = view([{ id: 7, owner: 0, kind: 'Spearman', pos: { q: 1, r: 2 }, level: 3, name: 'Tridents of Amyclae', record: { battles: 6, kills: 3 } }]);
    const moments = namingMoments([named(1, 9), named(0, 7)], after);
    expect(moments).toHaveLength(1);
    const m = moments[0]!;
    expect(m.naming).toMatchObject({ unit: 7, name: 'Tridents of Amyclae', deed: 'Destroyed', place: 'Amyclae', level: 3, record: { battles: 6, kills: 3 } });
    expect(heldMoment(m)).toBe(true);
    // Never folded into "+N more".
    expect(planMoments(moments).shown).toEqual(moments);
  });

  it('shows the name the unit carries now', () => {
    const after = view([{ id: 7, owner: 0, kind: 'Spearman', pos: { q: 1, r: 2 }, level: 3, name: 'The Iron Wall' }]);
    expect(namingMoments([named(0, 7)], after)[0]!.naming!.name).toBe('The Iron Wall');
  });

  it('holds a card for an aircraft named in its hangar, centred on its city', () => {
    const after = { ...view([]), aircraft: [{ id: 30, owner: 0, kind: 'Bomber', city: 4, hp: 100, level: 3, name: 'Pallas', record: { battles: 5 } }],
      cities: [{ id: 4, owner: 0, pos: { q: 5, r: 6 } }] } as unknown as PlayerView;
    const event: Event = { type: 'UnitNamed', unit: 30, owner: 0, unit_kind: 'Bomber', name: 'Pallas', deed: 'HeldGround', place: 'Athens', at: { q: 5, r: 6 } };
    const card = namingMoments([event], after)[0]!.naming!;
    expect(card).toMatchObject({ unit: 30, kind: 'Bomber', name: 'Pallas', air: true, at: { q: 5, r: 6 }, record: { battles: 5 } });
  });
});
