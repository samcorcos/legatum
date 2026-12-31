import { expect, it } from 'vitest';
import { allianceUpkeep } from './treaties';
import type { PlayerView } from './types';

const view = (...players: [team: number, cities: number, extra?: object][]) =>
  ({ team: 0, players: players.map(([team, cities, extra], id) => ({ id, team, cities, alive: true, ...extra })) }) as unknown as PlayerView;

it('an Alliance costs both sides 1 Gold for each city of the smallest empire in it', () => {
  expect(allianceUpkeep(view([0, 8], [1, 4], [2, 1]), 1)).toBe(4);
  expect(allianceUpkeep(view([0, 4], [1, 8]), 1)).toBe(4);
  // A teammate counts, an eliminated one does not.
  expect(allianceUpkeep(view([0, 8], [0, 3], [1, 4]), 1)).toBe(3);
  expect(allianceUpkeep(view([0, 8], [0, 0, { alive: false }], [1, 4]), 1)).toBe(4);
  // Occupied cities don't count, and it never costs less than 1.
  expect(allianceUpkeep(view([0, 8], [1, 4, { occupied_cities: 1 }]), 1)).toBe(3);
  expect(allianceUpkeep(view([0, 8], [1, 1, { occupied_cities: 1 }]), 1)).toBe(1);
});
