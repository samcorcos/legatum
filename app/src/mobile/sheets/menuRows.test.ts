import { describe, expect, it } from 'vitest';
import { accountRow, keptLine, menuRows, onlineLine, type MenuContext } from './menuRows';

const local: MenuContext = { kind: 'wasm', hostHere: false, turn: 12, godView: false, accounts: false, listed: false, hash: true };

describe('menuRows', () => {
  it('a local game: the spec rows, with Load from file and the game history under More, then End game, and Exit to title last', () => {
    expect(menuRows(local)).toEqual({
      rows: ['settings', 'guide', 'cities', 'earlier', 'save', 'more', 'end', 'exit'],
      more: ['load', 'history'],
    });
  });

  it('turn 1 has no earlier turn to load; accounts add a row under Settings', () => {
    expect(menuRows({ ...local, turn: 1, accounts: true }).rows).toEqual(['settings', 'account', 'guide', 'cities', 'save', 'more', 'end', 'exit']);
  });

  it('an online guest leaves the game; nothing to save or load, and More holds only the state line', () => {
    expect(menuRows({ ...local, kind: 'remote' })).toEqual({ rows: ['settings', 'guide', 'cities', 'more', 'leave'], more: [] });
    expect(menuRows({ ...local, kind: 'remote', hash: false }).rows).toEqual(['settings', 'guide', 'cities', 'leave']);
  });

  it('an online game that can be paused leads with Pause', () => {
    expect(menuRows({ ...local, kind: 'remote', pause: true }).rows[0]).toBe('pause');
    expect(menuRows(local).rows).not.toContain('pause');
  });

  it('an online host saves the hosted game, sees its public name, and ends the game for everyone', () => {
    expect(menuRows({ ...local, kind: 'remote', hostHere: true, listed: true }).rows)
      .toEqual(['settings', 'guide', 'cities', 'saveHosted', 'listed', 'more', 'end']);
    expect(menuRows({ ...local, kind: 'remote', hostHere: true }).rows).not.toContain('listed');
  });

  it('a finished game has nothing left to end: a local one is only left, a hosted one closed', () => {
    expect(menuRows({ ...local, finished: true }).rows).not.toContain('end');
    expect(menuRows({ ...local, kind: 'remote', hostHere: true, finished: true }).rows.at(-1)).toBe('close');
  });

  it('god view reaches Research from the menu and has no cities of its own', () => {
    const { rows } = menuRows({ ...local, godView: true });
    expect(rows).toContain('research');
    expect(rows).not.toContain('cities');
  });

  it('a watched game keeps no earlier turns', () => {
    expect(menuRows({ ...local, watching: true }).rows).toEqual(['settings', 'guide', 'cities', 'save', 'more', 'exit']);
  });

  it('offers Send feedback under the rulebook where the build can post it', () => {
    expect(menuRows({ ...local, feedback: true }).rows.slice(0, 3)).toEqual(['settings', 'guide', 'feedback']);
    expect(menuRows({ ...local, kind: 'remote', feedback: true }).rows).toContain('feedback');
  });

  it('liveFeedback adds a row directly under Settings when enabled', () => {
    expect(menuRows({ ...local, liveFeedback: true }).rows.slice(0, 3)).toEqual(['settings', 'liveFeedback', 'guide']);
    expect(menuRows({ ...local, liveFeedback: false }).rows).not.toContain('liveFeedback');
  });
});

describe('head and account lines', () => {
  it('say how the game is kept', () => {
    expect(keptLine(false, false, 'idle')).toBe('Saved each turn');
    expect(keptLine(true, true, 'synced')).toBe('Saved and synced each turn');
    expect(keptLine(true, true, 'offline')).toBe('Saved each turn · offline');
    expect(keptLine(true, true, 'idle')).toBe('Saved each turn');
    expect(keptLine(true, false, 'synced')).toBe('Saved each turn · not synced');
    expect(onlineLine('Online', true)).toBe('Online · you host it: keep the game open');
    expect(onlineLine('Disconnected', false)).toBe('Disconnected · the host keeps the game');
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
