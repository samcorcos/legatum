// The setup screen's state and actions (screens/LobbyScreen.tsx): the lobby draft, the host's staging room kept in sync with the
// relay, what blocks Start, Back (closing an open room first), and Start (asking before a saved game is replaced).
// No JSX.
import { useEffect, useMemo, useRef, useState } from 'react';
import { useGame } from './store';
import { getAccountSession } from './platform/accounts';
import { listAutosaves } from './platform/autosaveStore';
import { hostNextGameWithFeedback } from './net/hosting';
import { rememberedSeat, rememberSeat, type ServerStatus } from './remote';
import { buildSetup, newLobby, problems, rememberDifficulty, levelOf, setSlot, trimSeatName, type Lobby, type LobbyMode } from './lobby';
import { closeStaging, configFromLobby, everyoneReady, isValidStagingSnapshot, lobbyFromStaging, withOccupants, stagingEnabled, startStaging, settingsAcknowledged, withHumanFactions, StagingSettingsWriter, type StagingConfig, type StagingState } from './staging';
import { humanFactions, useAccess, type Access } from './access';
import { randomSeed } from './screens/lobby/randomSeed';

export { isValidStagingSnapshot };
import { rememberPlayerName, savedPlayerName } from './platform/online';

function forgetHostRoom(roomId: string | undefined) {
  const saved = rememberedSeat();
  if (roomId && saved?.seat === 0 && saved.roomId === roomId) rememberSeat(null);
}

function clearClosedStatusStaging(roomId: string | undefined) {
  if (!roomId) return;
  useGame.setState((s) => (
    s.net?.status.staging?.room_id === roomId
      ? { net: { ...s.net, status: { ...s.net.status, staging: null } } }
      : {}
  ));
}

/** An online host's first seat carries the player's saved name. */
function hostNamed(lobby: Lobby, mode: LobbyMode): Lobby {
  const name = mode === 'host' ? savedPlayerName() : null;
  return name ? setSlot(lobby, 0, { name }) : lobby;
}

/** The saved game a new game would replace: asked about before Start goes ahead. */
export interface Replacing { label: string; turn: number }

/** Internal host-room draft lifecycle: restoring, holding an unconfirmed live room, active editing, starting, or closing. */
export type LobbyDraftState =
  | { kind: 'restoring'; roomId: string }
  | { kind: 'holding'; roomId: string }
  /** `restored`: the room's settings as it holds them, some of which the lobby has no control for. */
  | { kind: 'editing'; lobby: Lobby; writeSettings: boolean; restoredRoomId?: string; restored?: StagingConfig }
  | { kind: 'starting'; lobby: Lobby; writeSettings: boolean; restoredRoomId?: string; restored?: StagingConfig }
  | { kind: 'closing'; lobby: Lobby | null; roomId: string | undefined };

/** Observable host-room phase derived from draft + live staging sync state. */
export type HostRoomPhase =
  | { kind: 'local' }
  | { kind: 'restoring'; roomId: string }
  | { kind: 'holding'; roomId: string }
  | { kind: 'opening' }
  | { kind: 'syncing' }
  | { kind: 'ready' }
  | { kind: 'starting' }
  | { kind: 'closing' };

export type RestoreResolution =
  | { kind: 'wait' }
  | { kind: 'hold'; roomId: string }
  | { kind: 'restored'; roomId: string; lobby: Lobby; config: StagingConfig }
  | { kind: 'reset'; reason: 'missing' | 'credential-lost' | 'invalid-snapshot' };

/**
 * Pure decision for host-room restoration so malformed, mismatched, or expired snapshots
 * never trap the UI on "Restoring the game room…" and never overwrite or shut down another live room.
 */
