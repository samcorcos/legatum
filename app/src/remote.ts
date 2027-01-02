// Online play (plans/game-protocol.md): the game runs in the host's browser tab (net/browserHost.ts);
// each player is bound to one human seat and talks to it over a socket: guests through the relay,
// the host through an in-tab connection.
import type { GameClient, QueryResult } from './client';
import { decodeOrders } from './orderDecoding';
import { wrapRelaySocket } from './relaySocket';
import type { StagingState } from './staging';
import type { GuestReadyWorkload, TurnWorkloadSummary } from './turnWorkload';
import type {
  AttackMode,
  AlongsideAttack,
  AssaultMovement,
  BattleForecast,
  CityAssaultForecast,
  CombinedAttackInput,
  CombinedUnitForecast,
  Concession,
  DealSuggestion,
  Faction,
  GameSetup,
  Hex,
  Order,
  OrderError,
  PlayerView,
  SettlementFill,
  SettlementFillRequest,
  TreatyKind,
  TurnResult,
} from './types';

// ---- Protocol ----

export interface SeatStatus {
  seat: number;
  player: number;
  name: string;
  /** Absent in a seated guest's list for an empire it has not met. */
  faction?: Faction;
  connected: boolean;
  reserved?: boolean;
  ready: boolean;
  orders: number;
  /** An AI plays this absent seat's turn. */
  stand_in?: boolean;
}

export interface ServerStatus {
  mode: 'server';
  has_game: boolean;
  turn: number;
  /** Asked for before anyone has a seat, so every empire is named. */
  seats: (SeatStatus & { faction: Faction })[];
  /** The host's own connection (relayed guests always see false). */
  is_local: boolean;
  /** Staging room (plans/game-protocol.md); presence of the field advertises support. */
  staging?: StagingState | null;
  /** The game under way plays "New rules for peoples", so its seats' rules say so. */
  peoples_test?: boolean;
}

export type ClientMsg =
  | { type: 'join'; seat: number; name: string; token: string }
  | { type: 'game_take'; seat: number; code?: string }
  | { type: 'game_release'; seat: number }
  | { type: 'game_remove'; seat: number }
  /** Host only ("One more turn"): resume a won game for every seat. */
  | { type: 'continue_after_victory'; game_id: string }
  | { type: 'end_game'; game_id: string }
  /** `revision` numbers the list; the host's `validation` gives it back. */
  | { type: 'orders'; game_id: string; turn: number; revision: number; orders: Order[] }
  | { type: 'ready'; game_id: string; turn: number; ready: boolean; active_seconds?: number; workload?: TurnWorkloadSummary }
  | { type: 'forecast'; req_id: number; unit: number; target: Hex; mode: AttackMode }
  | { type: 'assault'; req_id: number; unit: number; target: Hex; mode: AttackMode; alongside: AlongsideAttack[]; movement?: AssaultMovement }
  | { type: 'combined_forecast'; req_id: number; turn: number; queue_revision: number; target: Hex; attacks: CombinedAttackInput[]; departing?: number[] }
  /** Aircraft a raze would destroy; sent only when the host's welcome said `raze_aircraft`. */
  | { type: 'raze_aircraft'; req_id: number; city: number; orders: readonly Order[] }
  /** "What would it take?": sent only when the host's welcome said `deal_quotes`. */
  | { type: 'deal_quote'; req_id: number; to: number; kind: TreatyKind; gold_per_turn?: number; resources?: readonly import('./types').ResourceTerm[]; food_per_turn?: number }
  /** Peace settlement answer; sent only when the host's welcome said `settlement_quotes`. */
  | { type: 'settlement_answer'; req_id: number; to: number; cities: number[]; concession?: Concession | null }
  /** Peace payment fill; sent only when the host's welcome said `settlement_quotes`. */
  | { type: 'settlement_fill'; req_id: number; request: SettlementFillRequest }
  | { type: 'ping' }
  /** Pause or resume for everyone; sent only when the host's welcome said `pause`. */
  | { type: 'pause'; game_id: string; paused: boolean }
  /** Team map ping; sent only when the host's welcome said `map_pings`. */
  | { type: 'map_ping'; hex: Hex }
  /** Eliminated-team observer perspective switch (`null` = full map, `number` = empire fog view). */
  | { type: 'observer_perspective'; perspective: number | null };

// On the wire the turn number names the following planning view.
type WireTurn = Pick<TurnResult, 'turn' | 'events' | 'hash' | 'finished' | 'winner'>;

function resolvedTurn({ turn, events, hash, finished, winner }: WireTurn): TurnResult {
  return { turn: turn - 1, events, hash, finished, winner };
}

export type ServerMsg =
  | { type: 'seat_token'; seat: number; game_id: string; token: string }
  | { type: 'welcome'; seat: number; game_id: string; orders: Order[]; last_turn?: WireTurn; map_pings?: boolean; deal_quotes?: boolean; deal_quote_gpt?: boolean; deal_quote_trade?: boolean; deal_quote_teammates?: boolean; observer_perspectives?: boolean; combined_forecast?: boolean; raze_aircraft?: boolean; pause?: boolean; settlement_quotes?: boolean }
  | { type: 'view'; view: PlayerView; observer?: boolean; perspective?: number | null }
  | { type: 'seats'; seats: SeatStatus[]; turn_seconds_left?: number | null; paused_by?: string | null }
  /** An older host leaves `revision` out. It answers every list in turn. */
  | { type: 'validation'; revision?: number; errors: OrderError[] }
  | ({ type: 'turn' } & WireTurn)
  | { type: 'forecast'; req_id: number; forecast: BattleForecast | null }
  | { type: 'assault'; req_id: number; assault: CityAssaultForecast | null }
  | { type: 'combined_forecast'; req_id: number; turn: number; queue_revision: number; forecast: CombinedUnitForecast | null }
  | { type: 'raze_aircraft'; req_id: number; lost: number[] | null }
  | { type: 'deal_quote'; req_id: number; quote: DealSuggestion }
  | { type: 'settlement_answer'; req_id: number; answer: boolean | null }
  | { type: 'settlement_fill'; req_id: number; fill: SettlementFill | null }
  | { type: 'error'; code?: string; message: string }
  | { type: 'pong' }
  | { type: 'map_ping'; from: number; hex: Hex; turn: number };

// ---- HTTP ----

export type FetchLike = (input: string, init?: { method?: string; body?: string; headers?: Record<string, string>; signal?: AbortSignal }) => Promise<{
  ok: boolean;
  status: number;
  text(): Promise<string>;
}>;

// ---- Where the game is ----
// Hosting: the game runs in this tab, and the host's UI reaches it through a local endpoint (status and admin
// calls, and an in-tab socket). Joining: a guest points at a room on the relay, e.g.
// `https://relay.example/rooms/abc`; status then comes from `<base>/api/status` and the socket from `<base>/ws`.
// Neither: there is no online game, and the UI runs locally via WASM.

