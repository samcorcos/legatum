// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { newLobby, setSlot } from '../lobby';
import { rememberedSeat } from '../remote';
import { configFromLobby, type StagingState } from '../staging';
import { useGame } from '../store';
import { FakeSocket } from '../test/fakeSocket';
import { StagingScreen } from './StagingScreen';
import { GuestRoom } from '../mobile/pregame/GameRoom';
import { setJoinCode } from '../remote';

vi.mock('./HexBackdrop', () => ({ HexBackdrop: () => null }));

class Socket extends FakeSocket {
  static all: Socket[] = [];
  constructor(url: string) { super(url); Socket.all.push(this); }
}

function makeRoom(withGuest = false): StagingState {
  let l = newLobby('host', '7');
  l = setSlot(l, 2, { kind: 'human' });
  const { seed: _seed, ...config } = configFromLobby(l);
  const occupants = config.seats.map((s, i) => {
    if (i === 0) return { name: 'Host', faction: s.faction, ready: false, connected: true, is_host: true };
    if (i === 1 && withGuest) return { name: 'Alice', faction: s.faction, ready: false, connected: true, is_host: false };
    return null;
  });
  return { room_id: 'r1', config, occupants };
}

let root: Root;
let host: HTMLDivElement;

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  vi.stubGlobal('WebSocket', Socket);
  Socket.all = [];
  sessionStorage.clear();
  setJoinCode('');
  document.body.innerHTML = '';
  host = document.body.appendChild(document.createElement('div'));
  root = createRoot(host);
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  act(() => {
    root.unmount();
    useGame.getState().exitStaging();
  });
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const button = (label: string) => [...host.querySelectorAll('button')].find((b) => b.textContent?.includes(label));

it('does not soft-lock when stagingSeat is set but the occupant is missing (ghost seat)', () => {
  const room = makeRoom(false);
  useGame.setState({
    screen: 'staging',
    staging: room,
    stagingSeat: 1,
    stagingConnected: true,
    stagingLeaving: false,
    net: { status: { mode: 'server', has_game: false, turn: 0, seats: [], is_local: false, staging: room }, mySeat: null, seats: [], conn: 'closed', locked: true },
  });
  act(() => root.render(<StagingScreen />));
  act(() => Socket.all[0].open());
  expect(host.querySelector('#join-code-input')).not.toBeNull();
  expect(host.querySelector('.lobby-dock-note')?.textContent).toBe('Take an open seat to play.');
  act(() => useGame.getState().setJoinCodeText('WOLF42'));
  const takeButtons = [...host.querySelectorAll<HTMLButtonElement>('button.take-seat')];
  expect(takeButtons.length).toBeGreaterThan(0);
  expect(takeButtons.every((b) => !b.disabled)).toBe(true);
});

it('disables Take seat and Ready while disconnected or leaving', () => {
  const room = makeRoom(false);
  useGame.setState({
    screen: 'staging',
    staging: room,
    stagingSeat: null,
    stagingConnected: false,
    stagingLeaving: false,
  });
  act(() => root.render(<StagingScreen />));
  // Disconnected + unseated: Take seat must be disabled.
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => b.disabled)).toBe(true);

  // Connected + unseated: Take seat is enabled.
  act(() => useGame.setState({ stagingConnected: true }));
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => !b.disabled)).toBe(true);

  // Seated + connected: Ready and Leave seat are enabled.
  const seatedRoom = makeRoom(true);
  act(() => useGame.setState({ staging: seatedRoom, stagingSeat: 1, stagingConnected: true, stagingLeaving: false }));
  expect(button('Ready')!.disabled).toBe(false);
  expect(button('Leave seat')!.disabled).toBe(false);

  // Seated + disconnected: both Ready and Leave seat are disabled.
  act(() => useGame.setState({ stagingConnected: false }));
  expect(button('Ready')!.disabled).toBe(true);
  expect(button('Leave seat')!.disabled).toBe(true);

  // Seated + leaving: both Ready and Leave seat are disabled.
  act(() => useGame.setState({ stagingConnected: true, stagingLeaving: true }));
  expect(button('Ready')!.disabled).toBe(true);
  expect(button('Leave seat')!.disabled).toBe(true);
});

