// @vitest-environment happy-dom
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const hoisted = vi.hoisted(() => {
  vi.stubEnv('VITE_LEGATUM_GAMES_URL', 'https://games.example');
  vi.stubGlobal('__BUILD_LABEL__', 'test');
  vi.stubGlobal('__BUILD_DESCRIBE__', 'test');
  vi.stubGlobal('__RULES_VERSION__', 1);
  return {
    recordGameHistory: vi.fn().mockResolvedValue(undefined),
    abandonGameHistory: vi.fn().mockResolvedValue(undefined),
  };
});

import type { GameClient } from './client';
import { coopVsAiSetup } from './gameSetup';
import { autosavesSettled, resetAutosaveStoreForTests } from './platform/autosaveStore';
import { getPerfSummary, resetGamePerf } from './perfTelemetry';
import { registerMapCamera } from './map/camera';
import { useGame } from './store';
import type { PlayerView, TurnResult } from './types';

let clockMs = 1000;
let nextClient: GameClient;

vi.mock('./platform/archive', () => ({
  recordGameHistory: (...args: unknown[]) => hoisted.recordGameHistory(...args),
  abandonGameHistory: (...args: unknown[]) => hoisted.abandonGameHistory(...args),
}));
vi.mock('./client', async (orig) => ({
  ...(await orig<typeof import('./client')>()),
  createClient: async () => nextClient,
}));
vi.mock('./settlement', () => ({
  registerLiveView: () => {},
  settlementSites: () => [],
  settlementSite: () => null,
  siteBlocker: () => null,
  siteBlockers: () => [],
}));
vi.mock('./combat', () => ({
  CITY_HEAL: 15,
  CITY_HP: 100,
  cityCanFire: () => false,
  previewForecast: () => null,
  previewAssault: () => null,
}));
vi.mock('./wasmClient', () => ({
  wasmAvailable: () => true,
  loadedWasmModule: () => null,
  loadWasmModule: async () => ({}),
  createWasmClient: async () => nextClient,
}));
vi.mock('./ui/forecastWarnings', () => ({
  idleCitiesNeedingProduction: () => [],
  disbandUnitLabel: () => null,
  occupationRefusal: () => null,
  occupationRangedRefusal: () => null,
  occupationSelectionNotice: () => null,
}));

function makeView(turn: number, opts?: { me?: number; observer?: boolean; god?: boolean }): PlayerView {
  const me = opts?.god ? 0 : (opts?.me ?? 0);
  const observer = opts?.observer ?? false;
  const tiles = observer
    ? [
        { pos: { q: 0, r: 0 }, terrain: 'Grassland', explored: opts?.god ? true : me === 0, visible: opts?.god ? true : me === 0, owner: 0 },
        { pos: { q: 1, r: 0 }, terrain: 'Grassland', explored: opts?.god ? true : me === 1, visible: opts?.god ? true : me === 1, owner: 1 },
      ]
    : [];
  return {
    me,
    team: me,
    turn,
    finished: false,
    winner: null,
    win_reason: null,
    victory: { vp_target: 100, vp_hold_turns: 5, max_turns: 300, teams: [] },
    map_width: 10,
    map_height: 10,
    rules_version: 1,
    players: [
      { id: 0, name: 'Player 1', faction: 'India', team: 0, is_human: !observer, alive: true, eliminated: false, era: 1, gold: 50, science: 0, culture: 0, vp: 0, cities: 1, units: 1, techs: [], researching: null, diplomacy: {} },
      { id: 1, name: 'AI 2', faction: 'Rome', team: 1, is_human: false, alive: true, eliminated: false, era: 1, gold: 50, science: 0, culture: 0, vp: 0, cities: 1, units: 1, techs: [], researching: null, diplomacy: {} },
    ],
    tiles,
    cities: [
      { id: 1, owner: 0, name: 'Delhi', pos: { q: 2, r: 2 }, is_capital: true, hp: 100, max_hp: 100, pop: 1, food: 0, food_needed: 10, production: null, prod_progress: 0, buildings: [], territory: [{ q: 2, r: 2 }] },
    ],
    units: [],
    diplomacy: [],
    trade_routes: [],
    wonders: [],
    available_techs: [],
    available_projects: [],
    goals: [],
    offers: [],
    events: [],
    messages: [],
  } as unknown as PlayerView;
}

