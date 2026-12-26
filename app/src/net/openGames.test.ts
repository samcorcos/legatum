// @vitest-environment happy-dom
import { act, fireEvent, render, renderHook, waitFor } from '@testing-library/react';
import { createElement } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { LOBBY_POLL_MS, type RoomInfo } from '../platform/relayLobby';
import { setServerBase } from '../remote';
import { useGame } from '../store';

const fetchLobbyMock = vi.fn<(relay: string) => Promise<RoomInfo[]>>();

vi.mock('../platform/relayLobby', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../platform/relayLobby')>();
  return {
    ...actual,
    fetchLobby: (relay: string) => fetchLobbyMock(relay),
  };
});

vi.mock('../ui/useSiteBuilds', () => ({ useSiteBuilds: () => null }));

import { OpenGamesList } from '../ui/OpenGamesList';
import { useOpenGames } from './openGames';

const makeRoom = (room: string, overrides: Partial<RoomInfo> = {}): RoomInfo => ({
  room,
  name: 'Amber Bridge 01',
  build: 'test',
  rules_version: 1,
  protocol: 1,
  players: 2,
  humans: 1,
  open_seats: 1,
  phase: 'staging',
  turn: 0,
  updated_ms: 1000,
  locked: false,
  ...overrides,
});

describe('useOpenGames hardening', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    fetchLobbyMock.mockReset();
    useGame.setState({
      ...useGame.getInitialState(),
      online: { relay: 'https://relay.test', build: 'test', rules_version: 1, protocol: 1 },
    }, true);
  });

  afterEach(() => {
    vi.useRealTimers();
    setServerBase('');
    localStorage.removeItem('legatum.online.kept-seat');
    useGame.setState(useGame.getInitialState(), true);
  });

  it('ignores stale out-of-order lobby poll responses so older polls cannot overwrite newer rooms', async () => {
    const resolvers: Array<{ resolve: (rooms: RoomInfo[]) => void; reject: (err: Error) => void }> = [];
    fetchLobbyMock.mockImplementation(() => new Promise((resolve, reject) => {
      resolvers.push({ resolve, reject });
    }));

    const { result, unmount } = renderHook(() => useOpenGames());
    expect(resolvers).toHaveLength(1);

    // Trigger a second poll before the first one finishes.
    await act(async () => {
      vi.advanceTimersByTime(LOBBY_POLL_MS);
    });
    expect(resolvers).toHaveLength(2);

    // Second (newer) poll succeeds first with fresh room list.
    await act(async () => {
      resolvers[1].resolve([makeRoom('fresh-room')]);
      await Promise.resolve();
    });
    expect(result.current.load).toEqual({ kind: 'ready', rooms: [makeRoom('fresh-room')] });

    // First (stale) poll now fails — must NOT overwrite the newer ready state.
    await act(async () => {
      resolvers[0].reject(new Error('timeout'));
      await Promise.resolve();
    });
    expect(result.current.load).toEqual({ kind: 'ready', rooms: [makeRoom('fresh-room')] });
    unmount();
  });

  it('reaches ready when repeated lobby responses take 3,500 ms (longer than the 3,000 ms poll interval)', async () => {
    let seq = 0;
    fetchLobbyMock.mockImplementation(() => new Promise((resolve) => {
      const n = ++seq;
      setTimeout(() => resolve([makeRoom(`slow-room-${n}`)]), 3500);
    }));

    const { result, unmount } = renderHook(() => useOpenGames());
    expect(result.current.load).toEqual({ kind: 'loading' });

    // Poll 2 fires at 3,000 ms, then poll 1 completes at 3,500 ms and must move out of loading.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3500);
    });
    expect(result.current.load).toEqual({ kind: 'ready', rooms: [makeRoom('slow-room-1')] });

    // Subsequent slow completions continue advancing cleanly without getting stuck.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(7000);
    });
    expect(result.current.load).toEqual({ kind: 'ready', rooms: [makeRoom('slow-room-3')] });
    unmount();
  });

  it('reaches failed when repeated lobby requests time out at 4,000 ms (longer than the 3,000 ms poll interval)', async () => {
    fetchLobbyMock.mockImplementation(() => new Promise((_resolve, reject) => {
      setTimeout(() => reject(new Error('timeout')), 4000);
    }));

    const { result, unmount } = renderHook(() => useOpenGames());
    expect(result.current.load).toEqual({ kind: 'loading' });

    // Poll 2 fires at 3,000 ms, then poll 1 times out at 4,000 ms and must show failed.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(4000);
    });
    expect(result.current.load).toEqual({ kind: 'failed' });

    await act(async () => {
      await vi.advanceTimersByTimeAsync(6500);
    });
    expect(result.current.load).toEqual({ kind: 'failed' });
    unmount();
  });

  it('prevents concurrent double-click join() races and resets joining if joinOnline throws', async () => {
    vi.useRealTimers();
    fetchLobbyMock.mockResolvedValue([makeRoom('room-a')]);

    let rejectJoin!: (err: Error) => void;
    const joinOnline = vi.fn(
      () => new Promise<string | null>((_resolve, reject) => { rejectJoin = reject; }),
    );
    useGame.setState({ joinOnline });

    const { result, unmount } = renderHook(() => useOpenGames());
    await waitFor(() => expect(result.current.load.kind).toBe('ready'));

    const room = makeRoom('room-a');
    let firstJoin!: Promise<void>;
    let secondJoin!: Promise<void>;
    act(() => {
      // Rapid double-click in the same tick before React commits `joining` state.
      firstJoin = result.current.join(room);
      secondJoin = result.current.join(room);
    });
    expect(joinOnline).toHaveBeenCalledTimes(1);

    // Rejecting joinOnline must clear `joining` instead of leaving the UI permanently stuck.
    await act(async () => {
      rejectJoin(new Error('network boom'));
      await Promise.allSettled([firstJoin, secondJoin]);
    });
    expect(result.current.joining).toBeNull();
    unmount();
  });

  it('does not join a seat or update state if unmounted while joinOnline is in flight', async () => {
    vi.useRealTimers();
    fetchLobbyMock.mockResolvedValue([makeRoom('room-live', { phase: 'playing' })]);
    localStorage.setItem(
      'legatum.online.kept-seat',
      JSON.stringify({ seat: 1, name: 'Bo', token: 'tok-1', room: 'https://relay.test/rooms/room-live' }),
    );

    let resolveJoin!: (problem: string | null) => void;
    const joinOnline = vi.fn(() => new Promise<string | null>((resolve) => { resolveJoin = resolve; }));
    const joinSeat = vi.fn();
    useGame.setState({ screen: 'join', joinOnline, joinSeat });

    const { result, unmount } = renderHook(() => useOpenGames());
    await waitFor(() => expect(result.current.load.kind).toBe('ready'));

    const p = result.current.join(makeRoom('room-live', { phase: 'playing' }));
    unmount();

    await act(async () => {
      resolveJoin(null);
      await p;
    });
    expect(joinSeat).not.toHaveBeenCalled();
  });

  it('restores the kept seat on Rejoin even when joinOnline switches screen and unmounts OpenGamesList', async () => {
    vi.useRealTimers();
    fetchLobbyMock.mockResolvedValue([makeRoom('room-live', { phase: 'playing', open_seats: 0 })]);
    localStorage.setItem(
      'legatum.online.kept-seat',
      JSON.stringify({ seat: 1, name: 'Bo', token: 'tok-1', room: 'https://relay.test/rooms/room-live' }),
    );

    const joinSeat = vi.fn();
    const joinOnline = vi.fn(async (relay: string, room: string) => {
      setServerBase(`${relay}/rooms/${room}`);
      // Mirror real store.ts: transitioning to screen='join' unmounts OpenGamesList before resolving.
      useGame.setState({ screen: 'join' });
      return null;
    });
    useGame.setState({ screen: 'title', joinOnline, joinSeat });

    function ScreenSwitch() {
      const screen = useGame((s) => s.screen);
      return screen === 'join'
        ? createElement('div', { 'data-testid': 'join-screen' }, 'Join screen')
        : createElement(OpenGamesList);
    }

    const view = render(createElement(ScreenSwitch));
    const rejoinBtn = await view.findByRole('button', { name: /Rejoin/i });
    await act(async () => {
      fireEvent.click(rejoinBtn);
    });

    await waitFor(() => expect(view.getByTestId('join-screen')).toBeTruthy());
    expect(joinOnline).toHaveBeenCalledTimes(1);
    expect(joinSeat).toHaveBeenCalledTimes(1);
    expect(joinSeat).toHaveBeenCalledWith(1, 'Bo');
    view.unmount();
  });

  it('does not restore the kept seat if the user navigates away before joinOnline finishes', async () => {
    vi.useRealTimers();
    fetchLobbyMock.mockResolvedValue([makeRoom('room-live', { phase: 'playing', open_seats: 0 })]);
    localStorage.setItem(
      'legatum.online.kept-seat',
      JSON.stringify({ seat: 1, name: 'Bo', token: 'tok-1', room: 'https://relay.test/rooms/room-live' }),
    );

    let resolveJoin!: (problem: string | null) => void;
    const joinSeat = vi.fn();
    const joinOnline = vi.fn(() => new Promise<string | null>((resolve) => { resolveJoin = resolve; }));
    useGame.setState({ screen: 'title', joinOnline, joinSeat });

    function ScreenSwitch() {
      const screen = useGame((s) => s.screen);
      return screen === 'title' ? createElement(OpenGamesList) : createElement('div', null, screen);
    }

    const view = render(createElement(ScreenSwitch));
    const rejoinBtn = await view.findByRole('button', { name: /Rejoin/i });
    fireEvent.click(rejoinBtn);

    // User leaves the lobby for another screen while joinOnline is still in flight.
    await act(async () => {
      useGame.setState({ screen: 'setup' });
    });

    // Even if the in-flight joinOnline subsequently sets screen='join' and resolves, seat is not restored.
    await act(async () => {
      useGame.setState({ screen: 'join' });
      resolveJoin(null);
      await Promise.resolve();
    });
    expect(joinSeat).not.toHaveBeenCalled();
    view.unmount();
  });
});
