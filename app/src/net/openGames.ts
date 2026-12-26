// The games other players are hosting (GET <relay>/lobby), refreshed while a list is on screen, and joining one.
// Shared by the desktop list (ui/OpenGamesList.tsx) and the phone's Multiplayer page (mobile/pregame/). No JSX.
import { useCallback, useEffect, useRef, useState } from 'react';
import { useGame } from '../store';
import { LOBBY_POLL_MS, fetchLobby, roomBase, versionProblem, type RoomInfo } from '../platform/relayLobby';
import { buildForRoom, buildUrl, navigate } from '../platform/versions';
import { useSiteBuilds } from '../ui/useSiteBuilds';
import { keptSeat, rememberSeat, serverBase } from '../remote';

export type OpenGamesLoad = { kind: 'loading' } | { kind: 'ready'; rooms: RoomInfo[] } | { kind: 'failed' };

/** How one listed game stands for this player: whether Join works, and the one line that says why not. */
export interface OpenGameRow {
  room: RoomInfo;
  /** A game on another version the site still serves: Join opens that version. */
  elsewhere: boolean;
  /** Why this build cannot join it (a version this site no longer serves). */
  mismatch: string | null;
  /** This device held a seat in it (before a restart): it can be taken back even when the game shows as full. */
  yours: boolean;
  full: boolean;
  /** The line to show on the row: why it can't be joined, a failed join, or that it opens another version. */
  note: string | null;
  /** The note is information (another version), not a problem. */
  noteIsInfo: boolean;
  canJoin: boolean;
  /** The button's word. */
  verb: 'Join' | 'Rejoin';
}

export function useOpenGames() {
  const online = useGame((s) => s.online);
  const joinOnline = useGame((s) => s.joinOnline);
  const [load, setLoad] = useState<OpenGamesLoad>({ kind: 'loading' });
  const [joining, setJoining] = useState<string | null>(null);
  const [joinError, setJoinError] = useState<{ room: string; text: string } | null>(null);
  const relay = online?.relay ?? null;
  const builds = useSiteBuilds();
  const mountedRef = useRef(true);
  const joiningRef = useRef<string | null>(null);
  const abandonedRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (joiningRef.current && useGame.getState().screen !== 'join') {
        abandonedRef.current = true;
      }
    };
  }, []);

  useEffect(() => {
    if (!relay) return;
    let live = true;
    let reqId = 0;
    let appliedReqId = 0;
    setLoad({ kind: 'loading' });
    const refresh = () => {
      const id = ++reqId;
      return fetchLobby(relay).then(
        (rooms) => {
          if (!live || id < appliedReqId) return;
          appliedReqId = id;
          setLoad({ kind: 'ready', rooms });
        },
        () => {
          if (!live || id < appliedReqId) return;
          appliedReqId = id;
          setLoad({ kind: 'failed' });
        },
      );
    };
    void refresh();
    const timer = setInterval(refresh, LOBBY_POLL_MS);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [relay]);

  const rowFor = (room: RoomInfo): OpenGameRow => {
    const other = online && versionProblem(room, online) ? buildForRoom(builds, room) : null;
    const mismatch = other || !online ? null : versionProblem(room, online);
    const yours = !!relay && !!keptSeat(roomBase(relay, room.room));
    const full = room.open_seats <= 0 && !yours;
    const failed = joinError?.room === room.room ? joinError.text : null;
    const note = mismatch ?? failed ?? (other ? 'This game is on another version. Joining opens that version.' : null);
    return {
      room, elsewhere: !!other, mismatch, yours, full, note, noteIsInfo: !!other && !mismatch && !failed,
      canJoin: !!relay && !!online && !mismatch && !full,
      verb: yours && room.phase === 'playing' ? 'Rejoin' : 'Join',
    };
  };

  const join = useCallback(
    async (room: RoomInfo) => {
      if (!relay || joiningRef.current) return;
      // A game on another version the site still serves is joined there.
      const other = online && versionProblem(room, online) ? buildForRoom(builds, room) : null;
      if (other) { navigate(buildUrl(other.id, { join: room.room })); return; }
      const targetBase = roomBase(relay, room.room);
      const startedOnJoin = useGame.getState().screen === 'join';
      abandonedRef.current = false;
      joiningRef.current = room.room;
      setJoining(room.room);
      setJoinError(null);
      let problem: string | null;
      try {
        problem = await joinOnline(relay, room.room, room.locked);
      } finally {
        joiningRef.current = null;
        if (mountedRef.current) setJoining(null);
      }
      if (problem) {
        if (mountedRef.current) setJoinError({ room: room.room, text: problem });
        return;
      }
      // When joinOnline itself transitioned the app onto the join screen, OpenGamesList unmounts
      // before this promise resolves; still restore the kept seat unless the request was abandoned
      // before reaching the join screen or another room took over.
      if (!mountedRef.current && (abandonedRef.current || startedOnJoin)) return;
      // This device's own seat in a game under way: take it straight back, as a reload does.
      const kept = room.phase === 'playing' ? keptSeat(targetBase) : null;
      const g = useGame.getState();
      const activeBase = serverBase();
      if (kept && g.screen === 'join' && (!activeBase || activeBase === targetBase)) {
        rememberSeat({ seat: kept.seat, name: kept.name, gameId: null, token: kept.token, room: kept.room });
        g.joinSeat(kept.seat, kept.name);
      }
    },
    [relay, joinOnline, online, builds],
  );

  return { online, relay, load, rowFor, join, joining };
}