/** The in-tab host, seen from the host's own UI. */
export interface LocalEndpoint {
  fetch: FetchLike;
  socket(): SocketLike;
}

let localEndpoint: LocalEndpoint | null = null;

export function setLocalEndpoint(endpoint: LocalEndpoint | null) {
  localEndpoint = endpoint;
}

/** This tab is hosting an online game. */
export function hostingHere(): boolean {
  return localEndpoint !== null;
}

let serverBaseUrl = '';

// ---- Join code (a guest's side) ----
// The code the player typed for a locked game. It rides on seat claims only, lives in memory, and is
// forgotten when the player leaves; a seat the guest already holds is rejoined with its own credential.

let typedJoinCode = '';

export function setJoinCode(code: string) {
  typedJoinCode = code.trim();
}

/** The typed join code, or undefined when none (so the field is left out of the message). */
export function joinCodeToSend(): string | undefined {
  return typedJoinCode ? typedJoinCode.slice(0, 32) : undefined;
}

/** Error codes after which this connection must not retry by itself: the player acts first. */
export const GIVE_UP_CODES: ReadonlySet<string> = new Set(['join_code_needed', 'wrong_join_code', 'join_code_busy', 'too_many_codes', 'removed']);

export function setServerBase(base: string) {
  serverBaseUrl = base.replace(/\/+$/, '');
}

/** The room URL a guest is connected through; '' when not a guest. */
export function serverBase(): string {
  return serverBaseUrl;
}

/** The socket URL for a room base. https becomes wss. */
export function wsUrlFor(base: string): string {
  return `${base.replace(/^http/i, 'ws')}/ws`;
}

/** The room base URL for a socket URL; in-tab hosts use `/ws` and have no relay room. */
export function roomOfWsUrl(url: string): string {
  return url.replace(/\/ws$/, '').replace(/^ws/i, 'http');
}

/** Status and admin calls: the in-tab host's when hosting, else the network. */
export const apiFetch: FetchLike = (input, init) => (localEndpoint ? localEndpoint.fetch(input, init) : fetch(input, init));

/** GET /api/status of the online game; null when there is none (the UI then runs locally via WASM). */
export async function fetchStatus(base: string = serverBase(), fetchImpl: FetchLike = apiFetch, timeoutMs = 2000): Promise<ServerStatus | null> {
  if (!base && !localEndpoint) return null;
  const ctl = typeof AbortController !== 'undefined' ? new AbortController() : null;
  const timer = ctl ? setTimeout(() => ctl.abort(), timeoutMs) : null;
  try {
    const res = await fetchImpl(`${base}/api/status`, { signal: ctl?.signal });
    if (!res.ok) return null;
    const body = JSON.parse(await res.text());
    return body && body.mode === 'server' ? (body as ServerStatus) : null;
  } catch {
    // Unreachable or not a game: local mode.
    return null;
  } finally {
    if (timer) clearTimeout(timer);
  }
}

export async function hostGame(setup: GameSetup, base: string = serverBase(), fetchImpl: FetchLike = apiFetch): Promise<ServerStatus> {
  const res = await fetchImpl(`${base}/api/game`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(setup),
  });
  const text = await res.text();
  if (!res.ok) throw new Error(text || `Server refused the new game (${res.status})`);
  return JSON.parse(text) as ServerStatus;
}
// ---- Socket ----

/** The subset of WebSocket the client uses, so tests can pass a fake. */
export interface SocketLike {
  readonly readyState: number;
  send(data: string): void;
  close(): void;
  onopen: ((ev: unknown) => void) | null;
  onmessage: ((ev: { data: unknown }) => void) | null;
  onclose: ((ev: unknown) => void) | null;
  onerror: ((ev: unknown) => void) | null;
}

export type SocketFactory = (url: string) => SocketLike;

/** `taken`: another window joined this seat; we stop reconnecting until the player chooses to rejoin. */
/** Relay close codes (infra/relay/src/shared.ts): 1013 = too many connections from this address to this game, 4029 = sending too fast. */
const CLOSE_TOO_MANY_FROM_ADDRESS = 1013;
const CLOSE_TOO_FAST = 4029;
const TOO_FAST_PAUSE_MS = 30_000;
export const MSG_TOO_MANY_WINDOWS = 'Too many people on your internet connection have joined this game. Close any extra windows, then join again.';
export const MSG_TOO_FAST = 'You are sending too much, too fast. Pausing for 30 seconds, then reconnecting.';
export const MSG_STILL_TOO_FAST = 'You are still sending too much, too fast. Wait a minute, then join again.';

export type ConnState = 'connecting' | 'open' | 'reconnecting' | 'closed' | 'taken';

export interface RemoteViewMeta {
  sameGame: boolean;
  observer: boolean;
  perspective: number | null;
}

export interface RemoteEvents {
  /** `resetOrders` also covers a game/turn change missed while disconnected, without a turn report. */
  view(view: PlayerView, turn: TurnResult | null, resetOrders: boolean, meta?: RemoteViewMeta): void;
  seats(seats: SeatStatus[], secondsLeft?: number | null, pausedBy?: string | null): void;
  validation(errors: OrderError[], orders?: Order[]): void;
  /**
   * Every verdict with the list it is about, even one a newer list has already replaced. Comes before `validation`.
   * `next`: no verdict on another list between this one and the last was lost. `latest`: no newer list was sent.
   */
  judged(errors: OrderError[], orders: Order[], next: boolean, latest: boolean): void;
  /** A forecast reply arrived (the cache changed). */
  forecast(): void;
  connection(state: ConnState): void;
  /** A teammate pinged a tile. */
  ping(from: number, hex: Hex, turn: number): void;
  error(message: string, code?: string): void;
}

// The key keeps its pre-online name so seat credentials saved by older builds still load.
const SEAT_KEY = 'legatum.lan.seat';

export interface RememberedSeat {
  seat: number;
  name: string;
  gameId: string | null;
  token?: string;
  /** The relay room base URL this credential belongs to; '' for this tab's own hosted game. */
  room?: string;
  roomId?: string;
  autoJoin?: boolean;
}

// Per tab (sessionStorage): survives reloads, but a new tab starts fresh instead of stealing the
// seat from the first one.
export function rememberedSeat(): RememberedSeat | null {
  try {
    const raw = globalThis.sessionStorage?.getItem(SEAT_KEY);
    return raw ? (JSON.parse(raw) as RememberedSeat) : null;
  } catch {
    return null;
  }
}

export function rememberedSeatFor(room: string): RememberedSeat | null {
  const saved = rememberedSeat();
  return saved && (saved.room ?? '') === room ? saved : null;
}

export function rememberSeat(s: RememberedSeat | null) {
  try {
    if (s) globalThis.sessionStorage?.setItem(SEAT_KEY, JSON.stringify(s));
    else globalThis.sessionStorage?.removeItem(SEAT_KEY);
  } catch {
    // best effort
  }
  // A game seat is also kept on this device, so a player whose computer restarted can take it back
  // from the game list without the host opening it. It is only offered, never joined automatically.
  if (s?.token && !s.roomId && s.room) keepSeat({ room: s.room, seat: s.seat, name: s.name, token: s.token });
}

