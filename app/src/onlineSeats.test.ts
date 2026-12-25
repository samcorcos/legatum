import { describe, expect, it } from 'vitest';
import { seatRows } from './onlineSeats';
import type { NetState } from './store';
import type { PlayerView } from './types';

const view = { me: 0, players: [{ id: 0, name: 'Ada', faction: 'Rome', alive: true }, { id: 1, name: 'Alice', faction: 'India', alive: true }, { id: 2, name: 'Bo', faction: 'Egypt', alive: false }] } as unknown as PlayerView;
const net = (over: Partial<NetState> = {}): NetState => ({
  status: { is_local: true } as NetState['status'], mySeat: 0, conn: 'open',
  seats: [
    { seat: 0, player: 0, name: 'Ada', connected: true, ready: false, orders: 0 },
    { seat: 1, player: 1, name: 'Alice', connected: false, ready: false, orders: 2, stand_in: true },
    { seat: 2, player: 2, name: 'Bo', connected: false, ready: false, orders: 0 },
  ] as NetState['seats'],
  ...over,
});

describe('online seats as the seat list shows them', () => {
  it('you, an away player a Hard AI plays, and a fallen empire', () => {
    const rows = seatRows(net(), view, true, 3);
    expect(rows.map((r) => [r.name, r.status, r.conn, r.orders])).toEqual([
      ['You', 'Ready', 'Ada', 3],
      ['Alice', 'Away · AI plays', 'not connected', 2],
      ['Bo', 'Observing', 'not connected', 0],
    ]);
    expect(rows[1]).toMatchObject({ canOpen: true, canRemove: false, faction: 'India' });
  });

  it('a connected guest reads Planning and only the host may remove them; your own row says when you are reconnecting', () => {
    const seats = net().seats.map((s) => (s.seat === 1 ? { ...s, connected: true, stand_in: false } : s));
    const host = seatRows(net({ seats, conn: 'reconnecting' }), view, false, 0);
    expect(host[0]).toMatchObject({ status: 'Planning', conn: 'reconnecting' });
    // The host has taken your Ready back.
    expect(seatRows(net({ seats, conn: 'reconnecting' }), view, true, 0)[0]).toMatchObject({ status: 'Planning', ready: false });
    expect(seatRows(net({ seats, conn: 'reconnecting', credentialRejected: true }), view, false, 0)[0].conn).toBe('seat lost');
    expect(seatRows(net({ seats, conn: 'taken' }), view, false, 0)[0].conn).toBe('seat taken');
    expect(seatRows(net({ seats, conn: 'closed' }), view, false, 0)[0].conn).toBe('disconnected');
    // Once the connection is over your own row has no badge, ready or not; everyone else keeps theirs.
    for (const over of [{ conn: 'taken' }, { conn: 'closed' }, { conn: 'reconnecting', credentialRejected: true }] as const) {
      const rows = seatRows(net({ seats, ...over }), view, true, 0);
      expect(rows[0]).toMatchObject({ status: null, ready: false });
      expect(rows[1].status).toBe('Planning');
    }
    expect(host[1]).toMatchObject({ status: 'Planning', conn: 'online', canRemove: true, canOpen: false });
    const guest = seatRows(net({ seats, status: { is_local: false } as NetState['status'] }), view, false, 0);
    expect(guest.every((r) => !r.canOpen && !r.canRemove)).toBe(true);
  });
});
