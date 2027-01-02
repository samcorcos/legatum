// The UI talks to the Rust core through WASM, or to the same core on the online host.
import type { TurnFrameTime } from './frameTelemetry';
import type {
  AttackMode,
  AlongsideAttack,
  AssaultMovement,
  BattleForecast,
  CityAssaultForecast,
  CombinedAttackInput,
  CombinedUnitForecast,
  DealSuggestion,
  Faction,
  GameSetup,
  Hex,
  Order,
  OrderError,
  PendingPromotion,
  PlayerView,
  TreatyKind,
  TurnResult,
} from './types';

import type { Concession, SettlementFill, SettlementFillRequest, SettlementScore, SettlementSite, SiteBlocker } from './types';

/** Live query result shared by solo (`done` immediately) and online (cached host RPC with timeout and retry). */
export type QueryResult<T> =
  | { readonly status: 'done'; readonly value: T }
  | { readonly status: 'asking' }
  | { readonly status: 'no_reply' }
  | { readonly status: 'unsupported' };

/** Required host-authoritative gameplay queries shared by `WasmClient` and `RemoteClient` (`validate` differs online by design). */
export type RequiredParityQuery =
  | 'forecast'
  | 'assault'
  | 'combinedForecast'
  | 'razeLostAircraft'
  | 'settlementAnswer'
  | 'settlementFill';

export interface EndTurnAsyncOptions {
  /** Player seats to read PlayerViews for after resolution (ignored when `observerView` is true). */
  viewsFor?: number[];
  /** Read the omniscient observer view instead of per-seat views. */
  observerView?: boolean;
  /** Optional play-time telemetry recorded on the engine before saving. */
  turnTime?: { turn: number; endedAt: string; activeSeconds: number; era: number; sessionId: string; workloadJson?: string };
  /** Optional frame telemetry recorded on the engine before saving. */
  frameTime?: TurnFrameTime;
  /** Pre-serialize the owner archive in the Worker (e.g. at a history checkpoint). */
  includeArchive?: boolean;
  /** Pre-serialize the public archive in the Worker (e.g. at a history checkpoint). */
  includePublicArchive?: boolean;
  /**
   * Early work for the caller, spread over drawn frames, once the result and views are read and before the client
   * moves to them. A step may not ask this client about the new views. One that throws is skipped. The main-thread
   * fallback runs none. Without this list the reply is taken at once: a fast replay must not wait for frames.
   */
  prepare?: ((result: TurnResult, views: PlayerView[]) => void)[];
}

export interface EndTurnAsyncResult {
  result: TurnResult;
  views: PlayerView[];
  save: string | null;
  saveError?: string | null;
  archive?: string | null;
  publicArchive?: string | null;
}