const KEPT_KEY = 'legatum.online.kept-seat';

/** The last online game seat this device held, kept across restarts (localStorage). */
export interface KeptSeat {
  room: string;
  seat: number;
  name: string;
  token: string;
}

function keepSeat(k: KeptSeat) {
  try {
    globalThis.localStorage?.setItem(KEPT_KEY, JSON.stringify(k));
  } catch {
    // best effort: the host can still open the seat
  }
}

/** Forget a seat the host no longer accepts, unless another tab has since kept a newer one. */
function forgetKeptSeat(room: string, token: string | null) {
  if (!token || keptSeat(room)?.token !== token) return;
  try {
    globalThis.localStorage?.removeItem(KEPT_KEY);
  } catch {
    // best effort: the host refuses the seat again
  }
}

/** This device's kept seat in the game at `room`, if any. */
export function keptSeat(room: string): KeptSeat | null {
  try {
    const raw = globalThis.localStorage?.getItem(KEPT_KEY);
    const k = raw ? (JSON.parse(raw) as KeptSeat) : null;
    return k && room && k.room === room && typeof k.token === 'string' ? k : null;
  } catch {
    return null;
  }
}

const ROOM_KEY = 'legatum.online.room';

/** The room a guest tab joined (per tab, like its seat), so a reload goes back to it. */
export function rememberedRoom(): string | null {
  try {
    return globalThis.sessionStorage?.getItem(ROOM_KEY) || null;
  } catch {
    return null;
  }
}

export function rememberRoom(base: string | null) {
  try {
    if (base) globalThis.sessionStorage?.setItem(ROOM_KEY, base);
    else globalThis.sessionStorage?.removeItem(ROOM_KEY);
  } catch {
    // best effort: a reload then starts at the title
  }
}

export function defaultWsUrl(): string {

  return wsUrlFor(serverBase());
}

/** The host's in-tab connection when hosting; otherwise a relay socket that also reassembles large messages. */
export function defaultSocketFactory(url: string): SocketLike {
  if (localEndpoint) return localEndpoint.socket();
  return wrapRelaySocket(new WebSocket(url) as unknown as SocketLike);
}

/** The room the socket actually reaches; the default factory routes to this tab's host when present. */
export function socketRoom(url: string, factory: SocketFactory): string {
  return factory === defaultSocketFactory && hostingHere() ? '' : roomOfWsUrl(url);
}

const OPEN = 1;
/** How long "What would it take?" waits for the host before giving up. */
const DEAL_QUOTE_TIMEOUT_MS = 8000;
/** How long we wait for the follow-up `view` after a `turn` message before reconnecting to resync. */
export const TURN_VIEW_TIMEOUT_MS = 10_000;

/** Explicit protocol/handshake phase for RemoteClient. */
export type RemotePhase =
  | { kind: 'closed' }
  | { kind: 'claiming'; socket: SocketLike; attempts: number }
  | { kind: 'joining'; socket: SocketLike; attempts: number }
  | { kind: 'awaiting-view'; socket: SocketLike; welcomeOrders: Order[]; report?: WireTurn; reconnecting: boolean; resync: boolean }
  | { kind: 'open'; socket: SocketLike }
  | { kind: 'turn-pending-view'; socket: SocketLike; pendingTurn: TurnResult; timer: ReturnType<typeof setTimeout> }
  | { kind: 'reconnecting'; attempts: number; timer: ReturnType<typeof setTimeout> }
  | { kind: 'rate-limited'; attempts: number; timer: ReturnType<typeof setTimeout> }
  | { kind: 'taken' };

/** Shared per-turn cache, timeout and retry helper for read-only host queries (`settlement_answer`, `settlement_fill`). */
class RemoteQueryCache<T> {
  private entries = new Map<string, { status: 'done'; value: T } | { status: 'asking'; reqId: number; timer: ReturnType<typeof setTimeout> } | { status: 'no_reply' }>();
  private inFlight = new Map<number, string>();

  constructor(
    private readonly timers: { set: (f: () => void, ms: number) => ReturnType<typeof setTimeout>; clear: (t: ReturnType<typeof setTimeout>) => void },
    private readonly timeoutMs: number,
    private readonly onUpdate: () => void,
  ) {}

  query(key: string, nextId: () => number, send: (reqId: number) => boolean, retry = false): QueryResult<T> {
    const existing = this.entries.get(key);
    if (existing) {
      if (existing.status === 'no_reply' && retry) {
        this.entries.delete(key);
      } else if (existing.status === 'done') {
        return { status: 'done', value: existing.value };
      } else {
        return { status: existing.status };
      }
    }
    const reqId = nextId();
    if (!send(reqId)) return { status: 'no_reply' };
    const timer = this.timers.set(() => {
      if (this.inFlight.get(reqId) !== key) return;
      this.inFlight.delete(reqId);
      this.entries.set(key, { status: 'no_reply' });
      this.onUpdate();
    }, this.timeoutMs);
    this.inFlight.set(reqId, key);
    this.entries.set(key, { status: 'asking', reqId, timer });
    return { status: 'asking' };
  }

  resolve(reqId: number, value: T): boolean {
    const key = this.inFlight.get(reqId);
    if (key === undefined) return false;
    this.inFlight.delete(reqId);
    const prev = this.entries.get(key);
    if (prev?.status === 'asking') this.timers.clear(prev.timer);
    this.entries.set(key, { status: 'done', value });
    this.onUpdate();
    return true;
  }

  clear(notify = false) {
    const had = this.entries.size > 0 || this.inFlight.size > 0;
    for (const entry of this.entries.values()) {
      if (entry.status === 'asking') this.timers.clear(entry.timer);
    }
    this.entries.clear();
    this.inFlight.clear();
    if (notify && had) this.onUpdate();
  }
}

/**
 * GameClient over the online game protocol. Views are cached from `view` messages; validation and
 * forecasts arrive asynchronously (validate() returns the latest known errors, forecast()
 * returns a cached reply and requests missing ones). Turns resolve on the server when every
 * human seat is Ready, so endTurn() is replaced by setReady().
 */
export class RemoteClient implements GameClient {
  readonly kind = 'remote' as const;
  seat: number;
  name: string;
  gameId: string | null = null;
  token: string | null = null;
  state: ConnState = 'connecting';
  seatsStatus: SeatStatus[] = [];
  lastTurn: TurnResult | null = null;

