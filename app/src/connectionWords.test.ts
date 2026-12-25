import { expect, it } from 'vitest';
import { connectionTip, connectionWord, noConnectionReason, retrying } from './connectionWords';
import type { ConnState } from './remote';
import type { NetState } from './store';

const net = (conn: ConnState, is_local = false) => ({ conn, status: { is_local } as NetState['status'] });

it('says "Reconnecting" only while the game is retrying', () => {
  expect((['open', 'connecting', 'reconnecting', 'closed', 'taken'] as const).map((conn) => connectionWord({ conn })))
    .toEqual(['Online', 'Reconnecting', 'Reconnecting', 'Disconnected', 'Seat taken']);
  expect((['connecting', 'reconnecting', 'closed', 'taken'] as const).map((conn) => retrying({ conn }))).toEqual([true, true, false, false]);
  expect(retrying({ conn: 'reconnecting', credentialRejected: true })).toBe(false);
  expect(connectionTip(net('reconnecting'))).toBe('Connection lost: reconnecting automatically');
  expect(connectionTip(net('closed'))).toBe('Disconnected from the game.');
  expect(connectionTip(net('taken'))).toBe('This seat is now being played in another window.');
});

it('tells the host to keep the tab open only while connected', () => {
  expect(connectionTip(net('open'))).toBe('Connected to the host');
  expect(connectionTip(net('open', true))).toBe('You host this game in this tab, so keep it open.');
  expect(connectionTip(net('reconnecting', true))).toBe('Connection lost: reconnecting automatically');
});

it('never promises that a closed connection comes back by itself', () => {
  expect(noConnectionReason({ conn: 'reconnecting' })).toContain('Reconnecting');
  for (const conn of ['closed', 'taken'] as const) expect(noConnectionReason({ conn })).toBe('You are disconnected from the game. Rejoin it to end the turn.');
});

it('never says a host whose seat was refused is online or reconnecting', () => {
  for (const conn of ['open', 'reconnecting'] as const) {
    const refused = { ...net(conn, true), credentialRejected: true };
    expect(connectionWord(refused)).toBe('Seat lost');
    expect(connectionTip(refused)).toBe('You no longer hold your seat.');
    expect(noConnectionReason(refused)).toBe('You no longer hold your seat. Reclaim it to end the turn.');
  }
});
