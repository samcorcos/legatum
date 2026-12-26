// The setup screen's state and actions, shared by the desktop lobby (screens/LobbyScreen.tsx) and the phone's
// Single Player setup and game room (mobile/pregame/): the lobby draft, the host's staging room kept in sync with the
// relay, what blocks Start, Back (closing an open room first), and Start (asking before a saved game is replaced).
// No JSX: each side draws it in its own way.
import { useEffect, useMemo, useRef, useState } from 'react';
import { useGame } from './store';
import { listAutosaves } from './platform/autosaveStore';
import { rememberedSeat, rememberSeat, type ServerStatus } from './remote';
import { buildSetup, newLobby, problems, rememberDifficulty, levelOf, setSlot, type Lobby, type LobbyMode } from './lobby';
import { closeStaging, configFromLobby, everyoneReady, lobbyFromStaging, withOccupants, stagingEnabled, startStaging, settingsAcknowledged, StagingSettingsWriter, type StagingConfig, type StagingState } from './staging';
import { randomSeed } from './screens/lobby/randomSeed';

export { randomSeed };
import { rememberPlayerName, savedPlayerName } from './platform/online';

function forgetHostRoom(roomId: string | undefined) {
  const saved = rememberedSeat();
  if (roomId && saved?.seat === 0 && saved.roomId === roomId) rememberSeat(null);
}

/** An online host's first seat carries the player's saved name. */
function hostNamed(lobby: Lobby, mode: LobbyMode): Lobby {
  const name = mode === 'host' ? savedPlayerName() : null;
  return name ? setSlot(lobby, 0, { name }) : lobby;
}

/** The saved game a new game would replace: asked about before Start goes ahead. */
export interface Replacing { label: string; turn: number }

/** Internal host-room draft lifecycle: restoring, active editing, starting, or closing. */
export type LobbyDraftState =
  | { kind: 'restoring'; roomId: string }
  | { kind: 'editing'; lobby: Lobby; writeSettings: boolean; restoredRoomId?: string }
  | { kind: 'starting'; lobby: Lobby; writeSettings: boolean; restoredRoomId?: string }
  | { kind: 'closing'; lobby: Lobby | null; roomId: string | undefined };

/** Observable host-room phase derived from draft + live staging sync state. */
export type HostRoomPhase =
  | { kind: 'local' }
  | { kind: 'restoring'; roomId: string }
  | { kind: 'opening' }
  | { kind: 'syncing' }
  | { kind: 'ready' }
  | { kind: 'starting' }
  | { kind: 'closing' };

export type RestoreResolution =
  | { kind: 'wait' }
  | { kind: 'restored'; lobby: Lobby }
  | { kind: 'reset'; reason: 'missing' | 'room-mismatch' | 'credential-lost' | 'invalid-snapshot' };

/**
 * Pure decision for host-room restoration so malformed, mismatched, or expired snapshots
 * never trap the UI on "Restoring the game room…".
 */
