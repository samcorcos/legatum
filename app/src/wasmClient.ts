// GameClient over the Rust core compiled to WASM (crates/wasm, story S8).
//
// Build the package into app/src/wasm-pkg with scripts/build-wasm.sh (-> app/src/wasm-pkg/legatum.js).
// Expected API (all JSON strings in and out):
//   new Game(setupJson)  Game.standard_setup(seed, f1, f2, n1, n2)  Game.load(json)
//   game.view(p)  game.validate(p, ordersJson)  game.forecast(p, unit, q, r, mode)
//   game.end_turn(humanOrdersJson) -> TurnResult JSON  game.save()  game.hash()  game.turn()
// save() is opaque (u64 bitset words): store the string as-is, never re-serialize it.
// forecast() returns BattleForecast JSON or the string "null". A Rust panic throws
// RuntimeError "unreachable" (real message on console.error); recreate from the last save.
import { engineWork, type TurnFrameTime } from './frameTelemetry';
import { perfNow, recordWasmLoadMs, recordWasmResource } from './perfTelemetry';
import type { DealQuoteCapabilities, EndTurnAsyncOptions, EndTurnAsyncResult, GameClient, QueryResult } from './client';
import {
  registerLiveObserverView,
  registerLiveView,
  registerPrecomputedReport,
  type LiveReportEngine,
  type LiveViewEngine,
} from './settlement';
import type { TrainingEngine, TrainingFinish, TrainingProgress } from './training';
import type { Concession, SettlementFill, SettlementFillRequest, SettlementScore, SettlementSite, SiteBlocker } from './types';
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
import {
  WasmWorkerBridge,
  WasmWorkerCancelledError,
  isWorkerCancelledError,
  type WorkerEndTurnRequest,
  type WorkerEndTurnResponse,
} from './wasmWorkerBridge';

interface WasmGame {
  view(p: number): string;
  observer_view?(): string;
  observer_view_for?(player: number): string;
  validate(p: number, ordersJson: string): string;
  forecast(p: number, unit: number, q: number, r: number, mode: AttackMode, pendingPromotionsJson?: string, pendingWarsJson?: string): string | null | undefined;
  assault(p: number, unit: number, q: number, r: number, mode: AttackMode, alongsideJson: string, pendingPromotionsJson?: string, pendingWarsJson?: string, movementJson?: string): string | null | undefined;
  combined_forecast?(p: number, q: number, r: number, attacksJson: string, departingJson?: string, pendingPromotionsJson?: string, pendingWarsJson?: string): string | null | undefined;
  player_game_report?(player: number, neutral: boolean): string;
  player_settlement_sites?(player: number, unit: number, reserved: string): string;
  player_settlement_site?(player: number, unit: number, q: number, r: number, reserved: string, founding?: string): string;
  player_site_blocker?(player: number, q: number, r: number): string;
  player_site_blockers?(player: number): string;
  player_units_can_reach?(player: number, units: string, q: number, r: number): string;
  player_raze_lost_aircraft?(player: number, city: number, orders: string): string;
  player_city_fire_on_unit?(player: number, unit: number): string;
  end_turn(humanOrdersJson: string): string;
  continue_after_victory?(): void;
  end_early?(): void;
  plan_ahead?(): number;
  save(): string;
  hash(): string;
  turn(): number;
  archive(): string;
  public_archive?(): string;
  record_turn_time?(turn: number, endedAt: string, activeSeconds: number, era: number, sessionId: string, workloadJson?: string): void;
  record_frame_time?(timeJson: string): void;
  fork_archive(): void;
  training_begin?(capMs: number): string;
  training_step?(maxRollouts: number, elapsedMs: number): string;
  training_finish?(elapsedMs: number): string;
  training_game_id?(): string;
  suggest_deal_gold?(from: number, to: number, kind: string, goldPerTurn?: number): string;
  suggest_trade_gold?(from: number, to: number, kind: string, goldPerTurn?: number, resourcesJson?: string, foodPerTurn?: number): string;
  settlement_answer?(from: number, to: number, citiesJson: string, concessionJson?: string): string;
  settlement_fill?(from: number, requestJson: string): string;
  free?(): void;
}

interface WasmGameClass {
  new (setupJson: string): WasmGame;
  standard_setup(seed: string, f1: string, f2: string, n1: string, n2: string): string;
  load(json: string): WasmGame;
  client_call?(view: string, request: string): string;
  lobby_call?(request: string): string;
  settlement_sites(view: string, unit: number, reserved: string): string;
  settlement_site(view: string, unit: number, q: number, r: number, reserved: string, founding?: string): string;
  site_blocker(view: string, q: number, r: number): string;
}

interface WasmModule {
  explore_step(view: string, unit: number): string;
  advisor_orders(view: string): string;
  /** Where a city founded on a tile would go (Provinces): `ProvinceJoins`, or null. */
  province_joins?(view: string, q: number, r: number): string;
  /** Every people's mission tree in words (missions/catalog.ts); absent on an engine without missions. */
  mission_trees?(): string;
  default?: (input?: unknown) => Promise<unknown>;
  Game: WasmGameClass;
}