export function resolveRestoreSnapshot(input: {
  draftKind: 'restoring' | 'holding';
  restoringRoomId: string;
  rawStaging: StagingState | null;
  stagingSeat: number | null;
  stagingRoomId: string | null;
  status: Pick<ServerStatus, 'staging' | 'has_game'> | null | undefined;
  remembered: ReturnType<typeof rememberedSeat>;
}): RestoreResolution {
  const { draftKind, restoringRoomId, rawStaging, stagingSeat, stagingRoomId, status, remembered } = input;
  // A missed game handoff just succeeded via staging_started: let remote join proceed untouched.
  if (remembered?.gameId) return { kind: 'wait' };
  const liveRoomId = rawStaging && typeof rawStaging.room_id === 'string' && rawStaging.room_id.length > 0
    ? rawStaging.room_id
    : null;
  // A live snapshot for another room means a different room is active on this host.
  // Keep the host alive with settings writes disabled; recover it only from a confirmed private host snapshot.
  if (liveRoomId && liveRoomId !== restoringRoomId) {
    if (stagingSeat === 0 && stagingRoomId === liveRoomId && rawStaging?.seed !== undefined && isValidStagingSnapshot(rawStaging)) {
      try {
        return { kind: 'restored', roomId: liveRoomId, lobby: lobbyFromStaging(rawStaging, false), config: { ...rawStaging.config, seed: rawStaging.seed } };
      } catch {
        return { kind: 'hold', roomId: liveRoomId };
      }
    }
    return { kind: 'hold', roomId: liveRoomId };
  }
  if (stagingSeat === 0 && stagingRoomId === restoringRoomId && rawStaging?.room_id === restoringRoomId && rawStaging.seed !== undefined) {
    if (!isValidStagingSnapshot(rawStaging)) {
      return draftKind === 'holding'
        ? { kind: 'wait' }
        : { kind: 'reset', reason: 'invalid-snapshot' };
    }
    try {
      return { kind: 'restored', roomId: rawStaging.room_id, lobby: lobbyFromStaging(rawStaging, false), config: { ...rawStaging.config, seed: rawStaging.seed } };
    } catch {
      return draftKind === 'holding'
        ? { kind: 'wait' }
        : { kind: 'reset', reason: 'invalid-snapshot' };
    }
  }
  // If StagingClient already cleared/replaced our room credential (e.g. seat_lost, seat_expired, no_room, staging_closed):
  // - If a live room snapshot is present on the socket, hold with writes disabled instead of overwriting or closing it.
  // - If we entered holding from status.staging without a saved credential, wait until the room confirms or closes.
  // - Otherwise (restoring our own room with no live snapshot), reset to a fresh lobby.
  if (remembered?.roomId !== restoringRoomId) {
    if (liveRoomId) {
      return draftKind === 'holding' && liveRoomId === restoringRoomId
        ? { kind: 'wait' }
        : { kind: 'hold', roomId: liveRoomId };
    }
    if (draftKind === 'holding') {
      return status && !status.staging && !status.has_game
        ? { kind: 'reset', reason: 'missing' }
        : { kind: 'wait' };
    }
    return { kind: 'reset', reason: 'credential-lost' };
  }
  if (!rawStaging && status && !status.staging && !status.has_game) {
    return { kind: 'reset', reason: 'missing' };
  }
  return { kind: 'wait' };
}

/**
 * On Back, close failures for a stale/unconfirmed room (or a server response confirming the room
 * is already gone) must forget the saved host credential so the host is not trapped restoring it.
 * Transient errors on a confirmed live room keep the credential so the host can re-enter it.
 */
export function shouldForgetHostRoomOnCloseError(error: unknown, hadLiveRoom: boolean): boolean {
  if (!hadLiveRoom) return true;
  const status = typeof error === 'object' && error !== null && 'status' in error
    ? (error as { status?: unknown }).status
    : undefined;
  if (status === 404 || status === 410) return true;
  const code = typeof error === 'object' && error !== null && 'code' in error
    ? (error as { code?: unknown }).code
    : undefined;
  if (code === 'no_room') return true;
  const msg = error instanceof Error ? error.message : String(error ?? '');
  return /\b404\b|no[_ ]room|no game room|not found|already closed/i.test(msg);
}