class StubGameClient implements GameClient {
  readonly kind = 'wasm' as const;
  private turn = 1;
  constructor(
    readonly gameId: string,
    private readonly timings: { endTurnMs?: number; viewMs?: number; saveMs?: number; observer?: boolean } = {},
  ) {}
  protected get isObserverMode(): boolean { return this.timings.observer ?? false; }
  async newGame() { this.turn = 1; }
  async standardSetup() { return coopVsAiSetup('1', [{ name: 'Player 1', faction: 'India' }]); }
  view(player = 0): PlayerView {
    clockMs += this.timings.viewMs ?? 0;
    return makeView(this.turn, { me: player, observer: this.isObserverMode });
  }
  observerView(): PlayerView {
    clockMs += this.timings.viewMs ?? 0;
    return makeView(this.turn, { me: 0, observer: this.isObserverMode, god: true });
  }
  validate() { return []; }
  forecast() { return null; }
  assault() { return null; }
  combinedForecast() { return null; }
  razeLostAircraft() { return null; }
  dealQuote() { return { status: 'unsupported' as const }; }
  dealQuoteCapabilities() { return { deals: false, gpt: false, trade: false, teammates: false }; }
  settlementAnswer() { return { status: 'done' as const, value: null }; }
  settlementFill() { return { status: 'done' as const, value: null }; }
  endTurn(): TurnResult {
    clockMs += this.timings.endTurnMs ?? 0;
    this.turn += 1;
    return { turn: this.turn, events: [], finished: false, winner: null, win_reason: null } as unknown as TurnResult;
  }
  save(): string {
    clockMs += this.timings.saveMs ?? 0;
    return JSON.stringify({ turn: this.turn, game_id: this.gameId });
  }
  load() {}
  hash() { return `h-${this.gameId}-${this.turn}`; }
  archive(): string {
    return JSON.stringify({ metadata: { game_id: this.gameId, turn_count: this.turn - 1, finished_at: null, outcome: 'in_progress' }, tape: { turns: [] } });
  }
  publicArchive(): string { return this.archive(); }
}

let rafId = 0;
let rafQueue: Map<number, FrameRequestCallback>;
let capturedRafCallbacks: FrameRequestCallback[];
let cancelledRafIds: number[];
let hidden = false;

beforeEach(() => {
  resetAutosaveStoreForTests();
  resetGamePerf();
  hoisted.recordGameHistory.mockClear();
  hoisted.abandonGameHistory.mockClear();
  clockMs = 1000;
  rafId = 0;
  rafQueue = new Map();
  capturedRafCallbacks = [];
  cancelledRafIds = [];
  hidden = false;

  vi.stubGlobal('indexedDB', new IDBFactory());
  const storage = new Map<string, string>();
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => storage.get(k) ?? null,
    setItem: (k: string, v: string) => { storage.set(k, v); },
    removeItem: (k: string) => { storage.delete(k); },
  });
  vi.spyOn(performance, 'now').mockImplementation(() => clockMs);
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => {
    const id = ++rafId;
    rafQueue.set(id, cb);
    capturedRafCallbacks.push(cb);
    return id;
  });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => {
    cancelledRafIds.push(id);
    rafQueue.delete(id);
  });
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => hidden });
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(async () => {
  await autosavesSettled();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.stubGlobal('__BUILD_LABEL__', 'test');
  vi.stubGlobal('__BUILD_DESCRIBE__', 'test');
});

it('uploads a game at turn zero, and again as abandoned when a new game replaces it', async () => {
  const setup = coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]);
  nextClient = new StubGameClient('web-first');
  await useGame.getState().startGame(setup);
  const first = JSON.parse(hoisted.recordGameHistory.mock.calls[0][0] as string);
  expect(first.metadata.turn_count).toBe(0);

  nextClient = new StubGameClient('web-next');
  await useGame.getState().startGame(setup);
  const abandoned = JSON.parse(hoisted.abandonGameHistory.mock.calls[0][0] as string);
  const next = JSON.parse(hoisted.recordGameHistory.mock.calls[1][0] as string);
  expect(abandoned.metadata.game_id).toBe(first.metadata.game_id);
  expect(next.metadata.game_id).not.toBe(first.metadata.game_id);
});