// Vite resolves the optional package at build time. Playwright also imports
// fixture builders in Node, where import.meta.glob is unavailable.
const pkg: Record<string, () => Promise<WasmModule>> = import.meta.env
  ? import.meta.glob<WasmModule>('./wasm-pkg/legatum.js')
  : { './wasm-pkg/legatum.js': () => import('./wasm-pkg/legatum.js') as Promise<WasmModule> };

export function wasmAvailable(): boolean {
  return Object.keys(pkg).length > 0;
}

let modulePromise: Promise<WasmModule> | null = null;
let loadedModule: WasmModule | null = null;
/** Cheap synchronous previews may use the module after the game client has loaded it. */
export function loadedWasmModule(): WasmModule | null { return loadedModule; }
/** Call shared Rust client logic (`crates/client`) via the loaded WASM engine. */
export function clientCall<T>(view: object, request: object): T | null {
  const call = loadedModule?.Game.client_call
    ?? (globalThis as { __legatumClientCall?: (view: string, request: string) => string }).__legatumClientCall;
  if (!call) return null;
  return JSON.parse(call(JSON.stringify(view), JSON.stringify(request))) as T;
}
/** Call shared Rust lobby rules (`crates/client::lobby`) via the loaded WASM engine. */
export function lobbyCall<T>(request: object): T | null {
  const call = loadedModule?.Game.lobby_call
    ?? (globalThis as { __legatumLobbyCall?: (request: string) => string }).__legatumLobbyCall;
  if (!call) return null;
  return JSON.parse(call(JSON.stringify(request))) as T;
}
/** The game engine: the WebAssembly package. */
export function loadWasmModule(): Promise<WasmModule> {
  return modulePromise ??= (async () => {
    const loader = Object.values(pkg)[0];
    if (!loader) throw new Error('Auto-explore needs the WASM package. Run scripts/build-wasm.sh.');
    const t0 = perfNow();
    const mod = await loader();
    if (typeof mod.default === 'function') await mod.default();
    const t1 = perfNow();
    if (t0 !== null && t1 !== null) recordWasmLoadMs(t1 - t0);
    recordWasmResource();
    try { performance.mark('legatum:wasm-ready'); } catch { /* no User Timing */ }
    loadedModule = mod;
    return mod;
  })().catch((error) => { modulePromise = null; throw error; });
}

// A complete forecast for this one immutable worker view, including owned units with no shots.
// Discard the whole snapshot on any mismatch. Never treat an invalid reply as "safe to move".
function cityFireSnapshot(view: PlayerView, json: string) {
  try {
    const data = JSON.parse(json);
    if (!data || data.player !== view.me || data.turn !== view.turn || !Array.isArray(data.shots)) return null;
    const shots = new Map<number, { city: number; damage: number }[]>();
    const owned = new Map(view.units.filter(u => u.owner === view.me).map(u => [u.id, u.hp]));
    const cities = new Set(view.cities.map(c => c.id));
    for (const { unit, city, damage } of data.shots) {
      const hp = owned.get(unit);
      if (hp === undefined || !cities.delete(city) ||
          !Number.isSafeInteger(damage) || damage < 0 || damage > Math.max(0, hp)) return null;
      const rows = shots.get(unit) ?? [];
      rows.push({ city, damage });
      shots.set(unit, rows);
    }
    return (unit: number) => owned.has(unit) ? JSON.stringify(shots.get(unit) ?? []) : undefined;
  } catch {
    return null;
  }
}

export async function createWasmClient(): Promise<GameClient> {
  const loader = Object.values(pkg)[0];
  if (!loader) {
    throw new Error(
      'WASM client requested but app/src/wasm-pkg/legatum.js is missing. Build it with scripts/build-wasm.sh.',
    );
  }
  const mod = await loadWasmModule();
  const bridge = typeof Worker !== 'undefined' ? new WasmWorkerBridge() : null;
  bridge?.ensureStarted();
  return timedClient(new WasmClient(mod.Game, bridge));
}

/** Every call into the client counts as engine work in the frame telemetry (what filled a long task). */
function timedClient(client: WasmClient): GameClient {
  // Keyed by the function itself, not its name: a method replaced on the client (a test stub) gets its own wrapper.
  const wrapped = new WeakMap<object, unknown>();
  return new Proxy(client, {
    get(target, key) {
      const value = Reflect.get(target, key, target);
      if (typeof value !== 'function') return value;
      let fn = wrapped.get(value);
      if (!fn) wrapped.set(value, fn = (...args: unknown[]) => engineWork(() => Reflect.apply(value, target, args)));
      return fn;
    },
    set: (target, key, value) => Reflect.set(target, key, value, target),
  });
}

/** Resolves in the task after the next drawn frame. A hidden page draws none, so a timer stands in for the frame. */
function afterNextFrame(): Promise<void> {
  if (typeof requestAnimationFrame !== 'function' || typeof document === 'undefined' || document.hidden) return Promise.resolve();
  return new Promise((resolve) => {
    const timer = setTimeout(resolve, 100);
    requestAnimationFrame(() => { clearTimeout(timer); setTimeout(resolve, 0); });
  });
}

/** How long the steps of a landing turn may share one frame. */
const STEP_MS = 4;