export function resolveRestoreSnapshot(input: {
  restoringRoomId: string;
  rawStaging: StagingState | null;
  stagingSeat: number | null;
  status: Pick<ServerStatus, 'staging' | 'has_game'> | null | undefined;
  remembered: ReturnType<typeof rememberedSeat>;
}): RestoreResolution {
  const { restoringRoomId, rawStaging, stagingSeat, status, remembered } = input;
  // A missed game handoff just succeeded via staging_started: let remote join proceed untouched.
  if (remembered?.gameId) return { kind: 'wait' };
  // A live snapshot for another room confirms the saved room no longer exists.
  if (rawStaging && rawStaging.room_id !== restoringRoomId) {
    return { kind: 'reset', reason: 'room-mismatch' };
  }
  if (stagingSeat === 0 && rawStaging?.room_id === restoringRoomId && rawStaging.seed !== undefined) {
    const seats = rawStaging.config?.seats;
    if (!Array.isArray(seats) || seats.length < 2 || seats[0]?.kind !== 'host') {
      return { kind: 'reset', reason: 'invalid-snapshot' };
    }
    try {
      return { kind: 'restored', lobby: lobbyFromStaging(rawStaging, false) };
    } catch {
      return { kind: 'reset', reason: 'invalid-snapshot' };
    }
  }
  // If StagingClient already cleared/replaced our room credential (e.g. seat_lost, seat_expired, no_room, staging_closed),
  // stop waiting even if the older HTTP status snapshot still had a staging object.
  if (remembered?.roomId !== restoringRoomId) {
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
  const msg = error instanceof Error ? error.message : String(error ?? '');
  return /\b404\b|no[_ ]room|no game room|not found|already closed/i.test(msg);
}

export function useLobbyFlow() {
  const mode = useGame((s) => s.setupMode);
  const status = useGame((s) => s.net?.status);
  const rawStaging = useGame((s) => s.staging);
  const stagingSeat = useGame((s) => s.stagingSeat);
  const startGame = useGame((s) => s.startGame);
  const hostNewGame = useGame((s) => s.hostNewGame);
  const goto = useGame((s) => s.goto);
  const set = useGame((s) => s.set);
  const busy = useGame((s) => s.busy);
  const error = useGame((s) => s.error);
  const [replacing, setReplacing] = useState<Replacing | null>(null);
  const checking = useRef(false);
  const [draft, setDraft] = useState<LobbyDraftState>(() => {
    const saved = rememberedSeat();
    const restoringRoomId = mode === 'host' && status?.is_local && saved?.seat === 0 && saved.token ? saved.roomId : undefined;
    return restoringRoomId
      ? { kind: 'restoring', roomId: restoringRoomId }
      : { kind: 'editing', lobby: hostNamed(newLobby(mode, randomSeed()), mode), writeSettings: true };
  });
  const restoringRoomId = draft.kind === 'restoring' ? draft.roomId : draft.kind === 'editing' || draft.kind === 'starting' ? draft.restoredRoomId : undefined;
  const room = mode === 'host' && (draft.kind === 'restoring' || draft.kind === 'closing' || !!restoringRoomId || stagingEnabled(status));
  const lobby = draft.kind === 'restoring' ? null : draft.lobby;
  const writeSettings = draft.kind === 'editing' || draft.kind === 'starting' ? draft.writeSettings : false;

  const setLobby = (next: Lobby) => {
    if (draft.kind !== 'editing') return;
    // The host's own name is the one offered next time.
    if (mode === 'host' && next.slots[0]?.name !== draft.lobby.slots[0]?.name) rememberPlayerName(next.slots[0]?.name ?? '');
    const changedLevel = levelOf(next) !== levelOf(draft.lobby);
    if (!rememberDifficulty(next) && changedLevel) set({ error: 'AI level could not be saved on this device. It will reset when you leave this lobby.' });
    setDraft({
      kind: 'editing',
      lobby: next,
      writeSettings: draft.writeSettings || JSON.stringify(configFromLobby(next)) !== JSON.stringify(configFromLobby(draft.lobby)),
      restoredRoomId: draft.restoredRoomId,
    });
  };
  const { staging, synced, stop } = useStagingHost(room, lobby, writeSettings);
  useEffect(() => {
    if (draft.kind !== 'restoring') return;
    const resolution = resolveRestoreSnapshot({
      restoringRoomId: draft.roomId,
      rawStaging,
      stagingSeat,
      status,
      remembered: rememberedSeat(),
    });
    if (resolution.kind === 'restored') {
      // Wait for the host-only snapshot. Posting public settings or new defaults would
      // replace the seed; copying guests' choices into config would reset their Ready flags.
      setDraft({ kind: 'editing', lobby: resolution.lobby, writeSettings: false, restoredRoomId: draft.roomId });
    } else if (resolution.kind === 'reset') {
      forgetHostRoom(draft.roomId);
      // Discard the client's in-memory credential too, before claiming a new host seat.
      useGame.getState().exitStaging();
      if (stagingEnabled(status)) useGame.getState().enterStaging(true);
      setDraft({ kind: 'editing', lobby: hostNamed(newLobby(mode, randomSeed()), mode), writeSettings: true });
      set({ error: null });
    }
  }, [draft, mode, rawStaging, stagingSeat, status, error, set]);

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
      } catch (e) {
        if (shouldForgetHostRoomOnCloseError(e, hadLiveRoom)) forgetHostRoom(closingRoomId);
      }
      set({ busy: null });
    }
    goto('title');
  };

  const phase: HostRoomPhase = !room
    ? { kind: 'local' }
    : draft.kind === 'restoring' ? { kind: 'restoring', roomId: draft.roomId }
    : draft.kind === 'closing' ? { kind: 'closing' }
    : draft.kind === 'starting' ? { kind: 'starting' }
    : !staging ? { kind: 'opening' }
    : !synced ? { kind: 'syncing' }
    : { kind: 'ready' };

  // What everyone sees: network players' own names and factions in their seats.
  const shown = lobby && staging ? withOccupants(lobby, staging) : lobby;
  const blockers = lobby ? problems(lobby) : [];
  if (phase.kind === 'opening') blockers.push('Opening the game room…');
  else if (phase.kind === 'syncing') blockers.push('Saving the latest settings…');
  else if (room && staging && !everyoneReady(staging)) blockers.push('Waiting for every online seat to be taken and Ready.');

  const begin = (l: Lobby) => startGame(buildSetup(l), { liveFeedback: l.liveFeedback === true });
  const start = () => {
    if (draft.kind !== 'editing' || blockers.length || busy) return;
    const current = draft.lobby;
    if (room) {
      setDraft({ kind: 'starting', lobby: current, writeSettings: draft.writeSettings, restoredRoomId: draft.restoredRoomId });
      set({ busy: 'Starting…', error: null });
      startStaging().catch((e) => {
        setDraft((d) => (d.kind === 'starting' ? { kind: 'editing', lobby: d.lobby, writeSettings: d.writeSettings, restoredRoomId: d.restoredRoomId } : d));
        set({ busy: null, error: `Could not start: ${e instanceof Error ? e.message : String(e)}` });
      });
      return;
    }
    const setup = buildSetup(current);
    if (mode === 'host') { hostNewGame(setup); return; }
    // Observer games do not overwrite the player's human autosave, so start immediately.
    if (current.observer) { startGame(setup, { liveFeedback: false }); return; }
    // A saved game is only replaced after asking; the new game's first save is what replaces it.
    if (checking.current) return;
    checking.current = true;
    void listAutosaves().then(([newest]) => {
      checking.current = false;
      if (newest) setReplacing({ label: newest.faction || newest.label, turn: newest.turn });
      else begin(current);
    });
  };
  /** The player agreed to replace the saved game. */
  const confirmReplace = () => { setReplacing(null); if (lobby) begin(lobby); };
  const cancelReplace = () => setReplacing(null);

  return { mode, phase, lobby, setLobby, shown, staging, room, blockers, busy, error, back, start, replacing, confirmReplace, cancelReplace };
}

/** Host side of the staging room: open it, keep its settings in sync, and sit in the host seat. */
function useStagingHost(room: boolean, lobby: Lobby | null, writeSettings: boolean) {
  const staging = useGame((s) => s.staging);
  const mySeat = useGame((s) => s.stagingSeat);
  const config = useMemo(() => lobby ? configFromLobby(lobby) : null, [lobby]);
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
      const host = useGame.getState().staging?.occupants[0];
      const me = config.seats[0];
      if (host && me && (host.name !== (me.name.trim() || 'Player') || host.faction !== me.faction)) {
        useGame.getState().updateStagingSeat({ name: me.name, faction: me.faction });
      }
      setAcknowledged(config);
    }
  }, [room, config, writeSettings]);
  return {
    staging: room && mySeat === 0 ? staging : null,
    synced: !!config && settingsAcknowledged(config, acknowledged, staging),
    stop: () => writer.current?.stop() ?? Promise.resolve(),
  };
}
