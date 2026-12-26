// The online staging room, as specified in plans/game-protocol.md.
import type { AiDifficulty, Faction } from './types';
import { MAP_SIZES, levelFields, levelOf, mapDimensions, setDifficulty, type AiLevel, type Lobby, type MapSizeId, type Slot } from './lobby';
import { apiFetch, joinCodeToSend, rememberSeat, rememberedSeatFor, socketRoom, defaultWsUrl, defaultSocketFactory, serverBase, type ServerStatus, type SocketFactory, type SocketLike } from './remote';

// ---- Flag ----

export function stagingEnabled(status: Pick<ServerStatus, 'staging'> | null | undefined): boolean {
  if (!status || status.staging === undefined) return false;
  try {
    const flag = new URLSearchParams(globalThis.location?.search ?? '').get('staging');
    if (flag === '0' || flag === '1') return flag === '1';
    return globalThis.localStorage?.getItem('legatum.staging') !== '0';
  } catch {
    return true;
  }
}

// ---- Protocol types ----

type StagingSeatKind = 'host' | 'open' | 'ai' | 'closed';

interface StagingSeat {
  kind: StagingSeatKind;
  name: string;
  faction: Faction | 'Random';
  team: number;
  difficulty: AiDifficulty;
  /** Training (saved as `search`); servers from before it existed omit it (read as off). */
  search?: boolean;
}

export interface StagingConfig {
  seed: string;
  width: number;
  height: number;
  turn_limit: number | null;
  turn_timer_seconds?: number;
  /** Barbarian camps; servers from before barbarians omit it (read as on). */
  barbarians?: boolean;
  /** The AI-only teams start in Alliances of two; servers from before it omit it (read as off). */
  ai_alliances?: boolean;
  /** Deals (rules 61); hosts from before deals omit it (read as off). New rooms turn it on. */
  deals?: boolean;
  seats: StagingSeat[];
}

interface Occupant {
  name: string;
  faction: Faction | 'Random';
  connected: boolean;
  ready: boolean;
  is_host: boolean;
}

export interface StagingState {
  room_id: string;
  config: Omit<StagingConfig, 'seed'>;
  /** Only the loopback host subscription receives the private generation seed. */
  seed?: string;
  occupants: (Occupant | null)[];
}

export type StagingClientMsg =
  | { type: 'staging_watch'; host?: boolean }
  | { type: 'staging_take'; seat: number; name: string; token?: string; code?: string }
  | { type: 'staging_release'; seat: number }
  | { type: 'staging_remove'; seat: number }
  | { type: 'staging_update'; name?: string; faction?: Faction | 'Random' }
  | { type: 'staging_ready'; ready: boolean }
  | { type: 'staging_leave' }
  | { type: 'ping' };

export type StagingServerMsg =
  | { type: 'staging'; state: StagingState }
  | { type: 'staging_taken'; room_id: string; seat: number; token: string }
  | { type: 'staging_left'; room_id: string }
  | { type: 'staging_started'; game_id: string; seat: number; token: string }
  | { type: 'staging_seat_lost'; message: string }
  | { type: 'staging_closed' }
  | { type: 'error'; code?: string; message: string };

// ---- Lobby -> room config ----

const KIND: Record<string, StagingSeatKind> = { you: 'host', human: 'open', ai: 'ai', closed: 'closed' };

export function configFromLobby(l: Lobby): StagingConfig {
  const size = mapDimensions(l.mapSize);
  return {
    seed: l.seed,
    width: size.width,
    height: size.height,
    // Every new game ends at the default last turn with barbarians on (omitted: the server's default).
    turn_limit: null,
    ...(l.turnTimerSeconds ? { turn_timer_seconds: l.turnTimerSeconds } : {}),
    // Deals are on in every new game, online too (the host's WASM passes it to the setup).
    deals: true,
    seats: l.slots.map((s) => ({ kind: KIND[s.kind], name: s.name, faction: s.faction, team: s.team, difficulty: s.kind === 'ai' ? l.difficulty : s.difficulty, ...(s.kind === 'ai' && levelOf(l) === 'Training' ? { search: true } : {}) })),
  };
}

const SLOT_KIND: Record<StagingSeatKind, Slot['kind']> = { host: 'you', open: 'human', ai: 'ai', closed: 'closed' };