export interface GameClient {
  readonly kind: 'wasm' | 'remote';
  /** True when heavy AI planning, turn resolution, and save serialization run in a background Web Worker. */
  readonly usesWorker?: boolean;
  /** True when the background Web Worker already holds the current turn's state (no main-thread save sync needed). */
  readonly workerSynced?: boolean;
  /**
   * Load a turn the Worker resolved into this thread's engine now. Without it the first question of the turn (an order
   * to check, a forecast) loads it, about 20 ms late in a game.
   */
  warm?(): void;
  newGame(setup: GameSetup): Promise<void>;
  standardSetup(seed: string, faction1: Faction, faction2: Faction, name1: string, name2: string): Promise<GameSetup>;
  view(player: number): PlayerView;
  /** Omniscient view for AI-vs-AI observer mode (local WASM engine only). */
  observerView?(): PlayerView;
  /** Omniscient view anchored on `player` (preserves `view.me` / `view.team`). */
  observerViewFor?(player: number): PlayerView;
  hash?(): string;
  settlementSites?(view: PlayerView, unit: number, reserved: Hex[]): SettlementScore[];
  settlementSite?(view: PlayerView, unit: number, pos: Hex, reserved: Hex[]): SettlementSite | null;
  /** Why a hex is not a legal city site (core `site_blocker`), or null when it is one. */
  siteBlocker?(view: PlayerView, pos: Hex): SiteBlocker | null;
  validate(player: number, orders: Order[]): OrderError[];
  /** `pendingWars`: teams this turn's queued War declarations put at War at once (`queuedWarTeams`, #2099); the forecast counts them as enemies. */
  forecast(player: number, unit: number, target: Hex, mode: AttackMode, pendingPromotions?: PendingPromotion[], pendingWars?: number[]): BattleForecast | null;
  /** The whole fight at an enemy city with your other queued attacks on it (core `forecast_city_assault`). */
  assault(player: number, unit: number, target: Hex, mode: AttackMode, alongside: AlongsideAttack[], pendingPromotions?: PendingPromotion[], pendingWars?: number[], movement?: AssaultMovement): CityAssaultForecast | null;
  /** Wave-based combined forecast against a visible hostile field unit (core `forecast_combined_attack`). */
  combinedForecast(player: number, target: Hex, attacks: CombinedAttackInput[], queueRevision?: number, departing?: number[], pendingPromotions?: PendingPromotion[], pendingWars?: number[], staying?: number[]): CombinedUnitForecast | null;
  /**
   * Which of `player`'s aircraft razing `city` would destroy this turn, given `orders`. Null while an online host has
   * not answered, or can't: the losses are then unknown, not none.
   */
  razeLostAircraft(player: number, city: number, orders: readonly Order[]): number[] | null;
  /**
   * Ask an AI player the exact Gold threshold at which it accepts a treaty offer from `from` that
   * already carries `goldPerTurn` (30 turns; positive: `from` pays it; default none).
   */
  suggestDealGold?(from: number, to: number, kind: TreatyKind, goldPerTurn?: number): DealSuggestion;
  /**
   * Ask an AI player the exact Gold threshold at which it accepts a treaty or standalone Trade
   * offer from `from` carrying `goldPerTurn` and strategic `resources` (positive: `from` supplies).
   */
  suggestTradeGold?(from: number, to: number, kind: TreatyKind, goldPerTurn?: number, resources?: import('./types').ResourceTerm[], foodPerTurn?: number): DealSuggestion;
  /** Whether AI empire `to` would sign Peace with `from` on these cities and this payment now. */
  settlementAnswer(from: number, to: number, cities: readonly number[], concession?: Concession | null, retry?: boolean): QueryResult<boolean | null>;
  /** "What else can I get in payment?": the best payment the AI would sign that keeps what is locked. */
  settlementFill(from: number, request: SettlementFillRequest, retry?: boolean): QueryResult<SettlementFill | null>;
  /** The same quote asked of an online game's host (online games only; see `canQuoteDeals`). */
  requestDealGold?(from: number, to: number, kind: TreatyKind, goldPerTurn?: number, resources?: readonly import('./types').ResourceTerm[], foodPerTurn?: number): Promise<DealSuggestion>;
  /** Whether `requestDealGold` can be answered now (the host supports it and is connected). */
  canQuoteDeals?(): boolean;
  /** Whether the host's quote counts an offer's Gold a turn (older hosts quote Gold alone). */
  canQuoteDealGpt?(): boolean;
  canQuoteDealTrade?(): boolean;
  /** Whether the host's `deal_quote` accepts any living AI seat on a met AI-only team (older hosts accept only the first living seat). */
  canQuoteDealTeammates?(): boolean;
  /** Human orders keyed by seat; the client adds the AI orders and resolves the turn. */
  endTurn(humanOrders: Record<number, Order[]>): TurnResult;
  /** Resume a won single-player game after victory ("One more turn"). Local engine only; online, the host uses `RemoteClient.continueGame`. */
  continueAfterVictory?(): void;
  /** End the game now ("End game"): it is finished, and nobody wins by it (an earlier win stands). Local engine only; online, the host uses `RemoteClient.endGame`. */
  endEarly?(): void;
  /**
   * Decide one more AI empire's orders for this turn now, while the player plans, and return how many empires are
   * still to decide. End Turn uses what is decided and decides the rest, so the game is the same however often this
   * is called. Local engine only.
   */
  planAhead?(): number;
  /** Off-main-thread AI planning step. Returns `null` when no Worker is available so callers can schedule main-thread idle planning instead. */
  planAheadAsync?(): Promise<number | null>;
  /**
   * Off-main-thread turn resolution + save + next views serialization.
   * Falls back to synchronous execution when no Worker is available.
   */
  endTurnAsync?(humanOrders: Record<number, Order[]>, options?: EndTurnAsyncOptions): Promise<EndTurnAsyncResult>;
  /** Cancel any in-flight off-thread turn/planning work without mutating the current turn state. */
  cancelPending?(reason?: string): void;
  /** Return the cached save string for the current turn if already serialized, without blocking WASM. */
  cachedSave?(): string | null;
  /** Off-main-thread save serialization (returns cached save immediately when already current). */
  saveAsync?(): Promise<string>;
  save(): string;
  /** Restore a game from save() output. May need the client to be initialized (see createClient). */
  load(json: string): void;
  /** Full owner history, available from the real local engine only. */
  archive?(): string;
  /** The same history with every seat under its default name, for upload. */
  publicArchive?(): string;
  recordTurnTime?(turn: number, endedAt: string, activeSeconds: number, era: number, sessionId: string, workloadJson?: string): void;
  /** Attach a turn's browser frame and input timing (frameTelemetry.ts) to the archive. */
  recordFrameTime?(time: TurnFrameTime): void;
  forkArchive?(): void;
  /** Release any background Worker and WASM resources when this client is replaced. */
  dispose?(): void;
}

export type ClientKind = 'wasm';

type OptionalKeys<T> = { [K in keyof T]-?: undefined extends T[K] ? K : never }[keyof T];
type AssertExact<A, B> = [A] extends [B] ? ([B] extends [A] ? true : never) : never;

/**
 * Every optional key on `GameClient` must be listed here on purpose (#5383).
 * Host-authoritative gameplay queries belong as required methods implemented by both `WasmClient` and `RemoteClient`.
 */
type AllowedOptionalGameClientKeys =
  | 'usesWorker' | 'workerSynced' | 'warm'
  | 'observerView' | 'observerViewFor' | 'hash'
  | 'settlementSites' | 'settlementSite' | 'siteBlocker'
  // Named exception (#5383): deal-price unification is tracked separately.
  | 'suggestDealGold' | 'suggestTradeGold' | 'requestDealGold' | 'canQuoteDeals' | 'canQuoteDealGpt' | 'canQuoteDealTrade' | 'canQuoteDealTeammates'
  | 'continueAfterVictory' | 'endEarly'
  | 'planAhead' | 'planAheadAsync' | 'endTurnAsync' | 'cancelPending'
  | 'cachedSave' | 'saveAsync'
  | 'archive' | 'publicArchive' | 'recordTurnTime' | 'recordFrameTime' | 'forkArchive' | 'dispose';

const _optionalGameClientKeysExact: AssertExact<OptionalKeys<GameClient>, AllowedOptionalGameClientKeys> = true;
void _optionalGameClientKeysExact;

/** Create the local engine client. */
export async function createClient(): Promise<GameClient> {
  const { createWasmClient, wasmAvailable } = await import('./wasmClient');
  if (!wasmAvailable()) throw new Error('The game engine (WASM) is missing from this build. Run scripts/build-wasm.sh.');
  return createWasmClient();
}