  private _phase: RemotePhase = { kind: 'closed' };
  private cachedView: PlayerView | null = null;
  private viewGameId: string | null = null;
  private errors: OrderError[] = [];
  private orders: Order[] = [];
  private sentOrders: string | null = null;
  /**
   * The lists sent since the last verdict, oldest first. Keeping each one stops feedback from celebrating
   * a newer Buy on an older reply. `waiting` is false once its connection is gone.
   */
  private unjudged: { revision: number; orders: Order[]; waiting: boolean }[] = [];
  private revision = 0;
  /** An error came while lists waited. It may have been the answer to one of them: only a revision can tell. */
  private unsure = false;
  /** How many times in a row Ready gave up waiting for the host's answer. */
  unanswered = 0;
  private unsentOrders: Order[] | null = null;
  /** What the host held when this connection joined. Its verdict on it may have been lost. */
  private heldOrders: Order[] = [];
  private forecasts = new Map<string, BattleForecast | null>();
  private forecastReq = new Map<number, string>();
  private assaults = new Map<string, CityAssaultForecast | null>();
  private assaultReq = new Map<number, string>();
  private combinedForecasts = new Map<string, CombinedUnitForecast | null>();
  private combinedReq = new Map<number, { key: string; turn: number; queue_revision: number }>();
  private combinedQueueRev = 0;
  private razeLosses = new Map<string, number[] | null>();
  private razeReq = new Map<number, string>();
  private nextReq = 1;
  /** Monotonic lifecycle generation to detect synchronous disconnect/restart inside callbacks. */
  private gen = 0;
  /** The one pause-and-retry after the relay closed this socket for sending too fast has been used. */
  private rateRetried = false;
  private pingTimer: ReturnType<typeof setInterval> | null = null;
  private listeners: Partial<RemoteEvents> = {};
  private readonly room: string;
  /** The host said it relays map pings (hosts from before pings never say so). */
  private hostPings = false;
  /** The host said it answers "What would it take?" (`deal_quote`). */
  private hostDealQuotes = false;
  /** The host's quote counts an offer's Gold a turn (`deal_quote_gpt`). */
  private hostDealQuoteGpt = false;
  private hostDealQuoteTrade = false;
  private hostDealQuoteTeammates = false;
  /** The host supports `observer_perspective` for eliminated-team seats. */
  private hostObserverPerspectives = false;
  /** The host answers `combined_forecast` requests (omitted on older hosts). */
  private hostCombinedForecast = false;
  /** The host answers `raze_aircraft` requests (omitted on older hosts). */
  private hostRazeAircraft = false;
  /** The host takes `pause` (omitted on older hosts). */
  private hostPause = false;
  /** The host answers `settlement_answer` and `settlement_fill` (omitted on older hosts). */
  private hostSettlementQuotes = false;
  /** The host unlocked full-map observer mode for this seat on the latest `view`. */
  private observerUnlocked = false;
  private dealQuotes = new Map<number, { resolve: (q: DealSuggestion) => void; reject: (e: Error) => void; timer: ReturnType<typeof setTimeout> }>();
  private readonly settlementAnswers: RemoteQueryCache<boolean | null>;
  private readonly settlementFills: RemoteQueryCache<SettlementFill | null>;

  constructor(
    seat: number,
    name: string,
    private readonly url: string = defaultWsUrl(),
    private readonly factory: SocketFactory = defaultSocketFactory,
    // Wrapped: calling the browser's setTimeout as a method of another object throws "Illegal invocation".
    private readonly timers = {
      set: (f: () => void, ms: number) => setTimeout(f, ms),
      clear: (t: ReturnType<typeof setTimeout>) => clearTimeout(t),
      every: (f: () => void, ms: number) => setInterval(f, ms),
      stop: (t: ReturnType<typeof setInterval>) => clearInterval(t),
    },
  ) {
    this.seat = seat;
    this.name = name;
    this.room = socketRoom(this.url, this.factory);
    this.settlementAnswers = new RemoteQueryCache(this.timers, DEAL_QUOTE_TIMEOUT_MS, () => this.listeners.forecast?.());
    this.settlementFills = new RemoteQueryCache(this.timers, DEAL_QUOTE_TIMEOUT_MS, () => this.listeners.forecast?.());
    const saved = rememberedSeatFor(this.room);
    if (saved?.seat === seat && !saved.roomId) this.token = saved.token ?? null;
  }

  /** Current protocol/handshake phase. */
  get phase(): RemotePhase['kind'] {
    return this._phase.kind;
  }

  on(l: Partial<RemoteEvents>) {
    this.listeners = { ...this.listeners, ...l };
  }

  connect() {
    this.restart(!this.token);
  }

  /**
   * After a takeover, join again (this takes the seat back from the other window). On a connection that is open but
   * silent, start a new one: the host may never have had the orders it has not answered, so they go again.
   */
  rejoin() {
    if (this.state === 'open' && this.unjudged.some((l) => l.waiting)) this.unsentOrders = this.orders;
    this.restart(!this.token);
  }

  /** Explicit host reassignment after credential rejection; the server enforces loopback. */
  reclaimSeat() {
    this.restart(true);
  }

  /** Current active socket owned by the active phase (setter kept for test harnesses that inject a socket directly). */
  private get socket(): SocketLike | null {
    switch (this._phase.kind) {
      case 'claiming':
      case 'joining':
      case 'awaiting-view':
      case 'open':
      case 'turn-pending-view':
        return this._phase.socket;
      default:
        return null;
    }
  }

  private set socket(sock: SocketLike | null) {
    this.clearPhaseTimer(this._phase);
    this._phase = sock ? { kind: 'open', socket: sock } : { kind: 'closed' };
  }

  private clearPhaseTimer(p: RemotePhase) {
    if (p.kind === 'reconnecting' || p.kind === 'rate-limited' || p.kind === 'turn-pending-view') {
      this.timers.clear(p.timer);
    }
  }

  private stopPing() {
    if (this.pingTimer !== null) {
      this.timers.stop(this.pingTimer);
      this.pingTimer = null;
    }
  }

  private detachAll() {
    this.gen++;
    this.stopPing();
    const old = this.socket;
    this.clearPhaseTimer(this._phase);
    this._phase = { kind: 'closed' }; // its onclose is then ignored
    old?.close();
  }

  private restart(takeSeat: boolean) {
    this.detachAll();
    this.rateRetried = false;
    this.open(takeSeat, 0);
  }

  /** One-shot host action; never replay a release after a reconnect. */
  releaseSeat(seat: number): boolean {
    return this.state === 'open' && this.send({ type: 'game_release', seat });
  }

  /** One-shot host action ("One more turn"): resume the won game for every seat. The host refuses it from a guest. */
  continueGame(): boolean {
    return this.state === 'open' && this.gameId !== null && this.send({ type: 'continue_after_victory', game_id: this.gameId });
  }

  /** One-shot host action ("End the game for everyone"): every seat sees the game report. The host refuses it from a guest. */
  endGame(): boolean {
    return this.state === 'open' && this.gameId !== null && this.send({ type: 'end_game', game_id: this.gameId });
  }

  /** One-shot host action: take a remote player out of a seat and keep it closed. */
  removeSeat(seat: number): boolean {
    return this.state === 'open' && this.send({ type: 'game_remove', seat });
  }