export type EngineSyncPhase =
  | 'uninitialized'
  | 'in-sync'
  | 'main-ahead'
  | 'worker-syncing'
  | 'main-deferred'
  | 'disposed';

export type SaveCacheState =
  | { kind: 'empty' }
  | { kind: 'saved'; json: string }
  | { kind: 'error'; message: string };

type EngineSyncState =
  | { phase: 'uninitialized' }
  | { phase: 'in-sync'; game: WasmGame; generation: number }
  | { phase: 'main-ahead'; game: WasmGame }
  | { phase: 'worker-syncing'; game: WasmGame; generation: number; promise: Promise<boolean>; pendingSave: string | null }
  | { phase: 'main-deferred'; game: WasmGame; pendingSave: string; workerSynced: boolean }
  | { phase: 'disposed' };

export class WasmClient implements GameClient, TrainingEngine {
  readonly kind = 'wasm' as const;
  private syncState: EngineSyncState = { phase: 'uninitialized' };
  private generation = 0;
  private liveViews = new WeakMap<PlayerView, { generation: number; player: number }>();
  private saveCache: SaveCacheState = { kind: 'empty' };
  private lastArchive: string | null = null;
  private lastPublicArchive: string | null = null;
  private readonly worker: WasmWorkerBridge | null;

  constructor(private readonly Game: WasmGameClass, worker: WasmWorkerBridge | null = null) {
    this.worker = worker;
  }

  get usesWorker(): boolean {
    return Boolean(this.worker?.available);
  }

  get workerSynced(): boolean {
    if (!this.worker?.available) return false;
    return (
      (this.syncState.phase === 'in-sync' && this.syncState.generation === this.generation) ||
      (this.syncState.phase === 'main-deferred' && this.syncState.workerSynced)
    );
  }

  /** Current explicit main/worker synchronization phase. */
  get syncPhase(): EngineSyncPhase {
    return this.syncState.phase;
  }

  /** Current explicit save-cache state. */
  get saveCacheKind(): SaveCacheState['kind'] {
    return this.saveCache.kind;
  }

  /** True while main-thread `this.g` would synchronously run `Game.load(pendingSave)`. */
  private get isMainDeferred(): boolean {
    return this.syncState.phase === 'main-deferred' ||
      (this.syncState.phase === 'worker-syncing' && this.syncState.pendingSave !== null);
  }

  private get currentGame(): WasmGame | null {
    switch (this.syncState.phase) {
      case 'uninitialized':
      case 'disposed':
        return null;
      case 'in-sync':
      case 'main-ahead':
      case 'worker-syncing':
      case 'main-deferred':
        return this.syncState.game;
    }
  }

  private currentSyncState(): EngineSyncState {
    return this.syncState;
  }

  private syncMainNow(): void {
    if (this.syncState.phase === 'main-deferred') {
      const { game: previous, pendingSave, workerSynced } = this.syncState;
      const gen = this.generation;
      const replacement = this.Game.load(pendingSave);
      const current = this.currentSyncState();
      if (
        current.phase !== 'main-deferred' ||
        current.game !== previous ||
        current.pendingSave !== pendingSave ||
        this.generation !== gen
      ) {
        replacement.free?.();
        return;
      }
      this.syncState = workerSynced && this.worker?.available
        ? { phase: 'in-sync', game: replacement, generation: this.generation }
        : { phase: 'main-ahead', game: replacement };
      previous.free?.();
      return;
    }
    if (this.syncState.phase === 'worker-syncing' && this.syncState.pendingSave !== null) {
      const { game: previous, pendingSave, promise } = this.syncState;
      const gen = this.generation;
      const replacement = this.Game.load(pendingSave);
      const current = this.currentSyncState();
      if (
        current.phase !== 'worker-syncing' ||
        current.promise !== promise ||
        current.game !== previous ||
        current.pendingSave !== pendingSave ||
        this.generation !== gen
      ) {
        replacement.free?.();
        return;
      }
      this.syncState = { ...current, game: replacement, pendingSave: null };
      previous.free?.();
    }
  }

  warm(): void {
    this.syncMainNow();
  }

  private get g(): WasmGame {
    this.syncMainNow();
    switch (this.syncState.phase) {
      case 'uninitialized':
        throw new Error('No game in progress');
      case 'disposed':
        throw new Error('WASM client disposed');
      case 'in-sync':
      case 'main-ahead':
      case 'worker-syncing':
      case 'main-deferred':
        return this.syncState.game;
    }
  }

  private isLiveView(view: PlayerView): number | null {
    const entry = this.liveViews.get(view);
    return entry && entry.generation === this.generation ? entry.player : null;
  }

  private clearDerivedCaches(): void {
    this.saveCache = { kind: 'empty' };
    this.lastArchive = null;
    this.lastPublicArchive = null;
  }

  private markWorkerDesynced(): void {
    switch (this.syncState.phase) {
      case 'in-sync':
        this.syncState = { phase: 'main-ahead', game: this.syncState.game };
        break;
      case 'worker-syncing':
        this.syncState = this.syncState.pendingSave !== null
          ? { phase: 'main-deferred', game: this.syncState.game, pendingSave: this.syncState.pendingSave, workerSynced: false }
          : { phase: 'main-ahead', game: this.syncState.game };
        break;
      case 'main-deferred':
        if (this.syncState.workerSynced) {
          this.syncState = { ...this.syncState, workerSynced: false };
        }
        break;
      case 'uninitialized':
      case 'main-ahead':
      case 'disposed':
        break;
    }
  }

