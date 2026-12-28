import { expect, it } from 'vitest';
import { holdWhen, holdWords, ledgerLines } from './raceView';
import type { VpEmpire, VpModel, VpRow } from './vpModel';

const row = (label: string, over: Partial<VpRow> = {}): VpRow =>
  ({ team: 1, label, members: [{}], vp: 10, target: 10, rank: 1, isMine: false, unmet: false, tokens: [], pendingGoals: [], capitalStands: true, hold: { left: 4 }, ...over }) as unknown as VpRow;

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

it('a goal someone else holds names them as a sentence does', () => {
  const rome = { id: 1, name: 'Rome', held: [], goal: { id: 'goal-1', name: 'Colonia Victrix', icon: 'vp', owners: [2] } } as unknown as VpEmpire;
  const goalLine = (holder: Partial<VpEmpire>) => {
    const model = { empires: [rome, { id: 2, ...holder }], works: [], missions: [], capitals: [], eras: [] } as unknown as VpModel;
    return ledgerLines(model, rome).find((l) => l.kind === 'goal')!.value;
  };
  expect(goalLine({ name: 'Mongols' })).toBe('Colonia Victrix · held by the Mongols');
  expect(goalLine({ name: 'Sparta' })).toBe('Colonia Victrix · held by Sparta');
  expect(goalLine({ name: 'You', isMe: true })).toBe('Colonia Victrix · held by you');
  expect(goalLine({ name: 'Unknown empire', unmet: true })).toBe('Colonia Victrix · held by an unknown empire');
});

it('your own goal under way leaves "not yet" to its progress line; a rival\'s keeps it', () => {
  const goal = { id: 'goal-1', name: 'The Imperial Diwan', icon: 'vp', owners: [], progress: { value: 0, target: 1, label: 'Not built' } };
  const line = (over: object) => {
    const e = { id: 1, name: 'India', held: [], goal, ...over } as unknown as VpEmpire;
    return ledgerLines({ empires: [e], works: [], missions: [], capitals: [], eras: [] } as unknown as VpModel, e).find((l) => l.kind === 'goal')!;
  };
  expect(line({ isMe: true })).toMatchObject({ value: 'The Imperial Diwan', progress: goal.progress });
  expect(line({ isMe: false })).toMatchObject({ value: 'The Imperial Diwan · not yet' });
  expect(line({ isMe: false }).progress).toBeUndefined();
  expect(line({ isMe: true, goal: { ...goal, progress: undefined } })).toMatchObject({ value: 'The Imperial Diwan · not yet' });
});
