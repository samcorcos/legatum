// The online staging room, as specified in plans/game-protocol.md.
import { FACTIONS } from './data';
import { currentAccess, humanFactions, type Access } from './access';
import type { AiDifficulty, Faction } from './types';
import { MAP_SIZES, levelFields, levelOf, lockedFor, mapDimensions, type AiLevel, type Lobby, type MapSizeId, type Slot } from './lobby';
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
  /** Provinces (Beta) (#4107); omitted when off. */
  provinces?: boolean;
  campaigns?: boolean;
  colonies?: boolean;
  /** The factions human seats are limited to while the host has no account; omitted when every faction is open. */
  human_factions?: Faction[];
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

const VALID_SEAT_KINDS = new Set(['host', 'open', 'ai', 'closed']);
const VALID_DIFFICULTIES = new Set(['Easy', 'Normal', 'Hard']);
const VALID_FACTIONS = new Set<string>(['Random', ...FACTIONS]);

function isValidSeat(s: unknown): boolean {
  if (!s || typeof s !== 'object') return false;
  const seat = s as Record<string, unknown>;
  return (
    typeof seat.kind === 'string' && VALID_SEAT_KINDS.has(seat.kind) &&
    typeof seat.name === 'string' &&
    typeof seat.faction === 'string' && VALID_FACTIONS.has(seat.faction) &&
    typeof seat.team === 'number' && Number.isFinite(seat.team) &&
    typeof seat.difficulty === 'string' && VALID_DIFFICULTIES.has(seat.difficulty) &&
    (seat.search === undefined || typeof seat.search === 'boolean')
  );
}

function isValidOccupant(o: unknown): boolean {
  if (o === null || o === undefined) return true;
  if (typeof o !== 'object') return false;
  const occ = o as Record<string, unknown>;
  return (
    typeof occ.name === 'string' &&
    typeof occ.faction === 'string' && VALID_FACTIONS.has(occ.faction) &&
    typeof occ.connected === 'boolean' &&
    typeof occ.ready === 'boolean' &&
    typeof occ.is_host === 'boolean'
  );
}

/** A room's `human_factions`: absent, or real factions only. */
const isFactionList = (list: unknown): boolean =>
  list === undefined || (Array.isArray(list) && list.every((f) => (FACTIONS as readonly unknown[]).includes(f)));