  private mutateMainAhead(game: WasmGame, reason: string, bumpGeneration: boolean): void {
    if (bumpGeneration) this.generation++;
    this.syncState = { phase: 'main-ahead', game };
    this.worker?.invalidate(reason);
    this.clearDerivedCaches();
  }

  private createLiveViewEngine(view: PlayerView, fireJson?: string | null): LiveViewEngine {
    const proto = this.currentGame ?? (this.Game.prototype as Partial<WasmGame> | undefined);
    const engine: LiveViewEngine = {};
    if (typeof proto?.player_game_report === 'function') {
      engine.player_game_report = (player, neutral) =>
        this.g.player_game_report!(player, neutral);
    }
    if (typeof proto?.player_settlement_sites === 'function') {
      engine.player_settlement_sites = (player, unit, reserved) =>
        this.g.player_settlement_sites!(player, unit, reserved);
    }
    if (typeof proto?.player_settlement_site === 'function') {
      engine.player_settlement_site = (player, unit, q, r, reserved, founding) =>
        this.g.player_settlement_site!(player, unit, q, r, reserved, founding);
    }
    if (typeof proto?.player_site_blockers === 'function') {
      engine.player_site_blockers = (player) => this.g.player_site_blockers!(player);
    }
    if (typeof proto?.player_units_can_reach === 'function') {
      engine.player_units_can_reach = (player, units, q, r) =>
        this.g.player_units_can_reach!(player, units, q, r);
    }
    if (typeof proto?.player_city_fire_on_unit === 'function') {
      let lookup: ReturnType<typeof cityFireSnapshot> | undefined;
      engine.player_city_fire_on_unit = (player, unit) => {
        if (fireJson && player === view.me) {
          if (lookup === undefined) lookup = cityFireSnapshot(view, fireJson);
          const hit = lookup?.(unit);
          if (hit !== undefined) return hit;
        }
        return this.g.player_city_fire_on_unit!(player, unit);
      };
    }
    return engine;
  }

  /**
   * Ensure the Worker holds the current generation's game state.
   * Returns `false` (and permanently disables the Worker) if Worker startup, WASM fetch/init,
   * or the initial `load` RPC fails, so callers can fall back to the unchanged main-thread engine.
   * Rethrows `WasmWorkerCancelledError` if superseded by a newer state or explicit cancellation.
   */
  private async ensureWorkerSynced(): Promise<boolean> {
    if (!this.worker?.available) {
      this.markWorkerDesynced();
      return false;
    }
    switch (this.syncState.phase) {
      case 'uninitialized':
        throw new Error('No game in progress');
      case 'disposed':
        throw new Error('WASM client disposed');
      case 'in-sync':
        return true;
      case 'worker-syncing':
        return this.syncState.promise;
      case 'main-deferred':
        if (this.syncState.workerSynced) return true;
        return this.startWorkerSync(this.syncState.game, this.syncState.pendingSave, this.syncState.pendingSave);
      case 'main-ahead': {
        const game = this.syncState.game;
        const saveJson = this.save();
        return this.startWorkerSync(game, saveJson, null);
      }
    }
  }

  private startWorkerSync(game: WasmGame, saveJson: string, pendingSave: string | null): Promise<boolean> {
    const worker = this.worker!;
    const initialState = this.syncState;
    const gen = this.generation;
    const epoch = worker.requestEpoch;
    let syncPromise!: Promise<boolean>;
    syncPromise = worker.call('load', { saveJson })
      .then(() => {
        if (
          this.syncState.phase !== 'worker-syncing' ||
          this.syncState.promise !== syncPromise ||
          this.generation !== gen ||
          worker.requestEpoch !== epoch
        ) {
          throw new WasmWorkerCancelledError();
        }
        this.syncState = this.syncState.pendingSave !== null
          ? { phase: 'main-deferred', game: this.syncState.game, pendingSave: this.syncState.pendingSave, workerSynced: true }
          : { phase: 'in-sync', game: this.syncState.game, generation: gen };
        return true;
      })
      .catch((err) => {
        const activeSync = this.syncState.phase === 'worker-syncing' && this.syncState.promise === syncPromise
          ? this.syncState
          : null;
        if (isWorkerCancelledError(err) || !activeSync || this.generation !== gen || worker.requestEpoch !== epoch) {
          if (activeSync) {
            this.syncState = activeSync.pendingSave !== null
              ? { phase: 'main-deferred', game: activeSync.game, pendingSave: activeSync.pendingSave, workerSynced: false }
              : { phase: 'main-ahead', game: activeSync.game };
          }
          throw isWorkerCancelledError(err) ? err : new WasmWorkerCancelledError();
        }
        worker.disable(err instanceof Error ? err : new Error(String(err)));
        const current = this.currentSyncState();
        if (
          current.phase !== 'worker-syncing' ||
          current.promise !== syncPromise ||
          this.generation !== gen ||
          worker.requestEpoch !== epoch
        ) {
          throw new WasmWorkerCancelledError();
        }
        this.syncState = current.pendingSave !== null
          ? { phase: 'main-deferred', game: current.game, pendingSave: current.pendingSave, workerSynced: false }
          : { phase: 'main-ahead', game: current.game };
        return false;
      });
    if (
      this.currentSyncState() === initialState &&
      this.generation === gen &&
      worker.requestEpoch === epoch
    ) {
      this.syncState = { phase: 'worker-syncing', game, generation: gen, promise: syncPromise, pendingSave };
    }
    return syncPromise;
  }