  /** Whether this eliminated-team seat can ask the host to switch observer perspective now. */
  canSwitchObserverPerspective(): boolean {
    return this.state === 'open' && this.hostObserverPerspectives && this.observerUnlocked;
  }

  /** Switch observer perspective on the host (`null` = full-map omniscient view, `number` = empire fog view). */
  setObserverPerspective(perspective: number | null): boolean {
    return this.canSwitchObserverPerspective() && this.send({ type: 'observer_perspective', perspective });
  }

  /** Stop reconnecting; an explicit leave retains the credential for a manual rejoin. */
  disconnect(leave = true) {
    this.detachAll();
    this.setState('closed');
    if (leave) {
      const saved = rememberedSeat();
      if (saved?.seat === this.seat && saved.token === this.token && (saved.room ?? '') === this.room) rememberSeat({ ...saved, autoJoin: false });
      else if (!saved?.token) rememberSeat(null);
    }
  }

  private setState(s: ConnState) {
    this.state = s;
    if (s !== 'open') {
      this.dropDealQuotes();
      this.settlementAnswers.clear(true);
      this.settlementFills.clear(true);
    }
    this.listeners.connection?.(s);
  }

  private open(takeSeat = false, attempts = 0) {
    this.clearPhaseTimer(this._phase);
    const gen = ++this.gen;
    this.sentOrders = null;
    this.setState(attempts === 0 ? 'connecting' : 'reconnecting');
    if (this.gen !== gen) return;
    let sock: SocketLike;
    try {
      sock = this.factory(this.url);
    } catch (e) {
      if (this.gen !== gen) return;
      this._phase = { kind: 'closed' };
      this.listeners.error?.(String(e));
      if (this.gen === gen) this.scheduleReconnect(attempts);
      return;
    }
    if (this.gen !== gen) {
      sock.close();
      return;
    }
    this._phase = takeSeat
      ? { kind: 'claiming', socket: sock, attempts }
      : { kind: 'joining', socket: sock, attempts };
    sock.onopen = () => {
      if (this.socket !== sock) return;
      if (this._phase.kind === 'claiming') {
        this.send({ type: 'game_take', seat: this.seat, ...(joinCodeToSend() ? { code: joinCodeToSend() } : {}) });
      } else if (this._phase.kind === 'joining') {
        if (this.token) {
          this.send({ type: 'join', seat: this.seat, name: this.name, token: this.token });
        } else {
          // Close cleanly instead of leaving a zombie connecting/reconnecting socket.
          this.stopPing();
          this._phase = { kind: 'closed' };
          const closeGen = ++this.gen;
          sock.close();
          this.listeners.error?.('The seat claim was interrupted. Join again to retry.');
          if (this.gen === closeGen) this.setState('closed');
        }
      }
    };
    sock.onmessage = (ev) => this.receive(String(ev.data), sock);
    sock.onerror = () => {
      // onclose follows; reconnect happens there.
    };
    sock.onclose = (ev) => {
      if (this.socket !== sock) return;
      const prev = this._phase;
      const currentAttempts = prev.kind === 'claiming' || prev.kind === 'joining' ? prev.attempts : 0;
      this.clearPhaseTimer(prev);
      this.stopPing();
      this._phase = { kind: 'closed' };
      const closeGen = ++this.gen;
      const { code, reason } = ev as { code?: number; reason?: string };
      if (code === CLOSE_TOO_MANY_FROM_ADDRESS && /too many connections/i.test(reason ?? '')) {
        // Retrying cannot help until one of this connection's other windows leaves.
        this.listeners.error?.(MSG_TOO_MANY_WINDOWS, 'too_many_connections');
        if (this.gen === closeGen) this.setState('closed');
        return;
      }
      if (code === CLOSE_TOO_FAST) {
        if (this.rateRetried) {
          this.listeners.error?.(MSG_STILL_TOO_FAST, 'too_fast');
          if (this.gen === closeGen) this.setState('closed');
          return;
        }
        this.rateRetried = true;
        this.listeners.error?.(MSG_TOO_FAST, 'too_fast');
        if (this.gen === closeGen) this.scheduleReconnect(currentAttempts, TOO_FAST_PAUSE_MS, 'rate-limited');
        return;
      }
      this.scheduleReconnect(currentAttempts);
    };
  }

  /** Exponential backoff: 0.5 s, 1 s, 2 s, … capped at 8 s. */
  backoffMs(attempt: number): number {
    return Math.min(8000, 500 * 2 ** Math.max(0, attempt - 1));
  }

  private scheduleReconnect(prevAttempts: number, delayMs?: number, kind: 'reconnecting' | 'rate-limited' = 'reconnecting') {
    const gen = ++this.gen;
    const attempts = prevAttempts + 1;
    const timer = this.timers.set(() => {
      if (this.gen !== gen || this._phase.kind !== kind || this._phase.timer !== timer) return;
      this._phase = { kind: 'closed' };
      this.open(false, attempts);
    }, delayMs ?? this.backoffMs(attempts));
    this._phase = { kind, attempts, timer };
    this.setState('reconnecting');
  }

  private send(msg: ClientMsg): boolean {
    const sock = this.socket;
    if (!sock || sock.readyState !== OPEN) return false;
    sock.send(JSON.stringify(msg));
    return true;
  }