it('calls exitStaging() on unmount cleanup so the staging socket is closed', () => {
  act(() => root.render(<StagingScreen />));
  expect(Socket.all).toHaveLength(1);
  act(() => Socket.all[0].open());
  expect(useGame.getState().stagingConnected).toBe(true);
  act(() => root.unmount());
  expect(Socket.all[0].readyState).toBe(3);
  expect(useGame.getState()).toMatchObject({ staging: null, stagingSeat: null, stagingConnected: false, stagingLeaving: false });
});

it('automatically claims the first open seat on arrival in an unlocked room and does not auto-reclaim after leaving', () => {
  const room = makeRoom(false);
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });

  // Arrival in an unlocked room immediately sends exactly one claim for the first open seat.
  const takes = sock.sent.filter((m) => m.type === 'staging_take');
  expect(takes).toHaveLength(1);
  expect(takes[0]).toMatchObject({ type: 'staging_take', seat: 1 });
  expect(host.querySelector('.lobby-dock-note')?.textContent).toBe('Taking your seat…');
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => b.disabled)).toBe(true);

  // Server confirms the claim and sends the updated occupant snapshot.
  const seatedRoom = makeRoom(true);
  act(() => {
    sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'seat-secret' });
    sock.push({ type: 'staging', state: seatedRoom });
  });

  expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'seat-secret' });
  expect(button('Ready')!.disabled).toBe(false);
  expect(button('Leave seat')!.disabled).toBe(false);

  // Ready and Leave seat both work cleanly.
  act(() => button('Ready')!.click());
  expect(sock.sent.at(-1)).toEqual({ type: 'staging_ready', ready: true });

  act(() => button('Leave seat')!.click());
  expect(sock.sent.at(-1)).toEqual({ type: 'staging_leave' });
  act(() => {
    sock.push({ type: 'staging_left', room_id: 'r1' });
    sock.push({ type: 'staging', state: room });
  });
  expect(useGame.getState().stagingSeat).toBeNull();
  expect(rememberedSeat()).toBeNull();
  // Leaving a seat suppresses auto-claim so the guest can intentionally pick another seat.
  expect(sock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(1);

  // Double-clicking Take seat manually still sends at most one claim while in flight.
  const takeBtns = [...host.querySelectorAll<HTMLButtonElement>('button.take-seat')];
  expect(takeBtns.length).toBeGreaterThan(1);
  act(() => {
    takeBtns[1].click();
    takeBtns[1].click();
  });
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => b.disabled)).toBe(true);
  act(() => {
    host.querySelector<HTMLButtonElement>('button.take-seat')?.click();
  });
  expect(sock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(2);
  expect(sock.sent.filter((m) => m.type === 'staging_take')[1]).toMatchObject({ type: 'staging_take', seat: 2 });
});

it('falls back automatically to the next open seat when the first auto-claimed seat is taken in a race', () => {
  const room = makeRoom(false);
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });

  // First auto-claim targeted seat 1.
  expect(sock.sent.filter((m) => m.type === 'staging_take')).toEqual([
    expect.objectContaining({ type: 'staging_take', seat: 1 }),
  ]);

  // Another guest took seat 1 simultaneously: automatically try seat 2 with no error banner.
  act(() => sock.push({ type: 'error', code: 'seat_occupied', message: 'Already taken' }));
  expect(useGame.getState().error).toBeNull();
  const takes = sock.sent.filter((m) => m.type === 'staging_take');
  expect(takes).toHaveLength(2);
  expect(takes[1]).toMatchObject({ type: 'staging_take', seat: 2 });
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => b.disabled)).toBe(true);

  // If every remaining seat is also taken, clear the claiming guard so the guest can retry later.
  act(() => sock.push({ type: 'error', code: 'seat_occupied', message: 'Already taken' }));
  const takeBtns = [...host.querySelectorAll<HTMLButtonElement>('button.take-seat')];
  expect(takeBtns.every((b) => !b.disabled)).toBe(true);
  act(() => takeBtns[1].click());
  expect(sock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(3);
});

