// @vitest-environment happy-dom
import { act, renderHook, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { RoomInfo } from '../platform/relayLobby';
import { useGame } from '../store';

const fetchLobbyMock = vi.fn<(relay: string) => Promise<RoomInfo[]>>();

vi.mock('../platform/relayLobby', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../platform/relayLobby')>();
  return {
    ...actual,
    LOBBY_POLL_MS: 50,
    fetchLobby: (relay: string) => fetchLobbyMock(relay),
  };
});

vi.mock('../ui/useSiteBuilds', () => ({ useSiteBuilds: () => null }));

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
      vi.advanceTimersByTime(50);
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
    localStorage.removeItem('legatum.online.kept-seat');
  });
});
