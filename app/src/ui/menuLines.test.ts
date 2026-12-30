import { describe, expect, it } from 'vitest';
import { accountRow, keptLine } from './menuLines';

describe('head and account lines', () => {
  it('say how the game is kept', () => {
    expect(keptLine(false, false, 'idle')).toBe('Saved each turn');
    expect(keptLine(true, true, 'synced')).toBe('Saved and synced each turn');
    expect(keptLine(true, true, 'offline')).toBe('Saved each turn · offline');
    expect(keptLine(true, true, 'idle')).toBe('Saved each turn');
    expect(keptLine(true, false, 'synced')).toBe('Saved each turn · not synced');
  });

  it('the account row is Sign in until signed in', () => {
    expect(accountRow(false, false, 'idle')).toEqual({ label: 'Sign in', sub: null });
    expect(accountRow(true, true, 'syncing')).toEqual({ label: 'Account', sub: 'Syncing…' });
    expect(accountRow(true, true, 'synced').sub).toBe('Synced');
    expect(accountRow(true, false, 'synced').sub).toBeNull();
    expect(accountRow(true, true, 'idle').sub).toBeNull();
    // The server answered with an error: not "Offline", and the game's own line claims nothing about syncing.
    expect(accountRow(true, true, 'offline').sub).toBe('Offline');
    expect(accountRow(true, true, 'refused').sub).toBe('Could not refresh');
    expect(accountRow(true, true, 'unsent').sub).toBe('Could not sync');
    expect(keptLine(true, true, 'offline')).toBe('Saved each turn · offline');
    expect(keptLine(true, true, 'refused')).toBe('Saved each turn');
    expect(keptLine(true, true, 'unsent')).toBe('Saved each turn');
  });
});
