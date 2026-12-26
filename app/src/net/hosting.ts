// This tab's online game, if it hosts one: starts the in-tab host (net/browserHost.ts) on the WASM engine,
// connects the host's own UI to it, keeps its save so a reload of this tab resumes the game, and files its
// game histories in the browser's archive like any local game.
import { setLocalEndpoint } from '../remote';
import { recordGameHistory } from '../platform/archive';
import { uploadsGames } from '../platform/gameUpload';
import { sessionGet, sessionRemove, sessionSet } from '../platform/storage';
import { loadWasmPackage } from '../wasmClient';
import { BrowserHost, type HostEngine, type RelayRefusal, type RoomAnnounce, type RoomKey, type TunnelState } from './browserHost';

/** Per tab: a reload resumes hosting the same room; another tab or a new visit does not. */
const HOSTING_KEY = 'legatum.online.hosting';
const SAVE_KEY = 'legatum.online.save';
/** The join code, kept only in this tab's session next to the room key so a reload keeps the game locked. */
const CODE_KEY = 'legatum.online.joincode';

export interface HostingRecord {
  relay: string;
  announce: RoomAnnounce;
  room: RoomKey;
}

type HostingState =
  | { kind: 'idle'; gen: number }
  | { kind: 'starting'; gen: number; host: BrowserHost | null }
  | { kind: 'running'; gen: number; host: BrowserHost };

let hosting: HostingState = { kind: 'idle', gen: 0 };

function activeHost(): BrowserHost | null {
  return hosting.kind === 'running' ? hosting.host : null;
}

export function hostingRecord(): HostingRecord | null {
  try {
    const raw = sessionGet(HOSTING_KEY);
    const r = raw ? (JSON.parse(raw) as HostingRecord) : null;
    return r && typeof r.relay === 'string' && typeof r.room?.room === 'string' && typeof r.room.host_key === 'string' ? r : null;
  } catch {
    return null;
  }
}

function remember(record: HostingRecord | null) {
  if (record) {
    sessionSet(HOSTING_KEY, JSON.stringify(record));
  } else {
    sessionRemove(HOSTING_KEY);
    sessionRemove(SAVE_KEY);
    sessionRemove(CODE_KEY);
  }
}

function savedJoinCode(): string | null {
  return sessionGet(CODE_KEY);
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
  /** A game history could not be kept. */
  error?(message: string): void;
}

/**
 * Opens a room on the relay and runs the game in this tab. With `resume` (a reloaded host tab), reconnects to
 * that room and resumes the saved game. Rejects when the relay cannot be reached.
 */
export async function startHosting(relay: string, announce: RoomAnnounce, resume: HostingRecord | null = null, events: HostingEvents = {}, fromSave: string | null = null, joinCode: string | null = null): Promise<BrowserHost> {
  const save = fromSave ?? (resume ? savedGame() : null);
  // Capture the resumed join code before stopping an earlier host clears session storage.
  const resumeCode = resume?.announce.locked ? savedJoinCode() : null;
  const prev = hosting;
  const gen = prev.gen + 1;
  const prevHost = prev.kind === 'idle' ? null : prev.host;
  if (prevHost) {
    setLocalEndpoint(null);
    remember(null);
    prevHost.stop();
  }
  hosting = { kind: 'starting', gen, host: null };
  const mod = (await loadWasmPackage()) as unknown as { BrowserHost: new (save?: string | null) => HostEngine };
  if (hosting.gen !== gen) throw new Error('Hosting was replaced before it finished starting');
  let engine: HostEngine;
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
  const code = joinCode ?? resumeCode;
  if (resume?.announce.locked && !code) {
    engine.free?.();
    if (hosting.gen === gen) hosting = { kind: 'idle', gen };
    throw new Error('The join code was lost');
  }
  if (code) engine.set_join_code(code);
  const host: BrowserHost = new BrowserHost({
    relay,
    announce,
    engine,
    room: resume?.room ?? null,
    onSave: keepSave,
    onRefused: (r) => events.refused?.(r),
    publicRecordings: uploadsGames(),
    onRecording: (json) => void recordGameHistory(json).catch((e) => {
      console.warn('game history', e);
      events.error?.('Could not save this game to your history.');
    }),
    onTunnel: (state, room) => {
      if (hosting.kind !== 'running' || hosting.host !== host) return;
      if (state !== 'closed') remember({ relay, announce, room });
      events.tunnel?.(state);
    },
  });
  hosting = { kind: 'starting', gen, host };
  try {
    await host.start();
  } catch (e) {
    host.stop();
    if (hosting.gen === gen) {
      hosting = { kind: 'idle', gen };
      remember(null);
    }
    throw e;
  }
  if (hosting.gen !== gen) {
    host.stop();
    throw new Error('Hosting was replaced before it finished starting');
  }
  hosting = { kind: 'running', gen, host };
  keepJoinCode(code);
  remember({ relay, announce, room: host.room! });
  // A game chosen from a file is kept right away, so a reload of this tab resumes it too.
  if (fromSave) keepSave(fromSave);
  setLocalEndpoint({ fetch: host.fetch, socket: () => host.socket() });
  return host;
}

/** The id of the room this tab hosts, or null. The game list names the room from it (roomName.ts). */
export function hostedRoomId(): string | null {
  return activeHost()?.room?.room ?? hostingRecord()?.room.room ?? null;
}

/** The private code this tab's hosted game is locked with, or null when it is open to anyone. It stays in this tab. */
export function hostedJoinCode(): string | null {
  return hostedRoomId() && hostingRecord()?.announce.locked ? savedJoinCode() : null;
}

/** The hosted game's save right now (what "Save to file" writes), or null when this tab hosts no game. */
export function hostedGameSave(): string | null {
  return activeHost()?.saveGame() ?? null;
}

/** Closes this tab's room for everyone, if it hosts one. */
export function stopHosting() {
  const prev = hosting;
  hosting = { kind: 'idle', gen: prev.gen + 1 };
  setLocalEndpoint(null);
  remember(null);
  const prevHost = prev.kind === 'idle' ? null : prev.host;
  if (prevHost) {
    prevHost.stop();
  }
}