it('end-turn -> hide/flush before rAF records the turn, attaches autosave IO, and ignores late rAF', async () => {
  nextClient = new StubGameClient('web-1795310626069-0000000000000001-0000000000000001', { endTurnMs: 40, viewMs: 10, saveMs: 15 });

  await useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().error).toBeNull();
  expect(useGame.getState().views?.[0].turn).toBe(1);
  hoisted.recordGameHistory.mockClear();

  await useGame.getState().toggleReady();
  await vi.waitFor(() => {
    expect(useGame.getState().error).toBeNull();
    expect(useGame.getState().views?.[0].turn).toBe(2);
  }, { timeout: 2000 });

  // Pending rAF has not fired yet.
  expect(getPerfSummary().turns).toEqual({});
  expect(rafQueue.size).toBeGreaterThan(0);

  // Page hides 5 seconds later before rAF ever paints.
  clockMs += 5000;
  hidden = true;
  document.dispatchEvent(new Event('visibilitychange'));

  // Flush finalizes the turn immediately (sync commit, no 5000ms hidden delay),
  // attaches autosave serialization IO (+15ms), and uploads the checkpoint with that turn.
  expect(hoisted.recordGameHistory).toHaveBeenCalledTimes(1);
  const uploaded = JSON.parse(hoisted.recordGameHistory.mock.calls[0][0] as string);
  expect(uploaded.perf.turns.early).toEqual({
    n: 1,
    wasm: { p50: 40, p95: 40, max: 40 },
    io: { p50: 25, p95: 25, max: 25 },
    commit: { p50: 0, p95: 0, max: 0 },
    total: { p50: 65, p95: 65, max: 65 },
  });

  // Even if a stale rAF callback fires later when the tab resumes, it is a no-op.
  clockMs += 2000;
  for (const cb of capturedRafCallbacks) cb(clockMs);
  expect(getPerfSummary().turns.early?.n).toBe(1);
  expect(getPerfSummary().turns.early?.commit.max).toBe(0);
});

it('end-turn -> replace game (afterLoad) before rAF cancels pending turn so it never leaks into new game', async () => {
  const game1Id = 'web-1795310626069-0000000000000001-0000000000000001';
  const game2Id = 'web-1795310626069-0000000000000002-0000000000000002';
  nextClient = new StubGameClient(game1Id, { endTurnMs: 55, viewMs: 12, saveMs: 8 });

  await useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().error).toBeNull();
  await useGame.getState().toggleReady();
  await vi.waitFor(() => {
    expect(useGame.getState().error).toBeNull();
    expect(useGame.getState().views?.[0].turn).toBe(2);
  }, { timeout: 2000 });

  // Capture Game 1's pending rAF callbacks before replacing the game.
  const game1Callbacks = capturedRafCallbacks.slice();
  const pendingIdsBeforeReplace = Array.from(rafQueue.keys());
  expect(pendingIdsBeforeReplace.length).toBeGreaterThan(0);

  // Replace with Game 2 BEFORE Game 1's rAF fires.
  nextClient = new StubGameClient(game2Id, { endTurnMs: 10, viewMs: 2, saveMs: 3 });
  await useGame.getState().startGame(coopVsAiSetup('8', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().error).toBeNull();

  // Pending rAF from Game 1 was cancelled.
  expect(cancelledRafIds.some((id) => pendingIdsBeforeReplace.includes(id))).toBe(true);

  // Even if Game 1's captured rAF callbacks still run, Game 2's collector remains empty.
  clockMs += 100;
  for (const cb of game1Callbacks) cb(clockMs);
  expect(getPerfSummary().turns).toEqual({});
});

class DeferredWorkerStubClient extends StubGameClient {
  readonly usesWorker = true;
  private deferred: {
    resolve: (res: import('./client').EndTurnAsyncResult) => void;
    reject: (err: unknown) => void;
    cancelled: boolean;
    nextTurn: number;
    endTurnMs: number;
    opts?: import('./client').EndTurnAsyncOptions;
  } | null = null;
  private cached: string | null = null;

  constructor(
    gameId: string,
    private readonly workerTimings: { endTurnMs?: number; viewMs?: number; saveMs?: number; observer?: boolean } = {},
  ) {
    super(gameId, workerTimings);
  }

  cachedSave(): string | null { return this.cached; }

  override save(): string {
    if (this.cached !== null) return this.cached;
    return super.save();
  }

