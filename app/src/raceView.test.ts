import { expect, it } from 'vitest';
import { holdWhen, holdWords } from './raceView';
import type { VpRow } from './vpModel';

const row = (label: string, over: Partial<VpRow> = {}): VpRow =>
  ({ team: 1, label, members: [{}], vp: 10, target: 10, rank: 1, isMine: false, unmet: false, tokens: [], capitalStands: true, hold: { left: 4 }, ...over }) as unknown as VpRow;

it('the countdown verb agrees with the empire’s name', () => {
  expect(holdWords(row('Mongols'))).toBe('The Mongols win in 4 turns');
  expect(holdWords(row('Inca · Sam'))).toBe('The Inca · Sam win in 4 turns');
  expect(holdWords(row('Rome'))).toBe('Rome wins in 4 turns');
  expect(holdWords(row('Rome & Egypt', { members: [{}, {}] as VpRow['members'] }))).toBe('Rome and Egypt win in 4 turns');
  // A fallen team-mate leaves `members`, but the team's name still lists it.
  expect(holdWords(row('Rome & Egypt'))).toBe('Rome and Egypt win in 4 turns');
  // How many peoples an unmet empire has is not public.
  expect(holdWords(row('Unknown', { unmet: true, members: [{}, {}] as VpRow['members'] }))).toBe('An unknown empire wins in 4 turns');
});

it('a hold that ends now says so, never "in 0 turns"', () => {
  expect([0, 1, 2].map(holdWhen)).toEqual(['this turn', 'in 1 turn', 'in 2 turns']);
});
