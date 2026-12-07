// The UI talks to the Rust core through WASM, or to the same core on the online host.
import type { TurnFrameTime } from './frameTelemetry';
import type {
  AttackMode,
  AlongsideAttack,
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

import type { SettlementScore, SettlementSite, SiteBlocker } from './types';
import type { WhyCategory, WhyQuestion } from './why';

export interface EndTurnAsyncOptions {
  /** Player seats to read PlayerViews for after resolution (ignored when `observerView` is true). */
  viewsFor?: number[];
  /** Read the omniscient observer view instead of per-seat views. */
  observerView?: boolean;
  /** Optional coach review to evaluate inside the Worker before resolving the turn. */
  why?: {
    player: number;
    orders: Order[];
    asked: { keys: string[]; last: [number, WhyCategory] | null; skipped?: WhyCategory[] };
  };
  /** Optional play-time telemetry recorded on the engine before saving. */
  turnTime?: { turn: number; endedAt: string; activeSeconds: number; era: number; sessionId: string };
  /** Optional frame telemetry recorded on the engine before saving. */
  frameTime?: TurnFrameTime;
  /** Pre-serialize the owner archive in the Worker (e.g. at a history checkpoint). */
  includeArchive?: boolean;
  /** Pre-serialize the public archive in the Worker (e.g. at a history checkpoint). */
  includePublicArchive?: boolean;
}

export interface EndTurnAsyncResult {
  result: TurnResult;
  views: PlayerView[];
  save: string | null;
  saveError?: string | null;
  whyQuestion?: WhyQuestion | null;
  whyError?: string | null;
  archive?: string | null;
  publicArchive?: string | null;
}

export interface GameClient {
  readonly kind: 'wasm' | 'remote';
  /** True when heavy AI planning, turn resolution, and save serialization run in a background Web Worker. */
  readonly usesWorker?: boolean;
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
  forecast(player: number, unit: number, target: Hex, mode: AttackMode, pendingPromotions?: PendingPromotion[]): BattleForecast | null;
  /** The whole fight at an enemy city with your other queued attacks on it (core `forecast_city_assault`). */
  assault?(player: number, unit: number, target: Hex, mode: AttackMode, alongside: AlongsideAttack[], pendingPromotions?: PendingPromotion[]): CityAssaultForecast | null;
  /** Wave-based combined forecast against a visible hostile field unit (core `forecast_combined_attack`). */
  combinedForecast?(player: number, target: Hex, attacks: CombinedAttackInput[], queueRevision?: number, departing?: number[], pendingPromotions?: PendingPromotion[]): CombinedUnitForecast | null;
  /**
   * Ask an AI player the exact Gold threshold at which it accepts a treaty offer from `from` that
   * already carries `goldPerTurn` (30 turns; positive: `from` pays it; default none).
   */
  suggestDealGold?(from: number, to: number, kind: TreatyKind, goldPerTurn?: number): DealSuggestion;
  /**
   * Ask an AI player the exact Gold threshold at which it accepts a treaty or standalone Trade
   * offer from `from` carrying `goldPerTurn` and strategic `resources` (positive: `from` supplies).
   */
  suggestTradeGold?(from: number, to: number, kind: TreatyKind, goldPerTurn?: number, resources?: import('./types').ResourceTerm[]): DealSuggestion;
  /** The same quote asked of an online game's host (online games only; see `canQuoteDeals`). */
  requestDealGold?(from: number, to: number, kind: TreatyKind, goldPerTurn?: number): Promise<DealSuggestion>;
  /** Whether `requestDealGold` can be answered now (the host supports it and is connected). */
  canQuoteDeals?(): boolean;
  /** Whether the host's quote counts an offer's Gold a turn (older hosts quote Gold alone). */
  canQuoteDealGpt?(): boolean;
  /** Human orders keyed by seat; the client adds the AI orders and resolves the turn. */
  endTurn(humanOrders: Record<number, Order[]>): TurnResult;
  /** Resume a won single-player game after victory ("One more turn"). Local engine only; online, the host uses `RemoteClient.continueGame`. */
  continueAfterVictory?(): void;
  /**
   * Decide one more AI empire's orders for this turn now, while the player plans, and return how many empires are
   * still to decide. End Turn uses what is decided and decides the rest, so the game is the same however often this
   * is called. Local engine only.
   */
  planAhead?(): number;
  /** Off-main-thread AI planning step (falls back to `planAhead()` when no Worker is available). */
  planAheadAsync?(): Promise<number>;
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
  recordTurnTime?(turn: number, endedAt: string, activeSeconds: number, era: number, sessionId: string): void;
  /** Attach a turn's browser frame and input timing (frameTelemetry.ts) to the archive. */
  recordFrameTime?(time: TurnFrameTime): void;
  forkArchive?(): void;
  /** Release any background Worker and WASM resources when this client is replaced. */
  dispose?(): void;
}

export type ClientKind = 'wasm';

export function requestedClientKind(search: string = globalThis.location?.search ?? ''): ClientKind | null {
  const v = new URLSearchParams(search).get('client');
  return v === 'wasm' ? v : null;
}

/** Create the local engine client. */
export async function createClient(_kind: ClientKind | null = requestedClientKind()): Promise<GameClient> {
  const { createWasmClient, wasmAvailable } = await import('./wasmClient');
  if (!wasmAvailable()) throw new Error('The game engine (WASM) is missing from this build. Run scripts/build-wasm.sh.');
  return createWasmClient();
}