/** The room as a Lobby. Host hydration keeps config defaults; guest displays use occupants' choices. */
export function lobbyFromStaging(st: StagingState, includeOccupants = true): Lobby {
  const c = st.config;
  const mapSize = (Object.keys(MAP_SIZES) as MapSizeId[]).find((k) => MAP_SIZES[k].width === c.width && MAP_SIZES[k].height === c.height) ?? { width: c.width, height: c.height };
  const aiLevels = c.seats.filter((s) => s.kind === 'ai').map((s) => levelOf(s));
  // Older online rooms could mix seat levels. Use their hardest AI level throughout.
  const rank: Record<AiLevel, number> = { Easy: 0, Normal: 1, Hard: 2, Training: 3 };
  const level = aiLevels.reduce<AiLevel>((hardest, current) => rank[current] > rank[hardest] ? current : hardest, aiLevels[0] ?? 'Hard');
  return setDifficulty({
    mode: 'host',
    turnTimerSeconds: c.turn_timer_seconds ?? 0,
    seed: st.seed ?? 'Hidden',
    mapSize,
    ...levelFields(level),
    slots: c.seats.map((s, i) => {
      const o = includeOccupants ? st.occupants[i] : null;
      return { kind: SLOT_KIND[s.kind], name: o?.name ?? s.name, faction: o?.faction ?? s.faction, team: s.team, difficulty: s.difficulty, ...(levelOf(s) === 'Training' ? { search: true } : {}) };
    }),
  }, level);
}

/** The host's lobby with the network players' own names and factions shown in their seats. */
export function withOccupants(l: Lobby, st: StagingState): Lobby {
  return {
    ...l,
    slots: l.slots.map((s, i) => {
      const o = st.occupants[i];
      return s.kind === 'human' && o ? { ...s, name: o.name, faction: o.faction } : s;
    }),
  };
}

/** Every open seat is taken by a connected, Ready player (the host needs no Ready). */
export function everyoneReady(st: StagingState): boolean {
  return st.config.seats.every((s, i) => s.kind !== 'open' || (!!st.occupants[i]?.connected && !!st.occupants[i]?.ready));
}

/** Only empty seats are public; a saved credential restores a reservation automatically. */
export function canTakeSeat(st: StagingState, seat: number): boolean {
  return st.config.seats[seat]?.kind === 'open' && !st.occupants[seat];
}

// Core `host/staging.rs::clean_name`: whitespace (Rust `char::is_whitespace`) becomes a space, then
// controls and invisible format characters are removed.
const NAME_SPACE = /[\t-\r \u0085\u00A0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000]/;
const NAME_HIDDEN = /[\0-\x1F\x7F-\x9F\u00AD\u061C\u200B-\u200F\u202A-\u202E\u2060-\u2064\u2066-\u206F\uFEFF]/;

/** The name the room stores for a typed one (core `host/staging.rs::name`): spaces collapsed, invisible characters removed, at most 80 characters, "Player" if nothing is left. */
export function storedName(typed: string): string {
  const spaced = Array.from(typed, (c) => (NAME_SPACE.test(c) ? ' ' : c)).filter((c) => !NAME_HIDDEN.test(c)).join('');
  const cleaned = Array.from(spaced.split(' ').filter(Boolean).join(' ')).slice(0, 80).join('').trim();
  return cleaned || 'Player';
}

/** The exact local edit must be acknowledged, then the live snapshot must agree with it. */
export function settingsAcknowledged(config: StagingConfig, acknowledged: StagingConfig | null, state: StagingState | null): boolean {
  const host = state?.occupants[0];
  // Barbarians default to on: servers and configs may omit the flag, so compare it normalized.
  // The turn limit is left out: new lobbies always send none, and a room saved with a custom last
  // turn keeps it until the host's next edit rather than blocking Start.
  const canon = (c: Omit<StagingConfig, 'seed'> | undefined) => c && JSON.stringify({
    width: c.width, height: c.height, turn_timer_seconds: c.turn_timer_seconds ?? 0, barbarians: c.barbarians !== false, ai_alliances: c.ai_alliances === true, seats: c.seats,
  });
  const { seed, ...settings } = config;
  return config === acknowledged && !!host?.connected &&
    seed === state?.seed && canon(settings) === canon(state?.config) &&
    host.name === storedName(config.seats[0].name) && host.faction === config.seats[0].faction;
}

// ---- Host calls (only the host's own in-tab connection can make them) ----