export function useLobbyFlow() {
  const mode = useGame((s) => s.setupMode);
  const status = useGame((s) => s.net?.status);
  const rawStaging = useGame((s) => s.staging);
  const stagingSeat = useGame((s) => s.stagingSeat);
  const stagingRoomId = useGame((s) => s.stagingRoomId);
  const stagingConnected = useGame((s) => s.stagingConnected);
  const startGame = useGame((s) => s.startGame);
  const hostNewGame = useGame((s) => s.hostNewGame);
  const goto = useGame((s) => s.goto);
  const set = useGame((s) => s.set);
  const busy = useGame((s) => s.busy);
  const error = useGame((s) => s.error);
  const access = useAccess();
  const [replacing, setReplacing] = useState<Replacing | null>(null);
  const checking = useRef(false);
  const [draft, setDraft] = useState<LobbyDraftState>(() => {
    const saved = rememberedSeat();
    if (mode === 'host' && status?.is_local) {
      if (saved?.seat === 0 && saved.token && saved.roomId) {
        return { kind: 'restoring', roomId: saved.roomId };
      }
      // Guard initial writes when a live room is already present without a confirmed matching seat
      // (for example, when boot() opened staging before mount and room B replaced a stale credential).
      const existingRoomId = rawStaging?.room_id || status.staging?.room_id;
      if (existingRoomId) {
        return { kind: 'holding', roomId: existingRoomId };
      }
    }
    return { kind: 'editing', lobby: hostNamed(newLobby(mode, randomSeed()), mode), writeSettings: true };
  });
  const restoringRoomId = draft.kind === 'restoring' || draft.kind === 'holding'
    ? draft.roomId
    : draft.kind === 'editing' || draft.kind === 'starting'
      ? draft.restoredRoomId
      : undefined;
  const room = mode === 'host' && (draft.kind === 'restoring' || draft.kind === 'holding' || draft.kind === 'closing' || !!restoringRoomId || stagingEnabled(status));
  const lobby = draft.kind === 'restoring' || draft.kind === 'holding' ? null : draft.lobby;
  // Signing in or out changes which factions the room opens to guests, so a restored room is saved again
  // with that list alone changed.
  // Until the host edits it, a restored room keeps its own settings, even those the lobby has no control for.
  const restored = (draft.kind === 'editing' || draft.kind === 'starting') && !draft.writeSettings ? draft.restored : undefined;
  const accessMoved = draft.kind === 'editing' && !!restored && isValidStagingSnapshot(rawStaging) && rawStaging.room_id === restoringRoomId &&
    (rawStaging.config.human_factions ?? []).join() !== (humanFactions(access) ?? []).join();
  const writeSettings = draft.kind === 'editing' || draft.kind === 'starting' ? draft.writeSettings || accessMoved : false;

  // A sign-in can change in another tab while Start is checking for a saved game.
  const feedbackSession = useRef<ReturnType<typeof getAccountSession>>(null);
  const optedIn = (l: Lobby) => !!l.liveFeedback && !!feedbackSession.current && feedbackSession.current === getAccountSession();
  const setLobby = (next: Lobby) => {
    if (draft.kind !== 'editing') return;
    if (!next.liveFeedback) feedbackSession.current = null;
    else if (!draft.lobby.liveFeedback) feedbackSession.current = getAccountSession();
    // The host's own name is the one offered next time.
    if (mode === 'host' && next.slots[0]?.name !== draft.lobby.slots[0]?.name) rememberPlayerName(next.slots[0]?.name ?? '');
    const changedLevel = levelOf(next) !== levelOf(draft.lobby);
    if (!rememberDifficulty(next) && changedLevel) set({ error: 'AI level could not be saved on this device. It will reset when you leave this lobby.' });
    setDraft({
      kind: 'editing',
      lobby: next,
      writeSettings: draft.writeSettings || JSON.stringify(configFromLobby(next)) !== JSON.stringify(configFromLobby(draft.lobby)),
      restoredRoomId: draft.restoredRoomId,
      restored: draft.restored,
    });
  };
  const { staging, synced, stop } = useStagingHost(room, lobby, access, writeSettings, restored);
  const reclaimedRoom = useRef<string | null>(null);
  useEffect(() => {
    if (draft.kind !== 'restoring' && draft.kind !== 'holding') return;
    const resolution = resolveRestoreSnapshot({
      draftKind: draft.kind,
      restoringRoomId: draft.roomId,
      rawStaging,
      stagingSeat,
      stagingRoomId,
      status,
      remembered: rememberedSeat(),
    });
    if (resolution.kind === 'restored') {
      if (resolution.roomId !== draft.roomId) forgetHostRoom(draft.roomId);
      // Wait for the host-only snapshot. Posting public settings or new defaults would
      // replace the seed; copying guests' choices into config would reset their Ready flags.
      setDraft({ kind: 'editing', lobby: resolution.lobby, writeSettings: false, restoredRoomId: resolution.roomId, restored: resolution.config });
    } else if (resolution.kind === 'hold') {
      // Protect any active live room: discard the stale credential and hold with writes disabled
      // without calling goto('title') (which would stop this tab's live BrowserHost and drop guests).
      forgetHostRoom(draft.roomId);
      setDraft({ kind: 'holding', roomId: resolution.roomId });
    } else if (resolution.kind === 'reset') {
      forgetHostRoom(draft.roomId);
      clearClosedStatusStaging(draft.roomId);
      // Discard the client's in-memory credential too, before claiming a new host seat.
      useGame.getState().exitStaging();
      if (stagingEnabled(status)) useGame.getState().enterStaging(true);
      setDraft({ kind: 'editing', lobby: hostNamed(newLobby(mode, randomSeed()), mode), writeSettings: true });
      set({ error: null });
    }
  }, [draft, mode, rawStaging, stagingSeat, stagingRoomId, status, error, set]);
  useEffect(() => {
    // A local host holding a live room without a seat claim in flight (absent credential or
    // cleared after mismatch/reconnect) sends one explicit seat-0 reclaim without writing settings.
    if (!stagingConnected || draft.kind !== 'holding') {
      reclaimedRoom.current = null;
      return;
    }
    if (!rawStaging || rawStaging.room_id !== draft.roomId) return;
    if (stagingSeat === 0) {
      reclaimedRoom.current = rawStaging.room_id;
      return;
    }
    if (
      stagingSeat !== null ||
      rawStaging.seed === undefined ||
      !isValidStagingSnapshot(rawStaging) ||
      reclaimedRoom.current === rawStaging.room_id
    ) return;
    reclaimedRoom.current = rawStaging.room_id;
    const hostName = trimSeatName(rawStaging.config.seats[0]?.name ?? '')
      ? rawStaging.config.seats[0].name
      : rawStaging.occupants[0]?.name || savedPlayerName() || 'Player 1';
    useGame.getState().takeStagingSeat(0, hostName);
  }, [draft, rawStaging, stagingConnected, stagingSeat]);

  const back = async () => {
    // Read the live state so repeated clicks cannot queue another room deletion.
    if (draft.kind === 'closing' || useGame.getState().busy) return;
    if (room) {
      const liveStaging = useGame.getState().staging;
      const closingRoomId = liveStaging?.room_id ?? restoringRoomId ?? rememberedSeat()?.roomId;
      const hadLiveRoom = draft.kind !== 'restoring' && !!closingRoomId && liveStaging?.room_id === closingRoomId;
      setDraft({ kind: 'closing', lobby, roomId: closingRoomId });
      set({ busy: 'Closing the game room…', error: null });
      useGame.getState().exitStaging();
      // Drain settings and close before showing Host Game again: a delayed DELETE would
      // otherwise close the next room.
      try {
        await stop();
        await closeStaging();
        forgetHostRoom(closingRoomId);
        clearClosedStatusStaging(closingRoomId);
      } catch (e) {
        if (shouldForgetHostRoomOnCloseError(e, hadLiveRoom)) {
          forgetHostRoom(closingRoomId);
          clearClosedStatusStaging(closingRoomId);
        }
      }
      set({ busy: null });
    }
    goto('title');
  };

  const phase: HostRoomPhase = !room
    ? { kind: 'local' }
    : draft.kind === 'restoring' ? { kind: 'restoring', roomId: draft.roomId }
    : draft.kind === 'holding' ? { kind: 'holding', roomId: draft.roomId }
    : draft.kind === 'closing' ? { kind: 'closing' }
    : draft.kind === 'starting' ? { kind: 'starting' }
    : !staging ? { kind: 'opening' }
    : !synced ? { kind: 'syncing' }
    : { kind: 'ready' };

  // What everyone sees: network players' own names and factions in their seats.
  const shown = lobby && staging ? withOccupants(lobby, staging) : lobby;
  const blockers = lobby ? problems(lobby, access) : [];
  if (phase.kind === 'opening') blockers.push('Opening the game room…');
  else if (phase.kind === 'syncing') blockers.push('Saving the latest settings…');
  else if (phase.kind === 'ready' && staging && !everyoneReady(staging)) blockers.push('Waiting for every online seat to be taken and Ready.');

  const buildOrReport = (l: Lobby) => {
    try {
      return buildSetup(l);
    } catch (e) {
      console.error('Failed to build game setup:', e);
      set({ busy: null, error: 'The game could not start. Try again.' });
      return null;
    }
  };
  const begin = (l: Lobby) => {
    // The player may have signed out in another tab since pressing Start; the lobby says what needs the account.
    if (problems(l).length) return;
    const setup = buildOrReport(l);
    if (setup) void startGame(setup, { liveFeedback: optedIn(l) });
  };
  const start = () => {
    if (draft.kind !== 'editing' || blockers.length || busy) return;
    const current = draft.lobby;
    if (mode === 'host') hostNextGameWithFeedback(optedIn(current));
    if (room) {
      setDraft({ kind: 'starting', lobby: current, writeSettings: draft.writeSettings, restoredRoomId: draft.restoredRoomId, restored: draft.restored });
      set({ busy: 'Starting…', error: null });
      startStaging().catch((e) => {
        setDraft((d) => (d.kind === 'starting' ? { kind: 'editing', lobby: d.lobby, writeSettings: d.writeSettings, restoredRoomId: d.restoredRoomId, restored: d.restored } : d));
        set({ busy: null, error: `Could not start: ${e instanceof Error ? e.message : String(e)}` });
      });
      return;
    }
    if (mode === 'host') {
      const setup = buildOrReport(current);
      if (setup) void hostNewGame(setup);
      return;
    }
    // Observer games do not overwrite the player's human autosave, so start immediately.
    if (current.observer) {
      const setup = buildOrReport(current);
      if (setup) void startGame(setup, { liveFeedback: false });
      return;
    }
    // A saved game is only replaced after asking; the new game's first save is what replaces it.
    if (checking.current) return;
    checking.current = true;
    void listAutosaves().then(([newest]) => {
      checking.current = false;
      if (newest) setReplacing({ label: newest.faction || newest.label, turn: newest.turn });
      else begin(current);
    }, (e) => {
      checking.current = false;
      console.error('Failed to check saved games:', e);
      set({ busy: null, error: 'Could not check your saved game. Try again.' });
    });
  };
  /** The player agreed to replace the saved game. */
  const confirmReplace = () => { setReplacing(null); if (lobby) begin(lobby); };
  const cancelReplace = () => setReplacing(null);

  return { mode, phase, lobby, setLobby, shown, staging, room, blockers, busy, error, back, start, replacing, confirmReplace, cancelReplace };
}