  private receive(raw: string, sock: SocketLike) {
    if (sock !== this.socket) return;
    let msg: ServerMsg;
    try {
      msg = JSON.parse(raw) as ServerMsg;
    } catch {
      return;
    }
    switch (msg.type) {
      case 'seat_token':
        this.seat = msg.seat;
        this.token = msg.token;
        this.gameId = msg.game_id;
        rememberSeat({ seat: this.seat, name: this.name, gameId: this.gameId, token: msg.token, room: this.room });
        if (this._phase.kind === 'claiming') {
          this._phase = { kind: 'joining', socket: sock, attempts: this._phase.attempts };
        }
        this.send({ type: 'join', seat: this.seat, name: this.name, token: msg.token });
        break;
      case 'welcome': {
        for (const list of this.unjudged) list.waiting = false;
        this.unsure = false;
        this.unanswered = 0;
        this.seat = msg.seat;
        this.gameId = msg.game_id;
        this.hostPings = msg.map_pings === true;
        this.hostDealQuotes = msg.deal_quotes === true;
        this.hostDealQuoteGpt = msg.deal_quote_gpt === true;
        this.hostDealQuoteTrade = msg.deal_quote_trade === true;
        this.hostDealQuoteTeammates = msg.deal_quote_teammates === true;
        this.hostObserverPerspectives = msg.observer_perspectives === true;
        this.hostCombinedForecast = msg.combined_forecast === true;
        this.hostRazeAircraft = msg.raze_aircraft === true;
        this.hostPause = msg.pause === true;
        this.hostSettlementQuotes = msg.settlement_quotes === true;
        this.observerUnlocked = false;
        const prev = this._phase;
        this.clearPhaseTimer(prev);
        const resync = prev.kind === 'claiming' || prev.kind === 'joining' || (prev.kind === 'awaiting-view' && prev.resync);
        const reconnecting = prev.kind === 'claiming' || prev.kind === 'joining'
          ? prev.attempts > 0
          : prev.kind === 'awaiting-view'
            ? prev.reconnecting
            : false;
        // Restore the server snapshot with the following view, before enabling Ready.
        this._phase = { kind: 'awaiting-view', socket: sock, welcomeOrders: decodeOrders(msg.orders), report: msg.last_turn, reconnecting, resync };
        rememberSeat({ seat: this.seat, name: this.name, gameId: this.gameId, token: this.token ?? undefined, room: this.room });
        this.stopPing();
        this.pingTimer = this.timers.every(() => this.send({ type: 'ping' }), 20000);
        break;
      }
      case 'view': {
        this.rateRetried = false;
        if (this._phase.kind === 'claiming' || this._phase.kind === 'joining') break;
        const prev = this._phase;
        const turn = prev.kind === 'turn-pending-view' ? prev.pendingTurn : null;
        if (prev.kind === 'turn-pending-view') this.timers.clear(prev.timer);
        const resync = prev.kind === 'awaiting-view' && prev.resync;
        const welcomeOrders = prev.kind === 'awaiting-view' ? prev.welcomeOrders : null;
        const sameGame = this.viewGameId !== null && this.viewGameId === this.gameId;
        const resetOrders = !this.cachedView || !sameGame || this.cachedView.turn !== msg.view.turn;
        // The host ended the game on this same turn: there is nothing left to order.
        const ended = !!msg.view.ended_early && !this.cachedView?.ended_early;
        this.cachedView = msg.view;
        this.viewGameId = this.gameId;
        this.observerUnlocked = msg.observer === true;
        const meta: RemoteViewMeta = { sameGame, observer: this.observerUnlocked, perspective: msg.perspective ?? null };
        this.forecasts.clear();
        this.forecastReq.clear();
        this.assaults.clear();
        this.assaultReq.clear();
        this.combinedForecasts.clear();
        this.combinedReq.clear();
        this.razeLosses.clear();
        this.razeReq.clear();
        this.settlementAnswers.clear();
        this.settlementFills.clear();
        if (resetOrders) this.combinedQueueRev = 0;
        if (resync && !ended) {
          // Only deliberate unsent edits for this same game/turn can replace the snapshot.
          // A reload has no such draft; previously sent orders are never blindly replayed.
          this.orders = !resetOrders && this.unsentOrders !== null ? this.unsentOrders : welcomeOrders!;
          this.sentOrders = JSON.stringify(welcomeOrders);
          this.heldOrders = welcomeOrders!;
          if (resetOrders) this.unsentOrders = null;
        } else if (resetOrders || ended) {
          this.orders = [];
          this.sentOrders = '[]';
          this.unsentOrders = null;
          this.heldOrders = [];
        }
        // Lists sent for the turn that resolved get no reply: the host drops a past turn's frame.
        if (resetOrders || ended) { this.unjudged = []; this.unsure = false; this.unanswered = 0; }
        if (resync || resetOrders || ended) this.errors = [];
        if (resetOrders && !turn) {
          const report = prev.kind === 'awaiting-view' ? prev.report : undefined;
          this.lastTurn = report?.turn === msg.view.turn ? resolvedTurn(report) : null;
        }
        if (!resync) this._phase = { kind: 'open', socket: sock };
        const viewGen = this.gen;
        this.listeners.view?.(msg.view, turn, resetOrders, meta);
        if (resync && this.gen === viewGen && this.socket === sock) {
          this._phase = { kind: 'open', socket: sock };
          // The UI now shows exactly the pending list that Ready will use.
          this.setState('open');
          if (this.gen === viewGen && this.socket === sock) this.pushOrders();
        }
        break;
      }
      case 'turn': {
        if (this._phase.kind !== 'open' && this._phase.kind !== 'turn-pending-view') break;
        this.clearPhaseTimer(this._phase);
        const pendingTurn = resolvedTurn(msg);
        this.lastTurn = pendingTurn;
        const timer = this.timers.set(() => {
          if (this._phase.kind !== 'turn-pending-view' || this._phase.socket !== sock || this._phase.timer !== timer) return;
          // Guard against a dropped/missing view after turn permanently deadlocking orders & Ready:
          // close the stalled socket and resync via reconnect.
          this.stopPing();
          this._phase = { kind: 'closed' };
          const watchdogGen = ++this.gen;
          sock.close();
          if (this.gen === watchdogGen) this.scheduleReconnect(0);
        }, TURN_VIEW_TIMEOUT_MS);
        this._phase = { kind: 'turn-pending-view', socket: sock, pendingTurn, timer };
        break;
      }
      case 'seats':
        this.seatsStatus = msg.seats;
        this.listeners.seats?.(msg.seats, msg.turn_seconds_left, msg.paused_by);
        break;
      case 'validation': {
        // An older host's answer that could be about any of several lists. Reconnecting settles it.
        if (msg.revision === undefined && this.unsure && this.unjudged.filter((l) => l.waiting).length > 1) break;
        const at = this.unjudged.findIndex((l) => (msg.revision === undefined ? l.waiting : l.revision === msg.revision));
        // A repeat, or older than an answer already here.
        if (at < 0 && msg.revision !== undefined) break;
        const validated = this.unjudged[at]?.orders;
        if (validated) {
          const json = JSON.stringify(validated);
          const next = this.unjudged.slice(0, at).every((l) => JSON.stringify(l.orders) === json);
          this.unjudged = this.unjudged.slice(at + 1);
          this.unsure &&= this.unjudged.length > 0;
          this.unanswered = 0;
          this.listeners.judged?.(msg.errors, validated, next, this.unjudged.length === 0);
          // A newer order list was sent: drop the superseded reply even if its payload matches a
          // later resubmission (e.g. Declare -> Undo -> Redeclare).
          if (this.unjudged.length > 0) break;
        }
        this.errors = msg.errors;
        this.listeners.validation?.(msg.errors, validated);
        break;
      }
      case 'forecast': {
        const key = this.forecastReq.get(msg.req_id);
        if (key === undefined) break;
        this.forecastReq.delete(msg.req_id);
        this.forecasts.set(key, msg.forecast);
        this.listeners.forecast?.();
        break;
      }
      case 'assault': {
        const key = this.assaultReq.get(msg.req_id);
        if (key === undefined) break;
        this.assaultReq.delete(msg.req_id);
        this.assaults.set(key, msg.assault);
        this.listeners.forecast?.();
        break;
      }
      case 'combined_forecast': {
        const pending = this.combinedReq.get(msg.req_id);
        if (!pending) break;
        this.combinedReq.delete(msg.req_id);
        // Drop stale replies from an earlier turn or superseded order queue revision.
        const currentTurn = this.cachedView?.turn ?? 0;
        if (msg.turn !== currentTurn || msg.turn !== pending.turn) break;
        if (msg.queue_revision < this.combinedQueueRev || msg.queue_revision !== pending.queue_revision) break;
        this.combinedForecasts.set(pending.key, msg.forecast);
        this.listeners.forecast?.();
        break;
      }
      case 'raze_aircraft': {
        const key = this.razeReq.get(msg.req_id);
        if (key === undefined) break;
        this.razeReq.delete(msg.req_id);
        this.razeLosses.set(key, msg.lost);
        this.listeners.forecast?.();
        break;
      }
      case 'deal_quote': {
        const pending = this.dealQuotes.get(msg.req_id);
        if (!pending) break;
        this.dealQuotes.delete(msg.req_id);
        this.timers.clear(pending.timer);
        pending.resolve(msg.quote);
        break;
      }
      case 'settlement_answer':
        this.settlementAnswers.resolve(msg.req_id, msg.answer);
        break;
      case 'settlement_fill':
        this.settlementFills.resolve(msg.req_id, msg.fill);
        break;
      case 'error': {
        this.unsure ||= this.unjudged.some((l) => l.waiting);
        if (msg.code === 'seat_taken') {
          this.unsentOrders = null; // The other window's orders stand.
          // Enter terminal taken immediately and cancel any pending turn-view watchdog so a
          // delayed socket close can never schedule a reconnect and steal the seat back.
          this.stopPing();
          this.clearPhaseTimer(this._phase);
          this._phase = { kind: 'taken' };
          this.gen++;
          sock.close();
          this.setState('taken');
          this.listeners.error?.(msg.message, msg.code);
          break;
        }
        // The seat is no longer this guest's: the host removed them, opened the seat since, or resumed the game
        // from a save (new credentials). The host's own tab keeps its seat, which it can reclaim.
        const seatLost = msg.code === 'removed' || (msg.code === 'invalid_seat_credential' && this.room !== '');
        if (seatLost || (msg.code && GIVE_UP_CODES.has(msg.code))) {
          // A join code the host refused, or a lost seat: waiting cannot fix it.
          this.stopPing();
          this.clearPhaseTimer(this._phase);
          this._phase = { kind: 'closed' };
          this.gen++;
          if (seatLost) {
            forgetKeptSeat(this.room, this.token);
            this.token = null;
            rememberSeat(null);
          }
          sock.close();
          this.setState('closed');
        }
        this.listeners.error?.(msg.message, msg.code);
        break;
      }
      case 'pong':
        break;
      case 'map_ping':
        this.listeners.ping?.(msg.from, msg.hex, msg.turn);
        break;
    }
  }

