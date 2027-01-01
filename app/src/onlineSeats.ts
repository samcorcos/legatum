// Online: each seat's status as the seat list shows it (ui/SeatBar.tsx::OnlineSeats). A human who is not connected reads "Away", or "Away · AI plays" while an AI plays
// the seat, never "Planning" (legatum-ui, online lobby and dropped players).
import { connectionOver, connectionWord } from './connectionWords';
import { unmetPlayer } from './empires';
import type { NetState } from './store';
import type { Faction, PlayerView } from './types';

interface SeatRow {
  seat: number;
  player: number;
  me: boolean;
  /** "You", or the seat's name. */
  name: string;
  /** Null when unknown, or when this seat has not met the empire. */
  faction: Faction | null;
  /** Ready, Planning, Away, Away · AI plays, or Observing (an empire that fell). Null on your own row once the connection is over: you are not planning. */
  status: 'Ready' | 'Planning' | 'Away' | 'Away · AI plays' | 'Observing' | null;
  ready: boolean;
  connected: boolean;
  /** The connection in a word or two: online, open, not connected; your own as the top bar says it (reconnecting, seat lost, seat taken, disconnected). */
  conn: string;
  orders: number;
  /** The host may let another player take this seat (the player is away and the seat still held for them). */
  canOpen: boolean;
  /** The host may take this player out of the seat. */
  canRemove: boolean;
}

/** You host, and a player who left can be let go: the seat list opens by itself. Remove is rare and waits behind Turn details (UI review, 2026-11-22). */
export const lostSeatToOpen = (net: NetState | null): boolean => !!net?.status.is_local && net.seats.some((st) => st.seat !== net.mySeat && !st.connected && st.reserved !== false);

export function seatRows(net: Pick<NetState, 'seats' | 'mySeat' | 'conn' | 'status' | 'credentialRejected'>, view: PlayerView | null, myReady: boolean, myOrders: number): SeatRow[] {
  return net.seats.map((st) => {
    const p = view?.players.find((x) => x.id === st.player);
    const me = st.seat === net.mySeat;
    const over = me && connectionOver(net);
    const connected = me ? net.conn === 'open' : !!st.connected;
    // The host takes Ready back when it loses a player, so your own row is not Ready until you are back.
    const ready = me ? myReady && connected : !!st.ready;
    const status: SeatRow['status'] = p?.alive === false ? 'Observing' : over ? null : !me && !connected ? (st.stand_in ? 'Away · AI plays' : 'Away') : ready ? 'Ready' : 'Planning';
    const conn = connected ? (me ? st.name ?? p?.name ?? '' : 'online') : me ? connectionWord(net).toLowerCase() : st.reserved === false ? 'open' : 'not connected';
    return {
      seat: st.seat, player: st.player, me, name: me ? 'You' : st.name ?? p?.name ?? 'Player',
      faction: p && !unmetPlayer(view!, p.id) ? p.faction : null, status, ready, connected, conn, orders: me ? myOrders : st.orders ?? 0,
      canOpen: !!net.status.is_local && !me && !connected && st.reserved !== false,
      canRemove: !!net.status.is_local && !me && (connected || st.reserved === false),
    };
  });
}