  cancelPending(reason = 'Operation cancelled'): void {
    this.worker?.invalidate(reason);
    this.markWorkerDesynced();
  }

  async newGame(setup: GameSetup): Promise<void> {
    if (this.syncState.phase === 'disposed') throw new Error('WASM client disposed');
    const replacement = new this.Game(JSON.stringify(setup));
    const previous = this.currentGame;
    this.mutateMainAhead(replacement, 'New game started', true);
    previous?.free?.();
  }

  async standardSetup(seed: string, f1: Faction, f2: Faction, n1: string, n2: string): Promise<GameSetup> {
    return JSON.parse(this.Game.standard_setup(seed, f1, f2, n1, n2));
  }

  view(player: number): PlayerView {
    const g = this.g;
    const gen = this.generation;
    const v = JSON.parse(g.view(player)) as PlayerView;
    this.liveViews.set(v, { generation: gen, player });
    registerLiveView(v, player, g, () => this.currentGame === g && this.generation === gen);
    return v;
  }

  observerView(): PlayerView {
    const g = this.g;
    if (typeof g.observer_view === 'function') {
      const gen = this.generation;
      const v = JSON.parse(g.observer_view()) as PlayerView;
      registerLiveObserverView(v, v.me, g, () => this.currentGame === g && this.generation === gen);
      return v;
    }
    return this.view(0);
  }

  observerViewFor(player: number): PlayerView {
    const g = this.g;
    if (typeof g.observer_view_for === 'function') {
      const gen = this.generation;
      const v = JSON.parse(g.observer_view_for(player)) as PlayerView;
      registerLiveObserverView(v, v.me, g, () => this.currentGame === g && this.generation === gen);
      return v;
    }
    return this.observerView();
  }

  hash(): string { return this.g.hash(); }

  // Training mode (`training.ts`): the engine's battle search for this turn.
  trainingBegin(capMs: number): TrainingProgress | null {
    return this.g.training_begin ? JSON.parse(this.g.training_begin(capMs)) : null;
  }
  trainingStep(maxRollouts: number, elapsedMs: number): TrainingProgress | null {
    return JSON.parse(this.g.training_step!(maxRollouts, elapsedMs));
  }
  trainingFinish(elapsedMs: number): TrainingFinish | null {
    return JSON.parse(this.g.training_finish!(elapsedMs));
  }
  trainingGameId(): string { return this.g.training_game_id?.() ?? 'unknown'; }

  settlementSites(view: PlayerView, unit: number, reserved: Hex[]): SettlementScore[] {
    const livePlayer = this.isLiveView(view);
    if (livePlayer !== null && this.g.player_settlement_sites) {
      return JSON.parse(this.g.player_settlement_sites(livePlayer, unit, JSON.stringify(reserved)));
    }
    return JSON.parse(this.Game.settlement_sites(JSON.stringify(view), unit, JSON.stringify(reserved)));
  }

  settlementSite(view: PlayerView, unit: number, pos: Hex, reserved: Hex[]): SettlementSite | null {
    const livePlayer = this.isLiveView(view);
    if (livePlayer !== null && this.g.player_settlement_site) {
      return JSON.parse(this.g.player_settlement_site(livePlayer, unit, pos.q, pos.r, JSON.stringify(reserved)));
    }
    return JSON.parse(this.Game.settlement_site(JSON.stringify(view), unit, pos.q, pos.r, JSON.stringify(reserved)));
  }

  siteBlocker(view: PlayerView, pos: Hex): SiteBlocker | null {
    const livePlayer = this.isLiveView(view);
    if (livePlayer !== null && this.g.player_site_blocker) {
      return JSON.parse(this.g.player_site_blocker(livePlayer, pos.q, pos.r));
    }
    return JSON.parse(this.Game.site_blocker(JSON.stringify(view), pos.q, pos.r));
  }

  validate(player: number, orders: Order[]): OrderError[] {
    return JSON.parse(this.g.validate(player, JSON.stringify(orders)));
  }

  forecast(player: number, unit: number, target: Hex, mode: AttackMode, pendingPromotions?: PendingPromotion[], pendingWars?: number[]): BattleForecast | null {
    const [promos, wars] = projections(pendingPromotions, pendingWars);
    const s = wars !== undefined
      ? this.g.forecast(player, unit, target.q, target.r, mode, promos, wars)
      : promos !== undefined
        ? this.g.forecast(player, unit, target.q, target.r, mode, promos)
        : this.g.forecast(player, unit, target.q, target.r, mode);
    if (!s || s === 'null') return null;
    return JSON.parse(s);
  }