/** Validate staging snapshot arrays and seat fields before exposing it to readiness checks or consumers. */
export function isValidStagingSnapshot(st: unknown): st is StagingState {
  if (!st || typeof st !== 'object') return false;
  const snap = st as Record<string, unknown>;
  if (typeof snap.room_id !== 'string' || !snap.room_id) return false;
  if (snap.seed !== undefined && typeof snap.seed !== 'string') return false;
  if (!snap.config || typeof snap.config !== 'object') return false;
  const cfg = snap.config as Record<string, unknown>;
  if (typeof cfg.width !== 'number' || !Number.isFinite(cfg.width) || cfg.width <= 0) return false;
  if (typeof cfg.height !== 'number' || !Number.isFinite(cfg.height) || cfg.height <= 0) return false;
  if (cfg.turn_timer_seconds !== undefined && (typeof cfg.turn_timer_seconds !== 'number' || !Number.isFinite(cfg.turn_timer_seconds))) return false;
  if (!isFactionList(cfg.human_factions)) return false;
  if (!Array.isArray(cfg.seats) || cfg.seats.length < 2 || (cfg.seats[0] as Record<string, unknown> | undefined)?.kind !== 'host') return false;
  if (!cfg.seats.every(isValidSeat)) return false;
  if (!Array.isArray(snap.occupants) || !snap.occupants.every(isValidOccupant)) return false;
  return true;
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

/** The same settings, with the list of factions this browser's account opens to the room (`access.ts`). */
export function withHumanFactions({ human_factions: _, ...config }: StagingConfig, access: Access): StagingConfig {
  const open = humanFactions(access);
  return open ? { ...config, human_factions: open } : config;
}

const KIND: Record<string, StagingSeatKind> = { you: 'host', human: 'open', ai: 'ai', closed: 'closed' };

export function configFromLobby(l: Lobby, access: Access = currentAccess()): StagingConfig {
  const human_factions = humanFactions(access);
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
    ...(l.provinces ? { provinces: true } : {}),
    ...(l.campaigns ? { campaigns: true } : {}),
    ...(l.colonies ? { colonies: true } : {}),
    ...(human_factions ? { human_factions } : {}),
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
  const fields = levelFields(level);
  return {
    mode: 'host',
    turnTimerSeconds: c.turn_timer_seconds ?? 0,
    seed: st.seed ?? 'Hidden',
    mapSize,
    ...(c.provinces ? { provinces: true } : {}),
    ...(c.campaigns ? { campaigns: true } : {}),
    ...(c.colonies ? { colonies: true } : {}),
    ...fields,
    slots: c.seats.map((s, i) => {
      const o = includeOccupants ? st.occupants[i] : null;
      const kind = SLOT_KIND[s.kind];
      return {
        kind,
        name: o?.name ?? s.name,
        faction: o?.faction ?? s.faction,
        team: s.team,
        ...(kind === 'ai' ? fields : { difficulty: s.difficulty, ...(levelOf(s) === 'Training' ? { search: true } : {}) }),
      };
    }),
  };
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

/** Which factions a guest may not play: only a room that lists its factions limits its guests, and never one with an account. */
export function guestLock(st: StagingState, access: Access): ((f: Faction) => boolean) | undefined {
  return st.config.human_factions?.length ? lockedFor({ kind: 'human' }, access) : undefined;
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
    ...(c.campaigns ? { campaigns: true } : {}),
    width: c.width, height: c.height, turn_timer_seconds: c.turn_timer_seconds ?? 0, barbarians: c.barbarians !== false, ai_alliances: c.ai_alliances === true, provinces: c.provinces === true, colonies: c.colonies === true, human_factions: c.human_factions ?? [], seats: c.seats,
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
    if (this.timer) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    this.timer = setTimeout(() => {
      this.timer = null;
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
    if (this.timer) {
      clearTimeout(this.timer);
      this.timer = null;
    }
    return this.queue;
  }
}

// ---- Socket ----

export interface StagingEvents {
  connection(connected: boolean): void;
  claiming(claiming: boolean): void;
  leaving(leaving: boolean): void;
  left(): void;
  taken(seat: number, roomId: string): void;
  state(state: StagingState): void;
  started(seat: number, gameId: string, token: string): void;
  seatLost(message: string): void;
  closed(): void;
  error(message: string, code?: string): void;
}

/** Explicit socket lifecycle phase for StagingClient. */
export type StagingSocketPhase =
  | { kind: 'stopped' }
  | { kind: 'connecting'; socket: SocketLike }
  | { kind: 'open'; socket: SocketLike; pingTimer: ReturnType<typeof setInterval> }
  | { kind: 'reconnecting'; timer: ReturnType<typeof setTimeout> };

/** Explicit seat ownership phase for StagingClient. */
export type StagingSeatPhase =
  | { kind: 'watching' }
  | { kind: 'claiming'; seat: number; name: string; token?: string; roomId?: string }
  | { kind: 'seated'; seat: number; name: string; token: string; roomId: string }
  | { kind: 'leaving'; seat: number; name: string; token: string; roomId: string };

const OPEN = 1;

/** Watches the room and holds at most one seat in it. Reconnects and re-takes the seat. */
export class StagingClient {
  private _socketPhase: StagingSocketPhase = { kind: 'stopped' };
  private _seatPhase: StagingSeatPhase = { kind: 'watching' };
  private socketGen = 0;
  private _name = '';
  private pendingUpdate: { name?: string; faction?: Faction | 'Random' } | null = null;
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
      this._name = saved.name;
      this._seatPhase = { kind: 'claiming', seat: saved.seat, name: saved.name, token: saved.token, roomId: saved.roomId };
    }
  }

  get seat(): number | null {
    return this._seatPhase.kind === 'watching' ? null : this._seatPhase.seat;
  }

  /** Room ID confirmed by a server `staging_taken` acknowledgment on the current connection. */
  get confirmedRoomId(): string | null {
    return this._seatPhase.kind === 'seated' || this._seatPhase.kind === 'leaving'
      ? this._seatPhase.roomId
      : null;
  }

  get name(): string {
    return this._seatPhase.kind === 'watching' ? this._name : this._seatPhase.name;
  }

  get socketPhase(): StagingSocketPhase['kind'] {
    return this._socketPhase.kind;
  }

  get seatPhase(): StagingSeatPhase['kind'] {
    return this._seatPhase.kind;
  }

  private activeSocket(): SocketLike | null {
    return this._socketPhase.kind === 'connecting' || this._socketPhase.kind === 'open' ? this._socketPhase.socket : null;
  }

  private clearSocketPhase(): SocketLike | null {
    this.socketGen++;
    const prev = this._socketPhase;
    this._socketPhase = { kind: 'stopped' };
    if (prev.kind === 'reconnecting') {
      clearTimeout(prev.timer);
      return null;
    }
    if (prev.kind === 'open') {
      clearInterval(prev.pingTimer);
      return prev.socket;
    }
    if (prev.kind === 'connecting') return prev.socket;
    return null;
  }

  connect() {
    const old = this.clearSocketPhase();
    const gen = this.socketGen;
    const wasLeaving = this._seatPhase.kind === 'leaving';
    if (this._seatPhase.kind === 'leaving' || this._seatPhase.kind === 'seated') {
      const { seat, name, token, roomId } = this._seatPhase;
      this._seatPhase = { kind: 'claiming', seat, name, token, roomId };
    }
    old?.close();
    this.events.connection?.(false);
    if (this.socketGen !== gen) return;
    if (wasLeaving) {
      this.events.leaving?.(false);
      if (this.socketGen !== gen) return;
    }
    const sock = this.factory(this.url);
    if (this.socketGen !== gen) {
      sock.close();
      return;
    }
    this._socketPhase = { kind: 'connecting', socket: sock };
    sock.onopen = () => {
      if (this._socketPhase.kind !== 'connecting' || this._socketPhase.socket !== sock) return;
      const openGen = this.socketGen;
      /** Keeps a guest who is only watching or waiting from looking gone to the host. */
      const pingTimer = setInterval(() => this.send({ type: 'ping' }), 20_000);
      this._socketPhase = { kind: 'open', socket: sock, pingTimer };
      this.send({ type: 'staging_watch', ...(this.host ? { host: true } : {}) });
      if (this.socketGen === openGen && this._seatPhase.kind !== 'watching') {
        this.send(this.takeMessage(this._seatPhase.seat, this._seatPhase.name, this._seatPhase.token));
      }
      if (this.socketGen === openGen && this.pendingUpdate) {
        this.send({ type: 'staging_update', ...this.pendingUpdate });
        this.pendingUpdate = null;
      }
      if (this.socketGen === openGen) this.events.connection?.(true);
    };
    sock.onmessage = (ev) => {
      if (this.activeSocket() === sock) this.receive(String(ev.data));
    };
    sock.onerror = () => {};
    sock.onclose = () => {
      if (this.activeSocket() !== sock) return;
      this.clearSocketPhase();
      const closeGen = this.socketGen;
      if (this._seatPhase.kind === 'leaving' || this._seatPhase.kind === 'seated') {
        const { seat, name, token, roomId } = this._seatPhase;
        this._seatPhase = { kind: 'claiming', seat, name, token, roomId };
      }
      this.events.connection?.(false);
      if (this.socketGen !== closeGen) return;
      this.events.leaving?.(false);
      if (this.socketGen !== closeGen) return;
      const timer = setTimeout(() => {
        if (this.socketGen !== closeGen || this._socketPhase.kind !== 'reconnecting' || this._socketPhase.timer !== timer) return;
        this._socketPhase = { kind: 'stopped' };
        this.connect();
      }, 1000);
      this._socketPhase = { kind: 'reconnecting', timer };
    };
  }

  disconnect() {
    const old = this.clearSocketPhase();
    const gen = this.socketGen;
    this.pendingUpdate = null;
    if (this._seatPhase.kind === 'leaving' || this._seatPhase.kind === 'seated') {
      const { seat, name, token, roomId } = this._seatPhase;
      this._seatPhase = { kind: 'claiming', seat, name, token, roomId };
    }
    old?.close();
    if (this.socketGen === gen) this.events.connection?.(false);
    if (this.socketGen === gen) this.events.leaving?.(false);
  }

  take(seat: number, name: string): boolean {
    // Reject duplicate claims while already claiming, seated, or leaving so a double-click
    // cannot send a second tokenless take and invalidate the first claim's credential.
    if (this._seatPhase.kind !== 'watching') return false;
    this._name = name;
    this._seatPhase = { kind: 'claiming', seat, name };
    this.events.claiming?.(true);
    this.send(this.takeMessage(seat, name));
    return true;
  }

  /** A seat claim; the typed join code rides along (the host ignores it on a rejoin with the seat's own credential). */
  private takeMessage(seat: number, name: string, token?: string): StagingClientMsg {
    const code = joinCodeToSend();
    return { type: 'staging_take', seat, name, token, ...(code ? { code } : {}) };
  }

  update(p: { name?: string; faction?: Faction | 'Random' }) {
    if (p.name !== undefined) {
      this._name = p.name;
      if (this._seatPhase.kind !== 'watching') {
        this._seatPhase = { ...this._seatPhase, name: p.name };
      }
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

  /** Explicitly leave the game room (Back): free any claimed or held seat before closing so
   *  the host is not left with a disconnected reservation, and forget its saved room credential
   *  only when the leave was actually sent (or already in flight). */
  leaveAndDisconnect() {
    if (this._seatPhase.kind === 'leaving' || (this._seatPhase.kind !== 'watching' && this.send({ type: 'staging_leave' }))) {
      this.forget();
    }
    this.disconnect();
  }

  /** Keep ownership until the server acknowledges release; never queue an offline or unconfirmed leave. */
  leave(): boolean {
    if (this._seatPhase.kind !== 'seated') return false;
    if (!this.send({ type: 'staging_leave' })) return false;
    const { seat, name, token, roomId } = this._seatPhase;
    this._seatPhase = { kind: 'leaving', seat, name, token, roomId };
    this.pendingUpdate = null;
    this.events.leaving?.(true);
    return true;
  }

  private remember() {
    if (this._seatPhase.kind === 'watching') return;
    const { seat, name, token, roomId } = this._seatPhase;
    if (token && roomId) {
      rememberSeat({ seat, name, gameId: null, roomId, token, room: this.room });
    }
  }

  private forget() {
    const wasClaiming = this._seatPhase.kind === 'claiming';
    const roomId = this._seatPhase.kind === 'watching' ? undefined : this._seatPhase.roomId;
    if (roomId !== undefined && rememberedSeatFor(this.room)?.roomId === roomId) rememberSeat(null);
    this._seatPhase = { kind: 'watching' };
    this.pendingUpdate = null;
    if (wasClaiming) this.events.claiming?.(false);
    this.events.leaving?.(false);
  }

  private send(msg: StagingClientMsg) {
    const sock = this.activeSocket();
    if (!sock || sock.readyState !== OPEN) return false;
    sock.send(JSON.stringify(msg));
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
      case 'staging': {
        // The faction picker draws a sheet for each of these. Other faults go on to the host's room recovery.
        if (!isFactionList(msg.state?.config?.human_factions)) break;
        const phase = this._seatPhase;
        const missingOccupant = phase.kind === 'seated'
          && isValidStagingSnapshot(msg.state)
          && phase.seat < msg.state.occupants.length
          && msg.state.occupants[phase.seat] === null;
        if (
          (phase.kind !== 'watching' && phase.roomId && phase.roomId !== msg.state.room_id)
          || missingOccupant
        ) {
          this.forget();
        }
        this.events.state?.(msg.state);
        break;
      }
      case 'staging_taken': {
        const wasClaiming = this._seatPhase.kind === 'claiming';
        const name = this.name;
        this._seatPhase = this._seatPhase.kind === 'leaving'
          ? { kind: 'leaving', seat: msg.seat, name, token: msg.token, roomId: msg.room_id }
          : { kind: 'seated', seat: msg.seat, name, token: msg.token, roomId: msg.room_id };
        this.remember();
        if (wasClaiming) this.events.claiming?.(false);
        this.events.taken?.(msg.seat, msg.room_id);
        break;
      }
      case 'staging_left':
        if (this._seatPhase.kind === 'leaving' && this._seatPhase.roomId === msg.room_id) {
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
        if (this._seatPhase.kind === 'leaving') {
          const { seat, name, token, roomId } = this._seatPhase;
          this._seatPhase = { kind: 'seated', seat, name, token, roomId };
        }
        this.events.leaving?.(false);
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
        if (
          msg.code === 'join_code_needed' || msg.code === 'wrong_join_code' ||
          msg.code === 'join_code_busy' || msg.code === 'too_many_codes' ||
          msg.code === 'seat_occupied' || msg.code === 'seat_reserved' ||
          msg.code === 'seat_expired' || msg.code === 'not_open' ||
          (this._seatPhase.kind === 'claiming' && !this._seatPhase.token)
        ) {
          // The claim failed: forget seat, roomId, pendingUpdate, and any stale room credential.
          this.forget();
        }
        this.events.error?.(msg.message, msg.code);
        break;
    }
  }
}