/** Host side of the staging room: open it, keep its settings in sync, and sit in the host seat. */
function useStagingHost(room: boolean, lobby: Lobby | null, access: Access, writeSettings: boolean, restored?: StagingConfig) {
  const staging = useGame((s) => s.staging);
  const mySeat = useGame((s) => s.stagingSeat);
  const config = useMemo(() => !lobby ? null : restored ? withHumanFactions(restored, access) : configFromLobby(lobby, access), [lobby, access, restored]);
  const [acknowledged, setAcknowledged] = useState<StagingConfig | null>(null);
  const writer = useRef<StagingSettingsWriter | null>(null);
  useEffect(() => {
    if (!room) return;
    useGame.getState().enterStaging(true);
    writer.current = new StagingSettingsWriter((saved) => {
      const me = saved.seats[0];
      const g = useGame.getState();
      if (me) {
        if (g.stagingSeat !== 0) g.takeStagingSeat(0, me.name);
        g.updateStagingSeat({ name: me.name, faction: me.faction });
      }
      setAcknowledged(saved);
      g.set({ error: null });
    }, (e) => useGame.getState().set({ error: `Could not open the game room: ${e instanceof Error ? e.message : String(e)}` }));
    return () => { void writer.current?.stop(); };
  }, [room]);
  useEffect(() => {
    if (!room || !config) return;
    // A private snapshot is already saved. Only new rooms and host edits need a POST.
    if (writeSettings) writer.current?.update(config);
    else {
      // A reload can land after the settings POST but before the host's seat update.
      // Reconcile only our reservation; reposting config would reset guests' readiness.
      const live = useGame.getState().staging;
      const host = isValidStagingSnapshot(live) ? live.occupants[0] : undefined;
      const me = config.seats[0];
      if (host && me && (host.name !== (trimSeatName(me.name) || 'Player') || host.faction !== me.faction)) {
        useGame.getState().updateStagingSeat({ name: me.name, faction: me.faction });
      }
      setAcknowledged(config);
    }
  }, [room, config, writeSettings]);
  const validStaging = room && mySeat === 0 && isValidStagingSnapshot(staging) ? staging : null;
  return {
    staging: validStaging,
    synced: !!config && !!validStaging && settingsAcknowledged(config, acknowledged, validStaging),
    stop: () => writer.current?.stop() ?? Promise.resolve(),
  };
}