it('does not auto-claim in a locked room and reveals the code box cleanly on join_code_needed', () => {
  const room = makeRoom(false);
  useGame.setState({
    screen: 'staging',
    net: { status: { mode: 'server', has_game: false, turn: 0, seats: [], is_local: false, staging: room }, mySeat: null, seats: [], conn: 'closed', locked: true },
  });
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });
  expect(sock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(0);
  expect(host.querySelector('#join-code-input')).not.toBeNull();

  // Invite-link join (locked initially unknown): auto-claim discovers join_code_needed, reveals code box without a toast, and stops retrying.
  act(() => {
    root.unmount();
    useGame.getState().exitStaging();
  });
  root = createRoot(host);
  useGame.setState({
    screen: 'staging',
    net: { status: { mode: 'server', has_game: false, turn: 0, seats: [], is_local: false, staging: room }, mySeat: null, seats: [], conn: 'closed', locked: false },
  });
  act(() => root.render(<StagingScreen />));
  const inviteSock = Socket.all[1];
  act(() => {
    inviteSock.open();
    inviteSock.push({ type: 'staging', state: room });
  });
  expect(inviteSock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(1);
  act(() => inviteSock.push({ type: 'error', code: 'join_code_needed', message: 'This game needs a private code.' }));
  expect(useGame.getState()).toMatchObject({ error: null, stagingSeat: null, net: { locked: true } });
  expect(host.querySelector('#join-code-input')).not.toBeNull();
  // Subsequent room snapshots do not auto-retry while the player enters the code.
  act(() => inviteSock.push({ type: 'staging', state: room }));
  expect(inviteSock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(1);
});

it('recovers end-to-end when a confirmed seat disappears in a later snapshot of the same room', () => {
  const emptyRoom = makeRoom(false);
  const seatedSeat1 = makeRoom(true);
  const seatedSeat2: StagingState = {
    ...emptyRoom,
    occupants: emptyRoom.occupants.map((o, i) => i === 2
      ? { name: 'Player', faction: emptyRoom.config.seats[2].faction, ready: false, connected: true, is_host: false }
      : o),
  };

  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: emptyRoom });
  });

  // Initial arrival automatically claims seat 1.
  expect(host.querySelector('.lobby-dock-note')?.textContent).toBe('Taking your seat…');
  act(() => {
    sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'token-old' });
    sock.push({ type: 'staging', state: seatedSeat1 });
  });
  expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'token-old' });
  expect(button('Ready')!.disabled).toBe(false);

  // Deliver a snapshot of the same room with seat 1's occupant missing (does not auto-reclaim).
  act(() => sock.push({ type: 'staging', state: emptyRoom }));
  expect(useGame.getState()).toMatchObject({ stagingSeat: null, stagingClaiming: false });
  expect(rememberedSeat()).toBeNull();
  expect(host.querySelector('.lobby-dock-note')?.textContent).toBe('Take an open seat to play.');
  const openTakeBtns = [...host.querySelectorAll<HTMLButtonElement>('button.take-seat')];
  expect(openTakeBtns).toHaveLength(2);
  expect(openTakeBtns.every((b) => !b.disabled)).toBe(true);

  // Click open seat 2: exactly one new tokenless staging_take goes out and the UI enters claiming.
  const takesBefore = sock.sent.filter((m) => m.type === 'staging_take').length;
  act(() => openTakeBtns[1].click());
  const takesAfter = sock.sent.filter((m) => m.type === 'staging_take');
  expect(takesAfter).toHaveLength(takesBefore + 1);
  expect(takesAfter.at(-1)).toMatchObject({ type: 'staging_take', seat: 2 });
  expect(takesAfter.at(-1)).not.toHaveProperty('token');
  expect(host.querySelector('.lobby-dock-note')?.textContent).toBe('Taking your seat…');

  // Confirm the new seat credential and verify Ready and Leave seat both work.
  act(() => {
    sock.push({ type: 'staging_taken', room_id: 'r1', seat: 2, token: 'token-new' });
    sock.push({ type: 'staging', state: seatedSeat2 });
  });
  expect(rememberedSeat()).toMatchObject({ seat: 2, roomId: 'r1', token: 'token-new' });
  expect(button('Ready')!.disabled).toBe(false);
  expect(button('Leave seat')!.disabled).toBe(false);

  act(() => button('Ready')!.click());
  expect(sock.sent.at(-1)).toEqual({ type: 'staging_ready', ready: true });

  act(() => button('Leave seat')!.click());
  expect(sock.sent.at(-1)).toEqual({ type: 'staging_leave' });
  act(() => sock.push({ type: 'staging_left', room_id: 'r1' }));
  expect(useGame.getState().stagingSeat).toBeNull();
  expect(rememberedSeat()).toBeNull();
});

