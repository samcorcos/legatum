import { expect, it } from 'vitest';
import { allianceUpkeep, TREATY_DEFINITION } from './treaties';
import type { DiplomaticAction, PlayerView } from './types';

const alliance = (to: number, upkeep: number): DiplomaticAction =>
  ({ order: { type: 'ProposeTreaty', to, kind: 'Alliance' }, effective_turn: 2, cost: 0, upkeep, blocked_reason: null });

it("an Alliance's upkeep is the engine's quote for that empire", () => {
  const peace: DiplomaticAction = { ...alliance(1, 9), order: { type: 'ProposeTreaty', to: 1, kind: 'Peace' } };
  const view = { diplomacy: { actions: [peace, alliance(2, 2), { ...alliance(1, 4), blocked_reason: 'Already allied' }] } } as unknown as PlayerView;
  expect(allianceUpkeep(view, 1)).toBe(4);
  expect(allianceUpkeep(view, 2)).toBe(2);
  expect(allianceUpkeep(view, 3)).toBeUndefined();
});

it('the definition names no price, because the Inca pay none', () => {
  expect(TREATY_DEFINITION.Alliance).not.toMatch(/Gold|pay/);
});
