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

it('guards double-clicking Take seat before the first reply so credentials are retained and Ready/Leave work', () => {
  const room = makeRoom(false);
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });

  const takeBtns = [...host.querySelectorAll<HTMLButtonElement>('button.take-seat')];
  expect(takeBtns.length).toBeGreaterThan(0);

  // Two rapid clicks before the first server reply (both synchronous and after re-render).
  act(() => {
    takeBtns[0].click();
    takeBtns[0].click();
  });
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => b.disabled)).toBe(true);
  act(() => {
    host.querySelector<HTMLButtonElement>('button.take-seat')?.click();
  });

  // Exactly one staging_take was sent.
  const takes = sock.sent.filter((m) => m.type === 'staging_take');
  expect(takes).toHaveLength(1);
  expect(takes[0]).toMatchObject({ type: 'staging_take', seat: 1 });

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
  act(() => sock.push({ type: 'staging_left', room_id: 'r1' }));
  expect(useGame.getState().stagingSeat).toBeNull();
  expect(rememberedSeat()).toBeNull();
});

it('clears the claiming guard when the server rejects a seat take so the guest can retry', () => {
  const room = makeRoom(false);
  act(() => root.render(<StagingScreen />));
  const sock = Socket.all[0];
  act(() => {
    sock.open();
    sock.push({ type: 'staging', state: room });
  });

  act(() => host.querySelector<HTMLButtonElement>('button.take-seat')!.click());
  expect([...host.querySelectorAll<HTMLButtonElement>('button.take-seat')].every((b) => b.disabled)).toBe(true);

  act(() => sock.push({ type: 'error', code: 'seat_occupied', message: 'Already taken' }));
  const takeBtns = [...host.querySelectorAll<HTMLButtonElement>('button.take-seat')];
  expect(takeBtns.every((b) => !b.disabled)).toBe(true);

  // Retry sends a second claim cleanly now that the first was rejected.
  act(() => takeBtns[1].click());
  expect(sock.sent.filter((m) => m.type === 'staging_take')).toHaveLength(2);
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

  // Claim seat 1 and confirm it with an occupied snapshot.
  act(() => host.querySelectorAll<HTMLButtonElement>('button.take-seat')[0].click());
  expect(host.querySelector('.lobby-dock-note')?.textContent).toBe('Taking your seat…');
  act(() => {
    sock.push({ type: 'staging_taken', room_id: 'r1', seat: 1, token: 'token-old' });
    sock.push({ type: 'staging', state: seatedSeat1 });
  });
  expect(rememberedSeat()).toMatchObject({ seat: 1, roomId: 'r1', token: 'token-old' });
  expect(button('Ready')!.disabled).toBe(false);

  // Deliver a snapshot of the same room with seat 1's occupant missing.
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