  assault(player: number, unit: number, target: Hex, mode: AttackMode, alongside: AlongsideAttack[], pendingPromotions?: PendingPromotion[], pendingWars?: number[], movement?: AssaultMovement): CityAssaultForecast | null {
    const [promos, wars] = projections(pendingPromotions, pendingWars);
    const s = this.g.assault(player, unit, target.q, target.r, mode, JSON.stringify(alongside), promos, wars, JSON.stringify(movement));
    if (!s || s === 'null') return null;
    return JSON.parse(s);
  }

  combinedForecast(player: number, target: Hex, attacks: CombinedAttackInput[], _queueRevision?: number, departing?: number[], pendingPromotions?: PendingPromotion[], pendingWars?: number[]): CombinedUnitForecast | null {
    if (typeof this.g.combined_forecast !== 'function') return null;
    const dep = departing && departing.length > 0 ? JSON.stringify(departing) : undefined;
    const [promos, wars] = projections(pendingPromotions, pendingWars);
    const s = wars !== undefined
      ? this.g.combined_forecast(player, target.q, target.r, JSON.stringify(attacks), dep, promos, wars)
      : promos !== undefined
        ? this.g.combined_forecast(player, target.q, target.r, JSON.stringify(attacks), dep, promos)
        : dep !== undefined
          ? this.g.combined_forecast(player, target.q, target.r, JSON.stringify(attacks), dep)
          : this.g.combined_forecast(player, target.q, target.r, JSON.stringify(attacks));
    if (!s || s === 'null') return null;
    return JSON.parse(s);
  }

  razeLostAircraft(player: number, city: number, orders: readonly Order[]): number[] | null {
    const lost = this.g.player_raze_lost_aircraft?.(player, city, JSON.stringify(orders));
    return lost === undefined ? null : JSON.parse(lost) as number[] | null;
  }

  dealQuoteCapabilities(): DealQuoteCapabilities {
    const proto = this.currentGame ?? (this.Game.prototype as Partial<WasmGame> | undefined);
    const deals = typeof proto?.suggest_deal_gold === 'function' || typeof proto?.suggest_trade_gold === 'function';
    const trade = typeof proto?.suggest_trade_gold === 'function';
    return { deals, gpt: deals, trade, teammates: deals };
  }

  dealQuote(
    from: number,
    to: number,
    kind: TreatyKind,
    goldPerTurn = 0,
    resources: readonly import('./types').ResourceTerm[] = [],
    foodPerTurn = 0,
  ): QueryResult<DealSuggestion> {
    const needsTrade = foodPerTurn !== 0 || resources.length > 0 || kind === 'Trade';
    if (needsTrade) {
      if (typeof this.g.suggest_trade_gold !== 'function') return { status: 'unsupported' };
      return {
        status: 'done',
        value: JSON.parse(
          this.g.suggest_trade_gold(from, to, kind, goldPerTurn, JSON.stringify(resources), foodPerTurn),
        ) as DealSuggestion,
      };
    }
    if (typeof this.g.suggest_deal_gold === 'function') {
      return { status: 'done', value: JSON.parse(this.g.suggest_deal_gold(from, to, kind, goldPerTurn)) as DealSuggestion };
    }
    if (typeof this.g.suggest_trade_gold === 'function') {
      return {
        status: 'done',
        value: JSON.parse(this.g.suggest_trade_gold(from, to, kind, goldPerTurn, '[]', 0)) as DealSuggestion,
      };
    }
    return { status: 'unsupported' };
  }

  settlementAnswer(from: number, to: number, cities: readonly number[], concession: Concession | null = null): QueryResult<boolean | null> {
    if (typeof this.g.settlement_answer !== 'function') return { status: 'unsupported' };
    return { status: 'done', value: JSON.parse(this.g.settlement_answer(from, to, JSON.stringify(cities), JSON.stringify(concession))) as boolean | null };
  }

  settlementFill(from: number, request: SettlementFillRequest): QueryResult<SettlementFill | null> {
    if (typeof this.g.settlement_fill !== 'function') return { status: 'unsupported' };
    return { status: 'done', value: JSON.parse(this.g.settlement_fill(from, JSON.stringify(request))) as SettlementFill | null };
  }

  endTurn(humanOrders: Record<number, Order[]>): TurnResult {
    const g = this.g;
    const res = JSON.parse(g.end_turn(JSON.stringify(humanOrders))) as TurnResult;
    this.mutateMainAhead(g, 'Turn resolved synchronously', true);
    return res;
  }

  planAhead(): number {
    return this.g.plan_ahead?.() ?? 0;
  }

  async planAheadAsync(): Promise<number | null> {
    if (!this.worker?.available) return null;
    const gen = this.generation;
    const epoch = this.worker.requestEpoch;
    if (!(await this.ensureWorkerSynced())) {
      if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
      return null;
    }
    if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
    const { left } = await this.worker.call('planAhead', undefined);
    if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
    return left;
  }

