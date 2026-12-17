import { expect, it } from 'vitest';
import { earlierTurnForecast, NO_EARLIER_TURN } from './earlierTurns';
import { cloudPeoplesLabel, signInCode, syncStatusLabel } from './platform/accountFlow';

it('says which turns are played again and that what was done in them is lost', () => {
  expect(earlierTurnForecast(11, 12)).toBe('Turn 11 is played again. What you did in it is lost.');
  expect(earlierTurnForecast(8, 12)).toBe('Turns 8 to 11 are played again. What you did in them is lost.');
  expect(NO_EARLIER_TURN).toMatch(/^No earlier turn is saved yet\. The game keeps the last \d+ turns\.$/);
});

it('reads a sign-in code, a sync state and a synced game the same way on both layouts', () => {
  expect(signInCode(' 123 456 ')).toBe('123456');
  expect(signInCode('12345')).toBeNull();
  expect(signInCode('abcdef')).toBeNull();
  expect(syncStatusLabel('syncing')).toBe('Syncing…');
  expect(syncStatusLabel('offline')).toBe('Offline');
  expect(syncStatusLabel('idle')).toBe('Synced');
  expect(cloudPeoplesLabel({ faction: 'Rome & Egypt', label: 'x' })).toBe('Rome & Egypt');
  expect(cloudPeoplesLabel({ faction: 'Rome & Egypt & India & Celts', label: 'x' })).toBe('Rome, Egypt +2');
  expect(cloudPeoplesLabel({ faction: undefined, label: '' })).toBe('Saved game');
});
