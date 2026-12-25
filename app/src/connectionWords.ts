// An online game's connection in a word and in a sentence, for every screen that says how it stands.
import { hostedRoomId } from './net/hosting';
import { listedRoomName } from './net/roomName';
import type { NetState } from './store';

/** What the words are read from. A host whose seat was refused is not reconnecting: nothing changes until they reclaim it. */
type Connection = Pick<NetState, 'conn' | 'credentialRejected'>;

/** The connection in a word or two. `closed` is over: nothing retries until the player rejoins. */
export function connectionWord(net: Connection): string {
  if (net.credentialRejected) return 'Seat lost';
  switch (net.conn) {
    case 'open': return 'Online';
    case 'taken': return 'Seat taken';
    case 'closed': return 'Disconnected';
    default: return 'Reconnecting';
  }
}

/** Whether the app is trying to get back by itself. Otherwise a lost connection waits for the player: reclaim, rejoin or leave. */
export const retrying = (net: Connection): boolean => connectionWord(net) === 'Reconnecting';

/** Whether the connection is over: down, with nothing retrying. The way on is the banner's buttons. */
export const connectionOver = (net: Connection): boolean => net.conn !== 'open' && !retrying(net);

/**
 * Whether the turn button is off for the connection, and so names it. While the app is reconnecting, a decision that is
 * left can still be opened: orders given meanwhile are kept, and sent if the turn has not moved on (remote.ts,
 * `unsentOrders`). Ready always needs the host.
 */
export const turnHeld = (net: Connection, decisionLeft: boolean): boolean => net.conn !== 'open' && (!decisionLeft || connectionOver(net));

/** Why the turn can't be ended while the connection is down. */
export function noConnectionReason(net: Connection | null): string {
  if (net?.credentialRejected) return 'You no longer hold your seat. Reclaim it to end the turn.';
  const conn = net?.conn;
  return conn === 'closed' || conn === 'taken'
    ? 'You are disconnected from the game. Rejoin it to end the turn.'
    : 'Reconnecting to the host. You can end the turn once it is back.';
}

/** The host's tip: keep the tab open, and the game's name in the public list so friends can find it. */
function hostTip(roomId: string | null): string {
  const keep = 'You host this game in this tab, so keep it open.';
  return roomId ? `${keep} In the game list it is “${listedRoomName(roomId)}”.` : keep;
}

/** The connection in a sentence, for every state: a crowded bar shows only its mark. */
export function connectionTip(net: Connection & Pick<NetState, 'status'>): string {
  if (net.credentialRejected) return 'You no longer hold your seat.';
  switch (net.conn) {
    case 'open': return net.status.is_local ? hostTip(hostedRoomId()) : 'Connected to the host';
    case 'taken': return 'This seat is now being played in another window.';
    case 'closed': return 'Disconnected from the game.';
    default: return 'Connection lost: reconnecting automatically';
  }
}
