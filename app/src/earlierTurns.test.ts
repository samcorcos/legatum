import { expect, it } from 'vitest';
import { earlierTurnForecast, NO_EARLIER_TURN, savedAgo } from './earlierTurns';
import { cloudPeoplesLabel, cloudSaveFaction, savedDay, signInCode, syncStatusLabel } from './platform/accountFlow';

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
  // Before the first answer nothing is known to be synced, and a game in no account is not.
  expect(syncStatusLabel('idle')).toBe('Syncing…');
  expect(syncStatusLabel('synced')).toBe('Synced');
  expect(syncStatusLabel('synced', true)).toBe('1 game not synced');
  expect(syncStatusLabel('offline', true)).toBe('Offline');
  expect(cloudPeoplesLabel({ faction: 'Rome & Egypt', label: 'x' })).toBe('Rome & Egypt');
  expect(cloudPeoplesLabel({ faction: 'Rome & Egypt & India & Celts', label: 'x' })).toBe('Rome, Egypt +2');
  expect(cloudPeoplesLabel({ faction: undefined, label: '' })).toBe('Saved game');
});

it('says when a turn or a synced game was saved, in words that help choose', () => {
  const now = new Date(2026, 11, 17, 15, 0);
  const ago = (min: number) => new Date(now.getTime() - min * 60_000).toISOString();
  expect(savedAgo(ago(0), now)).toBe('just now');
  expect(savedAgo(ago(12), now)).toBe('12 min ago');
  expect(savedAgo(ago(60), now)).toBe('1 hour ago');
  expect(savedAgo(ago(180), now)).toBe('3 hours ago');
  expect(savedAgo(new Date(2026, 11, 12, 9).toISOString(), now)).toBe('12 Dec');
  expect(savedDay(new Date(2026, 11, 17, 1).toISOString(), now)).toBe('Today');
  expect(savedDay(new Date(2026, 11, 16, 23).toISOString(), now)).toBe('Yesterday');
  expect(savedDay(new Date(2026, 11, 1, 18).toISOString(), now)).toBe('1 Dec');
  expect(savedDay(new Date(2025, 11, 1, 18).toISOString(), now)).toBe('1 Dec 2025');
  expect(cloudSaveFaction({ faction: 'Rome & Egypt' })).toBe('Rome');
  expect(cloudSaveFaction({ faction: undefined })).toBeNull();
});