  cancelPending(): void {
    if (this.deferred) {
      this.deferred.cancelled = true;
      const d = this.deferred;
      this.deferred = null;
      const err = Object.assign(new Error('WASM worker request cancelled'), { cancelled: true });
      d.reject(err);
    }
  }

  endTurnAsync(_humanOrders?: unknown, opts?: import('./client').EndTurnAsyncOptions): Promise<import('./client').EndTurnAsyncResult> {
    return new Promise((resolve, reject) => {
      const curTurn = JSON.parse(super.save()).turn as number;
      this.deferred = {
        resolve,
        reject,
        cancelled: false,
        nextTurn: curTurn + 1,
        endTurnMs: this.workerTimings.endTurnMs ?? 35,
        opts,
      };
    });
  }

  deliverWorkerResponse(search?: boolean, early?: (result: TurnResult, views: PlayerView[], prepare: NonNullable<import('./client').EndTurnAsyncOptions['prepare']>) => void): void {
    const d = this.deferred;
    if (!d) return;
    this.deferred = null;
    if (d.cancelled) return;
    const result = super.endTurn();
    const views = d.opts?.observerView
      ? [makeView(d.nextTurn, { me: 0, observer: this.isObserverMode, god: true })]
      : (d.opts?.viewsFor ?? [0]).map((p) => makeView(d.nextTurn, { me: p, observer: this.isObserverMode }));
    if (search !== undefined) for (const view of views) view.players[1].search = search;
    const save = super.save();
    this.cached = save;
    early?.(result, views, d.opts?.prepare ?? []);
    d.resolve({ result, views, save });
  }
}

it.each(['early', 'early, then the seat changed its eyes', 'at landing'] as const)('publishes the same report for a turn worked out %s', async (when) => {
  const client = new DeferredWorkerStubClient('web-1795310626069-0000000000000001-0000000000000001');
  nextClient = client;
  await useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]));
  await useGame.getState().toggleReady();
  const shown = useGame.getState().views, before = useGame.getState().report;
  const founded = { type: 'CityFounded', city: 1, owner: 0, name: 'Delhi', at: { q: 2, r: 2 } };
  client.deliverWorkerResponse(undefined, (result, views, prepare) => {
    result.events_by_player = { 0: [founded] } as never;
    if (when === 'at landing') return;
    for (const step of prepare) {
      step(result, views);
      // Nothing of the new turn shows until it is published.
      expect(useGame.getState().views).toBe(shown);
      expect(useGame.getState().report).toBe(before);
    }
    if (when !== 'early') useGame.setState({ spectator: { ...useGame.getState().spectator } });
  });
  await vi.waitFor(() => expect(useGame.getState().views?.[0].turn).toBe(2));
  const { report } = useGame.getState();
  expect(report?.events).toEqual([[founded]]);
  expect(report).toMatchObject({ turn: 2, lines: [[expect.objectContaining({ text: 'You founded Delhi' })]], moments: [expect.any(Array)], alarms: [[]], hits: [expect.anything()] });
});

it('loads the landed turn into the engine once the map is at rest, not while it pans', async () => {
  const client = Object.assign(new DeferredWorkerStubClient('web-1795310626069-0000000000000001-0000000000000001'), { warm: vi.fn() });
  nextClient = client;
  await useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]));
  let x = 0, panning = true;
  const unregister = registerMapCamera({ viewport: () => ({ x: panning ? ++x : x, y: 0, zoom: 1, w: 100, h: 100 }), center: () => {}, wholeMap: () => {} });
  await useGame.getState().toggleReady();
  client.deliverWorkerResponse();
  await vi.waitFor(() => expect(useGame.getState().views?.[0].turn).toBe(2));
  await new Promise((r) => setTimeout(r, 900));
  expect(client.warm).not.toHaveBeenCalled();
  panning = false;
  await vi.waitFor(() => expect(client.warm).toHaveBeenCalledTimes(1), { timeout: 2000 });
  unregister();
});