  // ---- Online-specific API ----

  hasView(): boolean {
    return this.cachedView !== null;
  }

  syncOrders(orders: Order[]) {
    if (JSON.stringify(orders) !== JSON.stringify(this.orders)) {
      this.unsentOrders = orders;
      this.errors = [];
    }
    this.orders = orders;
    this.pushOrders();
  }

  private pushOrders() {
    if (this._phase.kind !== 'open' || !this.cachedView || !this.gameId) return;
    const json = JSON.stringify(this.orders);
    if (json === this.sentOrders) {
      this.unsentOrders = null;
      return;
    }
    // A War in the orders held on joining: the host judges those again first, so that what it carried is known if it goes.
    const held = this.heldOrders.some((o) => o.type === 'DeclareWar') ? [this.heldOrders] : [];
    for (const orders of [...held, this.orders]) {
      const revision = ++this.revision;
      if (!this.send({ type: 'orders', game_id: this.gameId, turn: this.cachedView.turn, revision, orders })) return;
      this.unjudged.push({ revision, orders: structuredClone(orders), waiting: true });
      this.sentOrders = JSON.stringify(orders);
      this.heldOrders = [];
    }
    this.unsentOrders = null;
  }

  /** Asks the host to judge the current orders again if no answer is on its way: one is lost with its connection. */
  checkAgain() {
    if (this.unjudged.some((l) => l.waiting)) return;
    this.heldOrders = [];
    this.sentOrders = null;
    this.pushOrders();
  }

  setReady(ready: boolean, workload?: GuestReadyWorkload): boolean {
    if (this._phase.kind !== 'open' || !this.cachedView || !this.gameId) return false;
    this.pushOrders();
    return this.send({
      type: 'ready',
      game_id: this.gameId,
      turn: this.cachedView.turn,
      ready,
      ...(ready && workload ? { active_seconds: workload.active_seconds, workload: workload.workload } : {}),
    });
  }

  /** Whether this host can pause the game for everyone. */
  canPause(): boolean {
    return this.hostPause && this.state === 'open' && this.gameId !== null;
  }

  /** Pause or resume for everyone; the next `seats` says who paused. */
  setPaused(paused: boolean): boolean {
    return this.canPause() && this.send({ type: 'pause', game_id: this.gameId!, paused });
  }

  /** Whether this host relays map pings to teammates. */
  canPing(): boolean {
    return this.hostPings && this.state === 'open';
  }

  /** Tell teammates about a tile. Nothing is sent to a host that does not relay pings. */
  sendPing(hex: Hex): boolean {
    return this.canPing() && this.send({ type: 'map_ping', hex });
  }

  /** Whether this host answers "What would it take?" quotes. */
  canQuoteDeals(): boolean {
    return this.hostDealQuotes && this.state === 'open';
  }

  /** Whether the host's quote counts an offer's Gold a turn. */
  canQuoteDealTrade(): boolean {
    return this.canQuoteDeals() && this.hostDealQuoteTrade;
  }

  canQuoteDealGpt(): boolean {
    return this.canQuoteDeals() && this.hostDealQuoteGpt;
  }

  /** Whether the host's `deal_quote` accepts any living AI seat on a met AI-only team. */
  canQuoteDealTeammates(): boolean {
    return this.canQuoteDeals() && this.hostDealQuoteTeammates;
  }

  /**
   * Ask the host what Gold AI player `to` would accept for this seat's `kind` offer, given its Gold
   * a turn. A host that cannot count Gold a turn is never asked about an offer that carries it.
   */
  requestDealGold(_from: number, to: number, kind: TreatyKind, goldPerTurn = 0, resources: readonly import('./types').ResourceTerm[] = [], foodPerTurn = 0): Promise<DealSuggestion> {
    if ((foodPerTurn || resources.length || kind === 'Trade') && !this.canQuoteDealTrade()) return Promise.reject(new Error('The host cannot price this trade'));
    if (!this.canQuoteDeals() || (goldPerTurn !== 0 && !this.hostDealQuoteGpt)) return Promise.reject(new Error('The host cannot answer that'));
    const req_id = this.nextReq++;
    return new Promise((resolve, reject) => {
      const timer = this.timers.set(() => {
        this.dealQuotes.delete(req_id);
        reject(new Error('No answer from the host'));
      }, DEAL_QUOTE_TIMEOUT_MS);
      this.dealQuotes.set(req_id, { resolve, reject, timer });
      if (!this.send({
        type: 'deal_quote', req_id, to, kind,
        ...(goldPerTurn ? { gold_per_turn: goldPerTurn } : {}),
        ...(foodPerTurn ? { food_per_turn: foodPerTurn } : {}),
        ...(resources.length ? { resources } : {}),
      })) {
        this.dealQuotes.delete(req_id);
        this.timers.clear(timer);
        reject(new Error('Not connected'));
      }
    });
  }

