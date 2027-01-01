// This tab's online game, if it hosts one: starts the in-tab host (net/browserHost.ts) on the WASM engine,
// connects the host's own UI to it, keeps its save so a reload of this tab resumes the game, and files its
// game histories in the browser's archive like any local game.
import { setLocalEndpoint } from '../remote';
import { recordGameHistory } from '../platform/archive';
import { sanitizeLiveFeedback, type LiveFeedbackEntry } from '../liveFeedback';
import { historyToRecord, uploadsGames } from '../platform/gameUpload';
import { sessionGet, sessionRemove, sessionSet } from '../platform/storage';
import { loadWasmModule } from '../wasmClient';
import { BrowserHost, type HostEngine, type RelayRefusal, type RoomAnnounce, type RoomKey, type TunnelState, type TurnTime } from './browserHost';

/** Per tab: a reload resumes hosting the same room; another tab or a new visit does not. */
const HOSTING_KEY = 'legatum.online.hosting';
const SAVE_KEY = 'legatum.online.save';
/** The join code, kept only in this tab's session next to the room key so a reload keeps the game locked. */
const CODE_KEY = 'legatum.online.joincode';
/** The host's Live game feedback for this game, kept like the save so a reload of this tab keeps it. */
const FEEDBACK_KEY = 'legatum.online.feedback';

export interface HostingRecord {
  relay: string;
  announce: RoomAnnounce;
  room: RoomKey;
}

type HostingState =
  | { kind: 'idle'; gen: number }
  | { kind: 'starting'; gen: number; host: BrowserHost | null; resumeKey: string | null; promise: Promise<BrowserHost> }
  | { kind: 'running'; gen: number; host: BrowserHost; resumeKey: string | null };

let nextGen = 0;
let hosting: HostingState = { kind: 'idle', gen: 0 };

function resumeIdentity(relay: string, resume: HostingRecord | null, fromSave: string | null, joinCode: string | null): string | null {
  if (!resume || fromSave !== null || joinCode !== null) return null;
  return JSON.stringify([relay.replace(/\/+$/, ''), resume.room.room, resume.room.host_key]);
}

function activeHost(): BrowserHost | null {
  return hosting.kind === 'running' ? hosting.host : null;
}

