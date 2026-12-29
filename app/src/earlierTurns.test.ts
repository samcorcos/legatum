import { expect, it } from 'vitest';
import { earlierTurnForecast, leavingTurn, NO_EARLIER_TURN, savedAgo } from './earlierTurns';
import { cloudPeoplesLabel, cloudSaveFaction, savedDay, settingsSyncLine, shownSync, signInCode, syncStatusLabel } from './platform/accountFlow';
import type { PlayerView } from './types';

it('says which turns are played again and that what was done in them is lost', () => {
  expect(earlierTurnForecast(11, 12, false)).toBe('Turn 11 is played again. What you did in it is lost.');
  expect(earlierTurnForecast(10, 12, false)).toBe('Turns 10 and 11 are played again. What you did in them is lost.');
  expect(earlierTurnForecast(8, 12, false)).toBe('Turns 8 to 11 are played again. What you did in them is lost.');
  expect(earlierTurnForecast(9, 12, true)).toBe('Turns 9 to 11 are played again. What you did in them, and your orders this turn, are lost.');
  expect(earlierTurnForecast(11, 12, true)).toBe('Turn 11 is played again. What you did in it, and your orders this turn, are lost.');
  expect(NO_EARLIER_TURN).toMatch(/^No earlier turn is saved yet\. The game keeps the last \d+ turns\.$/);
});

it('names the turn a finished game ended on, not the one after it', () => {
  const over = { turn: 203, finished: true, history: { chronicle: [{ kind: 'Won', turn: 202, team: 0, reason: '' }] } } as unknown as PlayerView;
  expect(leavingTurn(over, 203)).toBe('This game ended on turn 202. It opens at the start of the turn you choose.');
  expect(leavingTurn({ ...over, continued_after_victory: true }, 210)).toBe('You are on turn 210. The game opens at the start of the turn you choose.');
  expect(leavingTurn(undefined, 12)).toBe('You are on turn 12. The game opens at the start of the turn you choose.');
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
  // Settings names what is wrong in the same words, and says when nothing is.
  expect(settingsSyncLine('synced', false)).toBe('Your games are kept across devices');
  expect(settingsSyncLine('idle', false)).toBe('Your games are kept across devices');
  expect(settingsSyncLine('synced', true)).toBe('1 game not synced');
  expect(settingsSyncLine('syncing', true)).toBe('Syncing…');
  expect(settingsSyncLine('offline', true)).toBe('Offline');
  expect(settingsSyncLine('offline', false, true)).toBe('Offline');
  expect(settingsSyncLine('refused', false, true)).toBe('Could not refresh');
  expect(settingsSyncLine('unsent', false, true)).toBe('Could not sync');
  // "Offline" only when the server was not reached. When it answered with an error, the labels say what the Account page says.
  expect(shownSync({ syncState: 'offline', lastList: 'unreached', answered: false })).toBe('offline');
  expect(shownSync({ syncState: 'offline', lastList: 'refused', answered: false })).toBe('offline');
  expect(shownSync({ syncState: 'offline', lastList: 'loaded', answered: true })).toBe('unsent');
  expect(shownSync({ syncState: 'offline', lastList: 'refused', answered: true })).toBe('refused');
  expect(shownSync({ syncState: 'synced', lastList: 'refused', answered: true })).toBe('synced');
  expect(syncStatusLabel('unsent')).toBe('Could not sync');
  expect(syncStatusLabel('refused')).toBe('Could not refresh');
  expect(settingsSyncLine('refused', true)).toBe('Could not refresh');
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
