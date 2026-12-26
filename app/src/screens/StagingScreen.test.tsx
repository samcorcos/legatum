// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { newLobby, setSlot } from '../lobby';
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
  let l = newLobby('Host', '7');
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
  // Ghost seat is treated as unseated: JoinCodeField appears, dock prompts to take a seat, and Take seat is usable once code is entered.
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