async function call(method: string, path: string, body?: unknown) {
  const res = await apiFetch(`${serverBase()}${path}`, {
    method,
    headers: { 'content-type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  if (!res.ok) {
    let msg = text;
    let code: string | undefined;
    try {
      const parsed = JSON.parse(text) as { message?: string; error?: string; code?: string };
      msg = parsed.message ?? parsed.error ?? text;
      if (typeof parsed.code === 'string') code = parsed.code;
    } catch {
      // plain text
    }
    const err = new Error(msg || `The server refused (${res.status})`) as Error & { status?: number; code?: string };
    err.status = res.status;
    if (code) err.code = code;
    throw err;
  }
  return JSON.parse(text) as ServerStatus;
}

const openStaging = (config: StagingConfig) => call('POST', '/api/staging', config);
export const startStaging = () => call('POST', '/api/staging/start');
export const closeStaging = () => call('DELETE', '/api/staging');

/** Debounce edits, serialize writes, and acknowledge only the latest edit. In particular,
 * reverting an edit cannot make an earlier acknowledgment current while a write is in flight. */
export class StagingSettingsWriter {
  private revision = 0;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private queue: Promise<unknown> = Promise.resolve();
  private stopped = false;

  constructor(
    private readonly acknowledged: (config: StagingConfig) => void,
    private readonly failed: (error: unknown) => void,
    private readonly write: (config: StagingConfig) => Promise<unknown> = openStaging,
  ) {}

  update(config: StagingConfig) {
    const revision = ++this.revision;
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.queue = this.queue.then(async () => {
        if (this.stopped || revision !== this.revision) return;
        try {
          await this.write(config);
          if (!this.stopped && revision === this.revision) this.acknowledged(config);
        } catch (error) {
          if (!this.stopped && revision === this.revision) this.failed(error);
        }
      });
    }, 250);
  }

  stop() {
    this.stopped = true;
    if (this.timer) clearTimeout(this.timer);
    return this.queue;
  }
}

// ---- Socket ----

export interface StagingEvents {
  connection(connected: boolean): void;
  leaving(leaving: boolean): void;
  left(): void;
  taken(seat: number, roomId: string): void;
  state(state: StagingState): void;
  started(seat: number, gameId: string, token: string): void;
  seatLost(message: string): void;
  closed(): void;
  error(message: string, code?: string): void;
}

const OPEN = 1;

/** Watches the room and holds at most one seat in it. Reconnects and re-takes the seat. */
export class StagingClient {
  seat: number | null = null;
  confirmedRoomId: string | null = null;
  name = '';
  private token: string | undefined;
  private roomId: string | undefined;
  private socket: SocketLike | null = null;
  private stopped = false;
  private timer: ReturnType<typeof setTimeout> | null = null;
  /** Keeps a guest who is only watching or waiting from looking gone to the host. */
  private pingTimer: ReturnType<typeof setInterval> | null = null;
  private pendingUpdate: { name?: string; faction?: Faction | 'Random' } | null = null;
  private leaving = false;
  private readonly room: string;

  constructor(
    private readonly events: Partial<StagingEvents>,
    private readonly url: string = defaultWsUrl(),
    private readonly factory: SocketFactory = defaultSocketFactory,
    private readonly host = false,
  ) {
    this.room = socketRoom(this.url, this.factory);
    const saved = rememberedSeatFor(this.room);
    if (saved?.roomId && saved.token) {
      this.seat = saved.seat;
      this.name = saved.name;
      this.token = saved.token;
      this.roomId = saved.roomId;
    }
  }

  connect() {
    this.stopped = false;
    this.events.connection?.(false);
    const sock = this.factory(this.url);
    this.socket = sock;
    sock.onopen = () => {
      if (this.socket !== sock || this.stopped) return;
      this.send({ type: 'staging_watch', ...(this.host ? { host: true } : {}) });
      if (this.seat !== null) this.send(this.takeMessage(this.seat, this.name));
      if (this.pendingUpdate) {
        this.send({ type: 'staging_update', ...this.pendingUpdate });
        this.pendingUpdate = null;
      }
      if (this.pingTimer) clearInterval(this.pingTimer);
      this.pingTimer = setInterval(() => this.send({ type: 'ping' }), 20_000);
      this.events.connection?.(true);
    };
    sock.onmessage = (ev) => {
      if (this.socket === sock && !this.stopped) this.receive(String(ev.data));
    };
    sock.onerror = () => {};
    sock.onclose = () => {
      if (this.socket !== sock) return;
      this.socket = null;
      this.stopPing();
      this.confirmedRoomId = null;
      this.events.connection?.(false);
      this.setLeaving(false);
      if (!this.stopped) this.timer = setTimeout(() => this.connect(), 1000);
    };
  }

  disconnect() {
    this.stopped = true;
    if (this.timer) clearTimeout(this.timer);
    this.stopPing();
    const s = this.socket;
    this.socket = null;
    this.confirmedRoomId = null;
    s?.close();
    this.events.connection?.(false);
    this.setLeaving(false);
  }

  private stopPing() {
    if (this.pingTimer) clearInterval(this.pingTimer);
    this.pingTimer = null;
  }