export function hostingRecord(): HostingRecord | null {
  try {
    const raw = sessionGet(HOSTING_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
    const r = parsed as Record<string, unknown>;
    if (typeof r.relay !== 'string' || !r.relay.trim()) return null;
    const roomObj = r.room;
    if (!roomObj || typeof roomObj !== 'object' || Array.isArray(roomObj)) return null;
    const room = roomObj as Record<string, unknown>;
    if (typeof room.room !== 'string' || !room.room.trim() || typeof room.host_key !== 'string' || !room.host_key.trim()) return null;
    const announceObj = r.announce;
    if (!announceObj || typeof announceObj !== 'object' || Array.isArray(announceObj)) return null;
    const ann = announceObj as Record<string, unknown>;
    if (
      typeof ann.name !== 'string' ||
      typeof ann.build !== 'string' ||
      typeof ann.rules_version !== 'number' ||
      !Number.isFinite(ann.rules_version) ||
      typeof ann.protocol !== 'number' ||
      !Number.isFinite(ann.protocol) ||
      (ann.locked !== undefined && typeof ann.locked !== 'boolean')
    ) {
      return null;
    }
    return {
      relay: r.relay,
      announce: {
        name: ann.name,
        build: ann.build,
        rules_version: ann.rules_version,
        protocol: ann.protocol,
        ...(ann.locked !== undefined ? { locked: ann.locked } : {}),
      },
      room: { room: room.room, host_key: room.host_key },
    };
  } catch {
    return null;
  }
}

interface HostedFeedback {
  /** The game record's id, which a reload keeps (the online session's own id changes). Null before the first record. */
  game: string | null;
  on: boolean;
  /** Hosted games have no account owner. Ask again after a reload. */
  consented: boolean;
  notes: LiveFeedbackEntry[];
}

const NO_FEEDBACK: HostedFeedback = { game: null, on: false, consented: false, notes: [] };
let feedback: HostedFeedback = NO_FEEDBACK;
/** The host's choice in setup, for the next game started in this room. Closing the room forgets it: it is consent to the mic. */
let nextGameFeedback = false;
/** The newest record filed, and the notes it went with. */
let filed: { json: string; notes: LiveFeedbackEntry[] } | null = null;

function keepFeedback(next: HostedFeedback) {
  feedback = next;
  sessionSet(FEEDBACK_KEY, JSON.stringify(next));
}

function savedFeedback(): HostedFeedback {
  try {
    const raw = JSON.parse(sessionGet(FEEDBACK_KEY) ?? 'null') as Partial<HostedFeedback> | null;
    if (typeof raw?.game !== 'string') return NO_FEEDBACK;
    return { game: raw.game, on: raw.on === true, consented: false, notes: sanitizeLiveFeedback(raw.notes) };
  } catch {
    return NO_FEEDBACK;
  }
}

/** The host's game record with their notes. A record of another game starts that game's notes. */
function withFeedback(json: string): string {
  const id = (JSON.parse(json) as { metadata: { game_id: string } }).metadata.game_id;
  if (id !== feedback.game) {
    keepFeedback({ game: id, on: nextGameFeedback, consented: nextGameFeedback, notes: [] });
    nextGameFeedback = false;
  }
  filed = { json, notes: feedback.notes };
  return historyToRecord({ archive: () => json }, feedback.notes);
}

/** The hosted game is over, or never started: file notes changed since its last record, then forget them and the choice in setup. */
function endFeedback() {
  if (filed && filed.notes !== feedback.notes && uploadsGames()) {
    const { json } = filed;
    void recordGameHistory(historyToRecord({ archive: () => json }, feedback.notes)).catch((e) => console.warn('game history', e));
  }
  filed = null;
  feedback = NO_FEEDBACK;
  nextGameFeedback = false;
  sessionRemove(FEEDBACK_KEY);
}

/** Whether the next game this tab starts has Live game feedback on for the host. */
export function hostNextGameWithFeedback(on: boolean) {
  nextGameFeedback = on;
}

export function clearHostedFeedbackConsent() {
  nextGameFeedback = false;
  if (feedback.on) keepHostedFeedback(false, feedback.notes);
}

/** The id in the uploaded games of the online game this tab hosts, or null: a guest's tab has none. */
export function hostedGameId(): string | null {
  return activeHost() ? feedback.game : null;
}

/** The host's Live game feedback for the game this tab hosts. */
export function hostedFeedback(): Pick<HostedFeedback, 'on' | 'consented' | 'notes'> {
  return feedback;
}

export function keepHostedFeedback(on: boolean, notes: LiveFeedbackEntry[]) {
  keepFeedback({ ...feedback, on, consented: on, notes });
}

function remember(record: HostingRecord | null) {
  if (record) {
    sessionSet(HOSTING_KEY, JSON.stringify(record));
  } else {
    sessionRemove(HOSTING_KEY);
    sessionRemove(SAVE_KEY);
    sessionRemove(CODE_KEY);
    endFeedback();
  }
}

function normalizeJoinCode(code: string | null | undefined): string | null {
  const trimmed = code?.trim() ?? '';
  return trimmed ? trimmed : null;
}

function savedJoinCode(): string | null {
  return normalizeJoinCode(sessionGet(CODE_KEY));
}

function keepJoinCode(code: string | null) {
  if (code) sessionSet(CODE_KEY, code);
  else sessionRemove(CODE_KEY);
}

function savedGame(): string | null {
  return sessionGet(SAVE_KEY);
}

function keepSave(save: string) {
  sessionSet(SAVE_KEY, save);
}

export interface HostingEvents {
  tunnel?(state: TunnelState): void;
  /** The relay would not list the room again after forgetting it; hosting keeps trying. */
  refused?(refusal: RelayRefusal): void;
  /** The host's own play time and counts for the turn that just resolved. */
  turnTime?(turn: number): TurnTime | null;
  /** A game history could not be kept. */
  error?(message: string): void;
}

/**
 * Opens a room on the relay and runs the game in this tab. With `resume` (a reloaded host tab), reconnects to
 * that room and resumes the saved game. Rejects when the relay cannot be reached.
 */
export function startHosting(relay: string, announce: RoomAnnounce, resume: HostingRecord | null = null, events: HostingEvents = {}, fromSave: string | null = null, joinCode: string | null = null): Promise<BrowserHost> {
  const resumeKey = resumeIdentity(relay, resume, fromSave, joinCode);
  // Coalesce overlapping tab-reload resumes (e.g. React StrictMode double-mount) onto the same
  // in-flight startup or live host so an earlier boot never rejects and tears down its replacement.
  if (resumeKey !== null) {
    if (hosting.kind === 'starting' && hosting.resumeKey === resumeKey) return hosting.promise;
    if (hosting.kind === 'running' && hosting.resumeKey === resumeKey) return Promise.resolve(hosting.host);
  }
  const save = fromSave ?? (resume ? savedGame() : null);
  // Capture the resumed join code before stopping an earlier host clears session storage.
  const resumeCode = resume?.announce.locked ? savedJoinCode() : null;
  const resumeFeedback = resume ? savedFeedback() : NO_FEEDBACK;
  const prev = hosting;
  const gen = ++nextGen;
  // Retire the previous owner before stopping it so any synchronous close listener
  // cannot observe the old host as still active or share this generation.
  hosting = { kind: 'idle', gen };
  const prevHost = prev.kind === 'idle' ? null : prev.host;
  if (prevHost) {
    setLocalEndpoint(null);
    remember(null);
    prevHost.stop();
  }
  if (hosting.gen !== gen) {
    return Promise.reject(new Error('Hosting was replaced before it finished starting'));
  }
  const state: Extract<HostingState, { kind: 'starting' }> = {
    kind: 'starting',
    gen,
    host: null,
    resumeKey,
    promise: undefined as unknown as Promise<BrowserHost>,
  };
  hosting = state;
  feedback = resumeFeedback;
  const promise = (async (): Promise<BrowserHost> => {
    let engine: HostEngine | null = null;
    let host: BrowserHost | null = null;
    try {
      const mod = (await loadWasmModule()) as unknown as { BrowserHost: new (save?: string | null) => HostEngine };
      if (hosting !== state) throw new Error('Hosting was replaced before it finished starting');
      if (fromSave) {
        // A save the player chose: say so when this build cannot host it, never start a different game.
        engine = new mod.BrowserHost(fromSave);
        // Guests take their old seats from the list; the host's own seat is taken for it.
        engine.open_guest_seats();
      } else {
        try {
          engine = new mod.BrowserHost(save);
        } catch {
          // A save this build cannot resume: start clean rather than not at all.
          engine = new mod.BrowserHost(null);
        }
      }
      // A resumed tab gets its code back from the session; a locked game never reopens unlocked.
      const code = normalizeJoinCode(joinCode ?? resumeCode);
      if (resume?.announce.locked && !code) {
        throw new Error('The join code was lost');
      }
      if (code) engine.set_join_code(code);
      const createdHost: BrowserHost = new BrowserHost({
        relay,
        announce,
        engine,
        room: resume?.room ?? null,
        onSave: (s) => {
          if (hosting.kind !== 'idle' && hosting.host === createdHost) keepSave(s);
        },
        onRefused: (r) => {
          if (hosting.kind === 'running' && hosting.host === createdHost) events.refused?.(r);
        },
        turnTime: (turn) => (hosting.kind === 'running' && hosting.host === createdHost ? events.turnTime?.(turn) ?? null : null),
        publicRecordings: uploadsGames(),
        onRecording: (json) => {
          const current = () => hosting.kind !== 'idle' && hosting.host === createdHost;
          void recordGameHistory(current() ? withFeedback(json) : json).catch((e) => {
            console.warn('game history', e);
            if (current()) events.error?.('Could not save this game to your history.');
          });
        },
        onTunnel: (tunnelState, room) => {
          if (hosting.kind !== 'running' || hosting.host !== createdHost) return;
          if (tunnelState !== 'closed') remember({ relay, announce, room });
          events.tunnel?.(tunnelState);
        },
      });
      host = createdHost;
      engine = null; // owned by `host` now
      state.host = host;
      try {
        await host.start();
      } catch (e) {
        if (hosting === state) remember(null);
        throw e;
      }
      if (hosting !== state) {
        throw new Error('Hosting was replaced before it finished starting');
      }
      hosting = { kind: 'running', gen, host: createdHost, resumeKey };
      keepJoinCode(code);
      remember({ relay, announce, room: createdHost.room! });
      // Keep the hosted save in session storage so a reload resumes it cleanly.
      if (save) keepSave(save);
      setLocalEndpoint({ fetch: createdHost.fetch, socket: () => createdHost.socket() });
      return createdHost;
    } catch (e) {
      if (hosting === state) hosting = { kind: 'idle', gen: ++nextGen };
      if (host) host.stop();
      else engine?.free?.();
      throw e;
    }
  })();
  state.promise = promise;
  return promise;
}

/** The id of the room this tab hosts, or null. The game list names the room from it (roomName.ts). */
export function hostedRoomId(): string | null {
  return activeHost()?.room?.room ?? hostingRecord()?.room.room ?? null;
}

/** The private code this tab's hosted game is locked with, or null when it is open to anyone. It stays in this tab. */
export function hostedJoinCode(): string | null {
  return hostedRoomId() && hostingRecord()?.announce.locked ? savedJoinCode() || null : null;
}

/** The hosted game's save right now (what "Save to file" writes), or null when this tab hosts no game. */
export function hostedGameSave(): string | null {
  return activeHost()?.saveGame() ?? null;
}

/** Closes this tab's room for everyone, if it hosts one. */
export function stopHosting() {
  const prev = hosting;
  hosting = { kind: 'idle', gen: ++nextGen };
  setLocalEndpoint(null);
  remember(null);
  const prevHost = prev.kind === 'idle' ? null : prev.host;
  if (prevHost) {
    prevHost.stop();
  }
}