  async endTurnAsync(humanOrders: Record<number, Order[]>, options: EndTurnAsyncOptions = {}): Promise<EndTurnAsyncResult> {
    if (!this.worker?.available) {
      return this.endTurnSyncFallback(humanOrders, options);
    }
    const gen = this.generation;
    const startEpoch = this.worker.requestEpoch;
    if (!(await this.ensureWorkerSynced())) {
      if (this.generation !== gen || this.worker.requestEpoch !== startEpoch) throw new WasmWorkerCancelledError();
      return this.endTurnSyncFallback(humanOrders, options);
    }
    if (this.generation !== gen || this.worker.requestEpoch !== startEpoch) throw new WasmWorkerCancelledError();
    const req: WorkerEndTurnRequest = {
      humanOrdersJson: JSON.stringify(humanOrders),
      viewsFor: options.viewsFor ?? [0],
      observerView: options.observerView,
      turnTime: options.turnTime,
      frameTimeJson: options.frameTime ? JSON.stringify(options.frameTime) : undefined,
      includeArchive: options.includeArchive,
      includePublicArchive: options.includePublicArchive,
    };
    const epoch = this.worker.requestEpoch;
    let res: WorkerEndTurnResponse;
    try {
      res = await this.worker.call('endTurn', req);
    } catch (error) {
      // The Worker may have advanced its game before throwing (e.g. while building a view):
      // force it to reload from the last accepted snapshot before its next use.
      if (this.generation === gen && this.worker.requestEpoch === epoch) {
        this.cancelPending('Worker turn failed');
      }
      throw error;
    }
    if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
    if (res.save === null) {
      // Without a serialized snapshot we cannot advance the retained main-thread WasmGame
      // to match the Worker. Disable the Worker and replay the turn deterministically on
      // the unchanged main-thread engine so all synchronous queries stay coherent.
      this.worker.disable(new Error(res.saveError ?? 'Worker could not serialize save'));
      if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
      this.markWorkerDesynced();
      return this.endTurnSyncFallback(humanOrders, options);
    }
    // Parse in steps spread over drawn frames, while the finished turn still stands everywhere. The client moves to
    // the new state below, in the same task that publishes it.
    let result: TurnResult;
    const views: PlayerView[] = [];
    try {
      // A load, a new game, an exit or a closed client during the wait supersedes this turn, as it does in flight.
      const current = () => {
        if (this.generation !== gen || this.worker?.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
      };
      let began = performance.now();
      const pause = async () => {
        await afterNextFrame();
        current();
        began = performance.now();
      };
      const share = async () => { if (options.prepare && performance.now() - began >= STEP_MS) await pause(); };
      result = JSON.parse(res.resultJson) as TurnResult;
      for (const json of res.viewsJson) {
        await share();
        current();
        views.push(JSON.parse(json) as PlayerView);
      }
      for (const step of options.prepare ?? []) {
        await share();
        current();
        try { step(result, views); } catch (error) { console.warn('legatum: early turn work failed', error); }
      }
      if (options.prepare) await pause();
      current();
    } catch (error) {
      // The Worker has resolved a turn this client did not take: it must be loaded again before its next use.
      if (this.generation === gen && this.worker.requestEpoch === epoch) {
        this.cancelPending('Worker turn discarded');
      }
      throw error;
    }
    const retainedGame = this.currentGame;
    if (!retainedGame) throw new WasmWorkerCancelledError();
    this.generation++;
    const nextGen = this.generation;
    this.syncState = {
      phase: 'main-deferred',
      game: retainedGame,
      pendingSave: res.save,
      workerSynced: this.worker.available,
    };
    this.saveCache = { kind: 'saved', json: res.save };
    this.lastArchive = res.archiveJson ?? null;
    this.lastPublicArchive = res.publicArchiveJson ?? null;
    const isCurrent = () => this.generation === nextGen;
    const isReportReady = () => !this.isMainDeferred;
    const bindPrecomputedReports = (v: PlayerView, seatedIndex: number, expectedPlayer: number) => {
      const seated = expectedPlayer === v.me && Array.isArray(res.gameReportsJson)
        ? res.gameReportsJson[seatedIndex]
        : null;
      if (typeof seated === 'string' && seated.length > 0 && seated !== 'null') {
        registerPrecomputedReport(v, false, seated, isCurrent);
      }
      if (
        typeof res.neutralGameReportJson === 'string' &&
        res.neutralGameReportJson.length > 0 &&
        res.neutralGameReportJson !== 'null'
      ) {
        registerPrecomputedReport(v, true, res.neutralGameReportJson, isCurrent);
      }
    };
    if (!options.observerView) {
      for (const [i, v] of views.entries()) {
        const fire = req.viewsFor[i] === v.me && Array.isArray(res.cityFireJson) ? res.cityFireJson[i] : null;
        const liveEngine = this.createLiveViewEngine(v, fire);
        this.liveViews.set(v, { generation: nextGen, player: v.me });
        registerLiveView(v, v.me, liveEngine, isCurrent, isReportReady);
        bindPrecomputedReports(v, i, req.viewsFor[i]);
      }
    } else {
      const proto = this.currentGame ?? (this.Game.prototype as Partial<WasmGame> | undefined);
      const reportEngine: LiveReportEngine | null = typeof proto?.player_game_report === 'function'
        ? {
            player_game_report: (player, neutral) =>
              this.g.player_game_report!(player, neutral),
          }
        : null;
      for (const [i, v] of views.entries()) {
        if (reportEngine) {
          registerLiveObserverView(v, v.me, reportEngine, isCurrent, isReportReady);
        }
        bindPrecomputedReports(v, i, 0);
      }
    }
    return {
      result,
      views,
      save: res.save,
      saveError: null,
      archive: res.archiveJson ?? null,
      publicArchive: res.publicArchiveJson ?? null,
    };
  }

  private endTurnSyncFallback(humanOrders: Record<number, Order[]>, options: EndTurnAsyncOptions): EndTurnAsyncResult {
    const result = this.endTurn(humanOrders);
    if (options.turnTime) {
      try {
        const t = options.turnTime;
        this.recordTurnTime(t.turn, t.endedAt, t.activeSeconds, t.era, t.sessionId, t.workloadJson);
      } catch { /* non-fatal */ }
    }
    if (options.frameTime) {
      try { this.recordFrameTime(options.frameTime); } catch { /* non-fatal */ }
    }
    const views = options.observerView
      ? [this.observerView()]
      : (options.viewsFor ?? [0]).map((p) => this.view(p));
    let save: string | null = null;
    let saveError: string | null = null;
    try {
      save = this.save();
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
      this.saveCache = { kind: 'error', message: saveError };
    }
    const archive = options.includeArchive || result.finished ? this.archive() : null;
    const publicArchive = options.includePublicArchive || result.finished ? this.publicArchive() : null;
    return { result, views, save, saveError, archive, publicArchive };
  }

  cachedSave(): string | null {
    return this.saveCache.kind === 'saved' ? this.saveCache.json : null;
  }

  async saveAsync(): Promise<string> {
    if (this.saveCache.kind === 'saved') return this.saveCache.json;
    if (this.saveCache.kind === 'error') throw new Error(this.saveCache.message);
    if (!this.worker?.available) return this.save();
    const gen = this.generation;
    const epoch = this.worker.requestEpoch;
    if (!(await this.ensureWorkerSynced())) {
      if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
      return this.save();
    }
    if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
    const { save } = await this.worker.call('save', undefined);
    if (this.generation !== gen || this.worker.requestEpoch !== epoch) throw new WasmWorkerCancelledError();
    this.saveCache = { kind: 'saved', json: save };
    return save;
  }

  save(): string {
    if (this.saveCache.kind === 'saved') return this.saveCache.json;
    if (this.saveCache.kind === 'error') throw new Error(this.saveCache.message);
    const s = this.g.save();
    this.saveCache = { kind: 'saved', json: s };
    return s;
  }

  archive(): string {
    if (this.lastArchive !== null) return this.lastArchive;
    return this.g.archive();
  }
  publicArchive(): string {
    if (this.lastPublicArchive !== null) return this.lastPublicArchive;
    return this.g.public_archive ? this.g.public_archive() : this.g.archive();
  }
  recordTurnTime(turn: number, endedAt: string, activeSeconds: number, era: number, sessionId: string, workloadJson?: string) {
    const g = this.g;
    g.record_turn_time?.(turn, endedAt, activeSeconds, era, sessionId, workloadJson);
    this.mutateMainAhead(g, 'Turn time recorded', false);
  }
  recordFrameTime(time: TurnFrameTime) {
    const g = this.g;
    g.record_frame_time?.(JSON.stringify(time));
    this.mutateMainAhead(g, 'Frame time recorded', false);
  }
  forkArchive(): void {
    const g = this.g;
    g.fork_archive();
    this.mutateMainAhead(g, 'Archive forked', false);
  }

  continueAfterVictory(): void {
    const g = this.g;
    if (typeof g.continue_after_victory !== 'function') {
      throw new Error('This engine build does not support continuing after victory.');
    }
    g.continue_after_victory();
    this.mutateMainAhead(g, 'Continued after victory', true);
  }

  endEarly(): void {
    const g = this.g;
    if (typeof g.end_early !== 'function') throw new Error('This engine build cannot end a game early.');
    g.end_early();
    this.mutateMainAhead(g, 'Game ended', true);
  }

  load(json: string): void {
    if (this.syncState.phase === 'disposed') throw new Error('WASM client disposed');
    const replacement = this.Game.load(json);
    const previous = this.currentGame;
    this.mutateMainAhead(replacement, 'Save loaded', true);
    previous?.free?.();
  }

  dispose(): void {
    if (this.syncState.phase === 'disposed') return;
    const previous = this.currentGame;
    this.syncState = { phase: 'disposed' };
    this.generation++;
    this.clearDerivedCaches();
    this.worker?.dispose();
    previous?.free?.();
  }
}

/** The forecast projections as the engine takes them: queued promotions and this turn's War declarations (#2099), JSON or omitted. */
function projections(pendingPromotions?: PendingPromotion[], pendingWars?: number[]): [string | undefined, string | undefined] {
  return [
    pendingPromotions && pendingPromotions.length > 0 ? JSON.stringify(pendingPromotions) : undefined,
    pendingWars && pendingWars.length > 0 ? JSON.stringify(pendingWars) : undefined,
  ];
}