  take(seat: number, name: string) {

    if (this.leaving) return;
    if (this.seat !== seat) {
      this.token = undefined;
      this.confirmedRoomId = null;
    }
    this.seat = seat;
    this.name = name;
    this.send(this.takeMessage(seat, name));
  }

  /** A seat claim; the typed join code rides along (the host ignores it on a rejoin with the seat's own credential). */
  private takeMessage(seat: number, name: string): StagingClientMsg {
    const code = joinCodeToSend();
    return { type: 'staging_take', seat, name, token: this.token, ...(code ? { code } : {}) };
  }

  update(p: { name?: string; faction?: Faction | 'Random' }) {
    if (p.name !== undefined) {
      this.name = p.name;
      this.remember();
    }
    if (!this.send({ type: 'staging_update', ...p })) this.pendingUpdate = { ...this.pendingUpdate, ...p };
  }

  ready(ready: boolean) {
    this.send({ type: 'staging_ready', ready });
  }

  /** One-shot host action; keep the host's own reservation and credential. */
  release(seat: number): boolean {
    return this.send({ type: 'staging_release', seat });
  }

  /** One-shot host action: take a remote player out of a seat; the seat stays closed until the host opens it. */
  remove(seat: number): boolean {
    return this.send({ type: 'staging_remove', seat });
  }

  /** Keep ownership until the server acknowledges release; never queue an offline leave. */
  leave(): boolean {
    if (this.seat === null || this.leaving) return false;
    if (!this.send({ type: 'staging_leave' })) return false;
    this.setLeaving(true);
    this.pendingUpdate = null;
    return true;
  }

  private setLeaving(leaving: boolean) {
    this.leaving = leaving;
    this.events.leaving?.(leaving);
  }

  private remember() {
    if (this.token && this.roomId && this.seat !== null) {
      rememberSeat({ seat: this.seat, name: this.name, gameId: null, roomId: this.roomId, token: this.token, room: this.room });
    }
  }

  private forget() {
    if (this.roomId !== undefined && rememberedSeatFor(this.room)?.roomId === this.roomId) rememberSeat(null);
    this.seat = null;
    this.token = undefined;
    this.roomId = undefined;
    this.confirmedRoomId = null;
    this.setLeaving(false);
  }

  private send(msg: StagingClientMsg) {
    if (!this.socket || this.socket.readyState !== OPEN) return false;
    this.socket.send(JSON.stringify(msg));
    return true;
  }

  receive(raw: string) {
    let msg: StagingServerMsg;
    try {
      msg = JSON.parse(raw) as StagingServerMsg;
    } catch {
      return;
    }
    switch (msg.type) {
      case 'staging':
        if (this.roomId && this.roomId !== msg.state.room_id) this.forget();
        this.events.state?.(msg.state);
        break;
      case 'staging_taken':
        this.seat = msg.seat;
        this.roomId = msg.room_id;
        this.token = msg.token;
        this.confirmedRoomId = msg.room_id;
        this.remember();
        this.events.taken?.(msg.seat, msg.room_id);
        break;
      case 'staging_left':
        if (this.leaving && this.roomId === msg.room_id) {
          this.forget();
          this.events.left?.();
        }
        break;
      case 'staging_started':
        // Persist the compacted game seat and credential before closing the staging socket.
        rememberSeat({ seat: msg.seat, name: this.name, gameId: msg.game_id, token: msg.token, room: this.room });
        this.disconnect();
        this.events.started?.(msg.seat, msg.game_id, msg.token);
        break;
      case 'staging_seat_lost':
        this.forget();
        this.events.seatLost?.(msg.message);
        break;
      case 'staging_closed':
        this.forget();
        this.events.closed?.();
        break;
      case 'error':
        this.setLeaving(false);
        if (msg.code === 'no_room') {
          this.forget();
          this.events.closed?.();
          break;
        }
        if (msg.code === 'seat_taken') this.disconnect();
        if (msg.code === 'removed') {
          // The host took this player out. The seat is closed; this client keeps watching the room.
          this.forget();
          this.events.seatLost?.(msg.message);
          break;
        }
        if (msg.code === 'join_code_needed' || msg.code === 'wrong_join_code' || msg.code === 'join_code_busy' || msg.code === 'too_many_codes') {
          // The claim failed: stop asking for this seat until the player tries again.
          this.seat = null;
          this.token = undefined;
          this.confirmedRoomId = null;
        }
        if (msg.code === 'seat_occupied' || msg.code === 'seat_reserved' || msg.code === 'seat_expired' || msg.code === 'not_open') this.forget();
        this.events.error?.(msg.message, msg.code);
        break;
    }
  }
}