it.each([undefined, false, true])('checks Training only for worker seats requesting search (%s)', async (search) => {
  const client = Object.assign(new DeferredWorkerStubClient('web-1795310626069-0000000000000001-0000000000000001'), {
    trainingBegin: vi.fn(() => null),
  });
  nextClient = client;
  await useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]));
  client.trainingBegin.mockClear();

  await useGame.getState().toggleReady();
  client.deliverWorkerResponse(search);
  await vi.waitFor(() => expect(useGame.getState().views?.[0].turn).toBe(2));
  expect(client.trainingBegin).toHaveBeenCalledTimes(search ? 1 : 0);
  expect(useGame.getState().training).toBeNull();
  expect(JSON.parse(client.cachedSave()!).turn).toBe(2);
});

it('worker-resolved turn records perfTelemetry for the current game, and cancelled worker response from replaced game does not leak', async () => {
  const game1Id = 'web-1795310626069-0000000000000001-0000000000000001';
  const game2Id = 'web-1795310626069-0000000000000002-0000000000000002';
  const client1 = new DeferredWorkerStubClient(game1Id, { endTurnMs: 42 });
  nextClient = client1;

  await useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().views?.[0].turn).toBe(1);

  await useGame.getState().toggleReady();
  expect(useGame.getState().busy).toBe('Resolving turn…');
  client1.deliverWorkerResponse();

  await vi.waitFor(() => {
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().busy).toBeNull();
  }, { timeout: 2000 });

  // Flush the pending commit rAF and verify Worker endTurn timing was recorded for Game 1.
  clockMs += 5;
  for (const cb of Array.from(rafQueue.values())) cb(clockMs);
  expect(getPerfSummary().turns.early).toEqual({
    n: 1,
    wasm: { p50: 42, p95: 42, max: 42 },
    io: { p50: 0, p95: 0, max: 0 },
    commit: { p50: 5, p95: 5, max: 5 },
    total: { p50: 47, p95: 47, max: 47 },
  });

  // Start a second worker turn in Game 1, then replace with Game 2 BEFORE Game 1's worker responds.
  await useGame.getState().toggleReady();
  expect(useGame.getState().busy).toBe('Resolving turn…');

  const client2 = new DeferredWorkerStubClient(game2Id, { endTurnMs: 15 });
  nextClient = client2;
  await useGame.getState().startGame(coopVsAiSetup('8', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().views?.[0].turn).toBe(1);

  // Late response from Game 1's worker must not leak into Game 2's perfTelemetry or turn state.
  client1.deliverWorkerResponse();
  await Promise.resolve();
  for (const cb of Array.from(rafQueue.values())) cb(clockMs);
  expect(useGame.getState().views?.[0].turn).toBe(1);
  expect(getPerfSummary().turns).toEqual({});
});

it('exitToTitle during an in-flight Worker turn cancels cleanly so Resume keeps UI, hash, and save on the same turn', async () => {
  const gameId = 'web-1795310626069-0000000000000003-0000000000000003';
  const client = new DeferredWorkerStubClient(gameId, { endTurnMs: 30 });
  nextClient = client;

  await useGame.getState().startGame(coopVsAiSetup('9', [{ name: 'Player 1', faction: 'India' }]));
  const turn1Hash = client.hash();
  const turn1Save = client.save();
  expect(useGame.getState().views?.[0].turn).toBe(1);

  // Start resolving Turn 1 in the Worker, then exit to title before it finishes.
  await useGame.getState().toggleReady();
  expect(useGame.getState().busy).toBe('Resolving turn…');
  useGame.getState().exitToTitle();

  expect(useGame.getState().screen).toBe('title');
  expect(useGame.getState().busy).toBeNull();
  expect(useGame.getState().ready).toEqual([false]);

  // Late delivery from the cancelled worker turn must not advance the client or store.
  client.deliverWorkerResponse();
  await Promise.resolve();

  // Resume returns to the exact same Turn 1 state across UI view, engine hash, and save.
  useGame.getState().goto('game');
  expect(useGame.getState().screen).toBe('game');
  expect(useGame.getState().views?.[0].turn).toBe(1);
  expect(useGame.getState().client?.hash?.()).toBe(turn1Hash);
  expect(useGame.getState().client?.save()).toBe(turn1Save);

  // Ending Turn 1 after Resume resolves cleanly to Turn 2.
  await useGame.getState().toggleReady();
  client.deliverWorkerResponse();
  await vi.waitFor(() => {
    expect(useGame.getState().views?.[0].turn).toBe(2);
  }, { timeout: 2000 });
});