it.each(['seated', 'claiming'] as const)('desktop Back while %s sends staging_leave before closing and clears the saved seat', (stage) => {
  const room = makeRoom(false);
  const seatedRoom = makeRoom(true);
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });
  expect(sock.sent).toEqual([
    { type: 'staging_watch' },
    expect.objectContaining({ type: 'staging_take', seat: 1 }),
  ]);
  if (stage === 'seated') {
    act(() => {
      sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'seat-secret' });
      sock.push({ type: 'staging', state: seatedRoom });
    });
    expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'seat-secret' });
  }

  act(() => button('Back')!.click());
  expect(sock.sent.at(-1)).toEqual({ type: 'staging_leave' });
  expect(sock.readyState).toBe(3);
  expect(rememberedSeat()).toBeNull();
  expect(useGame.getState().screen).toBe('title');
});

it('unmounting StagingScreen without pressing Back preserves the saved seat for reload/reconnect', () => {
  const room = makeRoom(false);
  const seatedRoom = makeRoom(true);
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
    sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'seat-secret' });
    sock.push({ type: 'staging', state: seatedRoom });
  });

  act(() => root.unmount());
  expect(sock.sent.some((m) => m.type === 'staging_leave')).toBe(false);
  expect(sock.readyState).toBe(3);
  expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'seat-secret' });
});

it.each(['seated', 'claiming'] as const)('phone GuestRoom Back while %s sends staging_leave before closing and clears the saved seat', (stage) => {
  const room = makeRoom(false);
  const seatedRoom = makeRoom(true);
  act(() => root.render(<GuestRoom />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });
  expect(sock.sent).toEqual([
    { type: 'staging_watch' },
    expect.objectContaining({ type: 'staging_take', seat: 1 }),
  ]);
  if (stage === 'seated') {
    act(() => {
      sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'seat-secret' });
      sock.push({ type: 'staging', state: seatedRoom });
    });
    expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'seat-secret' });
  }

  const backBtn = host.querySelector<HTMLButtonElement>('button[aria-label="Back"]')!;
  expect(backBtn).not.toBeNull();
  act(() => backBtn.click());
  expect(sock.sent.at(-1)).toEqual({ type: 'staging_leave' });
  expect(sock.readyState).toBe(3);
  expect(rememberedSeat()).toBeNull();
  expect(useGame.getState().screen).toBe('title');
});

it.each(['desktop', 'phone'] as const)('%s Back while disconnected preserves the saved seat so the player can rejoin', (surface) => {
  const room = makeRoom(false);
  const seatedRoom = makeRoom(true);
  act(() => root.render(surface === 'desktop' ? <StagingScreen /> : <GuestRoom />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
    sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'seat-secret' });
    sock.push({ type: 'staging', state: seatedRoom });
  });
  expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'seat-secret' });

  act(() => sock.drop());
  const backBtn = surface === 'desktop'
    ? button('Back')!
    : host.querySelector<HTMLButtonElement>('button[aria-label="Back"]')!;
  act(() => backBtn.click());
  expect(sock.sent.some((m) => m.type === 'staging_leave')).toBe(false);
  expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'seat-secret' });
  expect(useGame.getState().screen).toBe('title');
});