  private dropDealQuotes() {
    for (const { reject, timer } of this.dealQuotes.values()) {
      this.timers.clear(timer);
      reject(new Error('Not connected'));
    }
    this.dealQuotes.clear();
  }

  pendingOrders(): Order[] {
    return [...this.orders];
  }

  myStatus(): SeatStatus | undefined {
    return this.seatsStatus.find((s) => s.seat === this.seat);
  }

  teammateStatus(): SeatStatus | undefined {
    return this.seatsStatus.find((s) => s.seat !== this.seat);
  }

  // ---- GameClient ----

  async newGame(): Promise<void> {
    throw new Error('In an online game the host creates games');
  }

  async standardSetup(): Promise<GameSetup> {
    throw new Error('In an online game, the host builds the setup locally');
  }

  /** This seat's view (the server never sends another seat's). */
  view(): PlayerView {
    if (!this.cachedView) throw new Error('No view from the server yet');
    return this.cachedView;
  }

  /** Read cached validation only. Previewing a different plan must never change this seat. */
  validate(_player: number, orders: Order[]): OrderError[] {
    return JSON.stringify(orders) === this.sentOrders ? this.errors : [];
  }

  forecast(_player: number, unit: number, target: Hex, mode: AttackMode, pendingPromotions: import('./types').PendingPromotion[] = [], pendingWars: number[] = []): BattleForecast | null {
    const promoKey = pendingPromotions.map((p) => `${p.unit}=${p.perk}`).join(',');
    const key = `${mode}:${unit}:${target.q},${target.r}:${promoKey}:${pendingWars.join(',')}`;
    if (this.forecasts.has(key)) return this.forecasts.get(key) ?? null;
    if (![...this.forecastReq.values()].includes(key)) {
      const req_id = this.nextReq++;
      this.forecastReq.set(req_id, key);
      this.send({ type: 'forecast', req_id, unit, target, mode, ...(pendingPromotions.length > 0 ? { pending_promotions: pendingPromotions } : {}), ...(pendingWars.length > 0 ? { pending_wars: pendingWars } : {}) });
    }
    return null;
  }

  assault(_player: number, unit: number, target: Hex, mode: AttackMode, alongside: AlongsideAttack[], pendingPromotions: import('./types').PendingPromotion[] = [], pendingWars: number[] = [], movement?: AssaultMovement): CityAssaultForecast | null {
    const key = JSON.stringify([mode, unit, target, alongside, pendingPromotions, pendingWars, movement]);
    if (this.assaults.has(key)) return this.assaults.get(key) ?? null;
    if (![...this.assaultReq.values()].includes(key)) {
      const req_id = this.nextReq++;
      this.assaultReq.set(req_id, key);
      this.send({ type: 'assault', req_id, unit, target, mode, alongside, movement, ...(pendingPromotions.length > 0 ? { pending_promotions: pendingPromotions } : {}), ...(pendingWars.length > 0 ? { pending_wars: pendingWars } : {}) });
    }
    return null;
  }

  combinedForecast(_player: number, target: Hex, attacks: CombinedAttackInput[], queueRevision = 0, departing: number[] = [], pendingPromotions: import('./types').PendingPromotion[] = [], pendingWars: number[] = []): CombinedUnitForecast | null {
    if (!this.hostCombinedForecast) return null;
    const turn = this.cachedView?.turn ?? 0;
    if (queueRevision > this.combinedQueueRev) {
      this.combinedQueueRev = queueRevision;
      this.combinedForecasts.clear();
      this.combinedReq.clear();
    }
    const rev = this.combinedQueueRev;
    const promoKey = pendingPromotions.map((p) => `${p.unit}=${p.perk}`).join(',');
    const key = `${turn}:${rev}:${target.q},${target.r}:${attacks.map((a) => `${a.kind[0]}${a.unit}${a.path?.length ? `@${a.path.map((h) => `${h.q}.${h.r}`).join(';')}` : ''}`).join(',')}:${departing.join(',')}:${promoKey}:${pendingWars.join(',')}`;
    if (this.combinedForecasts.has(key)) return this.combinedForecasts.get(key) ?? null;
    if (![...this.combinedReq.values()].some((p) => p.key === key)) {
      const req_id = this.nextReq++;
      this.combinedReq.set(req_id, { key, turn, queue_revision: rev });
      this.send({ type: 'combined_forecast', req_id, turn, queue_revision: rev, target, attacks, ...(departing.length > 0 ? { departing } : {}), ...(pendingPromotions.length > 0 ? { pending_promotions: pendingPromotions } : {}), ...(pendingWars.length > 0 ? { pending_wars: pendingWars } : {}) });
    }
    return null;
  }

  razeLostAircraft(_player: number, city: number, orders: readonly Order[]): number[] | null {
    if (!this.hostRazeAircraft) return null;
    const key = `${city}:${JSON.stringify(orders)}`;
    if (this.razeLosses.has(key)) return this.razeLosses.get(key) ?? null;
    if (![...this.razeReq.values()].includes(key)) {
      const req_id = this.nextReq++;
      if (this.send({ type: 'raze_aircraft', req_id, city, orders })) this.razeReq.set(req_id, key);
    }
    return null;
  }

  settlementAnswer(_from: number, to: number, cities: readonly number[], concession: Concession | null = null, retry = false): QueryResult<boolean | null> {
    if (!this.hostSettlementQuotes) return { status: 'unsupported' };
    if (this.state !== 'open') return { status: 'no_reply' };
    const sorted = [...cities].sort((a, b) => a - b);
    const key = JSON.stringify([to, sorted, concession ?? null]);
    return this.settlementAnswers.query(
      key,
      () => this.nextReq++,
      (req_id) => this.send({ type: 'settlement_answer', req_id, to, cities: sorted, ...(concession ? { concession } : {}) }),
      retry,
    );
  }

  settlementFill(_from: number, request: SettlementFillRequest, retry = false): QueryResult<SettlementFill | null> {
    if (!this.hostSettlementQuotes) return { status: 'unsupported' };
    if (this.state !== 'open') return { status: 'no_reply' };
    const normalized: SettlementFillRequest = { ...request, cities: [...request.cities].sort((a, b) => a - b) };
    const key = JSON.stringify(normalized);
    return this.settlementFills.query(
      key,
      () => this.nextReq++,
      (req_id) => this.send({ type: 'settlement_fill', req_id, request: normalized }),
      retry,
    );
  }

  endTurn(): TurnResult {
    throw new Error('In an online game turns resolve on the host when every seat is Ready');
  }

  save(): string {
    throw new Error('In an online game the host saves the game');
  }

  load(): void {
    throw new Error('In an online game the host loads games');
  }
}