it('observer exitToTitle during an in-flight Worker step cancels cleanly so Resume keeps UI and engine on the same turn', async () => {
  const gameId = 'web-1795310626069-0000000000000004-0000000000000004';
  const client = new DeferredWorkerStubClient(gameId, { endTurnMs: 25, observer: true });
  nextClient = client;

  await useGame.getState().startGame(coopVsAiSetup('10', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().observer.active).toBe(true);
  expect(useGame.getState().views?.[0].turn).toBe(1);
  expect(useGame.getState().busy).toBeNull();
  const turn1Hash = client.hash();
  const turn1Save = client.save();

  // Start stepping forward in the Worker (busy stays null in observer mode), then exit to title before completion.
  useGame.getState().observerStepForward();
  expect(useGame.getState().busy).toBeNull();
  useGame.getState().exitToTitle();
  expect(useGame.getState().screen).toBe('title');

  // Delivering the cancelled worker response must not advance the retained client or UI.
  client.deliverWorkerResponse();
  await Promise.resolve();

  // Resume renders the exact retained Turn 1 state coherently across view, history, hash, and save.
  useGame.getState().goto('game');
  expect(useGame.getState().screen).toBe('game');
  expect(useGame.getState().views?.[0].turn).toBe(1);
  expect(useGame.getState().observer.cursor).toBe(0);
  expect(useGame.getState().observer.history).toHaveLength(1);
  expect(useGame.getState().client?.hash?.()).toBe(turn1Hash);
  expect(useGame.getState().client?.save()).toBe(turn1Save);

  // Stepping forward after Resume is not wedged and advances cleanly to Turn 2.
  useGame.getState().observerStepForward();
  client.deliverWorkerResponse();
  await vi.waitFor(() => {
    expect(useGame.getState().views?.[0].turn).toBe(2);
    expect(useGame.getState().observer.cursor).toBe(1);
  }, { timeout: 2000 });
});

it('observer perspective switch during an in-flight Worker step preserves the newly selected perspective across God and faction views', async () => {
  const gameId = 'web-1795310626069-0000000000000005-0000000000000005';
  const client = new DeferredWorkerStubClient(gameId, { endTurnMs: 20, observer: true });
  nextClient = client;

  await useGame.getState().startGame(coopVsAiSetup('11', [{ name: 'Player 1', faction: 'India' }]));
  expect(useGame.getState().observer.active).toBe(true);
  expect(useGame.getState().observer.perspective).toBe('god');
  expect(useGame.getState().views?.[0].turn).toBe(1);

  // 1. God -> faction 1 while Worker step is in flight.
  useGame.getState().observerStepForward();
  useGame.getState().observerSetPerspective(1);
  expect(useGame.getState().observer.perspective).toBe(1);
  expect(useGame.getState().views?.[0].me).toBe(1);
  client.deliverWorkerResponse();

  await vi.waitFor(() => {
    expect(useGame.getState().views?.[0].turn).toBe(2);
  }, { timeout: 2000 });
  expect(useGame.getState().observer.perspective).toBe(1);
  expect(useGame.getState().views?.[0].me).toBe(1);
  expect(useGame.getState().views?.[0].tiles.map((t) => t.visible)).toEqual([false, true]);

  // 2. Faction 1 -> faction 0 while Worker step is in flight.
  useGame.getState().observerStepForward();
  useGame.getState().observerSetPerspective(0);
  expect(useGame.getState().observer.perspective).toBe(0);
  client.deliverWorkerResponse();

  await vi.waitFor(() => {
    expect(useGame.getState().views?.[0].turn).toBe(3);
  }, { timeout: 2000 });
  expect(useGame.getState().observer.perspective).toBe(0);
  expect(useGame.getState().views?.[0].me).toBe(0);
  expect(useGame.getState().views?.[0].tiles.map((t) => t.visible)).toEqual([true, false]);

  // 3. Faction 0 -> God while Worker step is in flight.
  useGame.getState().observerStepForward();
  useGame.getState().observerSetPerspective('god');
  expect(useGame.getState().observer.perspective).toBe('god');
  client.deliverWorkerResponse();

  await vi.waitFor(() => {
    expect(useGame.getState().views?.[0].turn).toBe(4);
  }, { timeout: 2000 });
  expect(useGame.getState().observer.perspective).toBe('god');
  expect(useGame.getState().views?.[0].tiles.map((t) => t.visible)).toEqual([true, true]);
});

