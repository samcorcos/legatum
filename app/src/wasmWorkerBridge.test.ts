import { afterEach, describe, expect, it, vi } from 'vitest';
import { liveEngineFor } from './settlement';
import { WasmClient } from './wasmClient';
import { createWorkerDispatcher, type WorkerWasmGame, type WorkerWasmModule } from './wasmWorker';
import {
  WasmWorkerBridge,
  WasmWorkerCancelledError,
  isWorkerCancelledError,
  type WorkerLike,
  type WorkerRequest,
  type WorkerResponse,
} from './wasmWorkerBridge';

/** In-memory mock Worker backed by `createWorkerDispatcher`, with optional manual flush control. */
function makeMockWorker(mod: WorkerWasmModule, opts?: { manual?: boolean }) {
  const dispatcher = createWorkerDispatcher(async () => mod);
  const queued: (() => Promise<void>)[] = [];
  let terminated = false;
  let queue: Promise<void> = Promise.resolve();

  const worker: WorkerLike & {
    terminated: () => boolean;
    flushAll: () => Promise<void>;
    crash: (message: string) => void;
  } = {
    onmessage: null,
    onerror: null,
    onmessageerror: null,
    terminated: () => terminated,
    postMessage(message: unknown) {
      const req = message as WorkerRequest;
      const run = async () => {
        if (terminated) return;
        const res: WorkerResponse = await dispatcher.dispatch(req);
        if (!terminated) worker.onmessage?.({ data: res });
      };
      if (opts?.manual) {
        queued.push(run);
      } else {
        queue = queue.then(run);
      }
    },
    terminate() {
      terminated = true;
    },
    async flushAll() {
      while (queued.length > 0) {
        const next = queued.shift()!;
        await next();
      }
    },
    crash(message: string) {
      worker.onerror?.({ message });
    },
  };
  return worker;
}

function makeFakeGameClass() {
  const counts = {
    loads: 0,
    saves: 0,
    endTurns: 0,
    planAheads: 0,
    views: 0,
    validates: 0,
    lastValidatedTurn: null as number | null,
    archives: 0,
    freed: 0,
  };
  let seq = 0;

  class FakeGame implements WorkerWasmGame {
    readonly id = ++seq;
    turnNum: number;
    planLeft = 2;

    constructor(turnNum = 1) {
      this.turnNum = turnNum;
    }

    static load(json: string) {
      counts.loads++;
      const parsed = JSON.parse(json) as { turn?: number };
      return new FakeGame(parsed.turn ?? 1);
    }
    static standard_setup() { return '{}'; }
    static settlement_sites() { return '[]'; }
    static settlement_site() { return 'null'; }
    static site_blocker() { return 'null'; }

    view(p: number) {
      counts.views++;
      return JSON.stringify({ me: p, turn: this.turnNum, width: 2, height: 2, units: [], cities: [], players: [], tiles: [] });
    }
    observer_view() {
      counts.views++;
      return JSON.stringify({ me: 0, turn: this.turnNum, width: 2, height: 2, units: [], cities: [], players: [], tiles: [] });
    }
    validate() {
      counts.validates++;
      counts.lastValidatedTurn = this.turnNum;
      return '[]';
    }
    forecast() { return 'null'; }
    assault() { return 'null'; }
    plan_ahead() {
      counts.planAheads++;
      this.planLeft = Math.max(0, this.planLeft - 1);
      return this.planLeft;
    }
    end_turn() {
      counts.endTurns++;
      this.turnNum++;
      this.planLeft = 2;
      return JSON.stringify({ turn: this.turnNum - 1, events: [], events_by_player: {}, hash: String(this.turnNum), finished: false, winner: null });
    }
    save() {
      counts.saves++;
      return JSON.stringify({ turn: this.turnNum, id: this.id });
    }
    hash() { return String(this.turnNum); }
    turn() { return this.turnNum; }
    archive() {
      counts.archives++;
      return JSON.stringify({ metadata: { game_id: 'g1' }, turn: this.turnNum });
    }
    public_archive() {
      return JSON.stringify({ metadata: { game_id: 'g1', public: true }, turn: this.turnNum });
    }
    record_turn_time() {}
    record_frame_time() {}
    fork_archive() {}
    free() { counts.freed++; }
  }

  return { FakeGame, counts };
}

describe('WasmWorkerBridge', () => {
  it('routes RPC calls to the Worker dispatcher and returns typed results', async () => {
    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] });
    const bridge = new WasmWorkerBridge(() => mockWorker);

    expect(bridge.available).toBe(true);
    await bridge.call('load', { saveJson: JSON.stringify({ turn: 5 }) });
    expect(await bridge.call('planAhead', undefined)).toEqual({ left: 1 });
    expect(await bridge.call('planAhead', undefined)).toEqual({ left: 0 });
    const res = await bridge.call('endTurn', { humanOrdersJson: '{}', viewsFor: [0], includeArchive: true });
    expect(JSON.parse(res.resultJson).turn).toBe(5);
    expect(res.save).not.toBeNull();
    expect(JSON.parse(res.save!).turn).toBe(6);
    expect(JSON.parse(res.viewsJson[0]).turn).toBe(6);
    expect(res.archiveJson).toContain('"turn":6');
    expect(workerSide.counts.endTurns).toBe(1);
    expect(workerSide.counts.planAheads).toBe(2);

    bridge.dispose();
    expect(mockWorker.terminated()).toBe(true);
    expect(bridge.available).toBe(false);
  });

  it('cancels stale in-flight requests on invalidate() and ignores late responses', async () => {
    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
    const bridge = new WasmWorkerBridge(() => mockWorker);

    const loadPromise = bridge.call('load', { saveJson: JSON.stringify({ turn: 1 }) });
    const planPromise = bridge.call('planAhead', undefined);

    bridge.invalidate('New game started');

    await expect(loadPromise).rejects.toThrow(WasmWorkerCancelledError);
    await expect(planPromise).rejects.toSatisfy(isWorkerCancelledError);

    // Late flush from the superseded epoch must not throw or corrupt state.
    await mockWorker.flushAll();
    expect(bridge.available).toBe(true);
  });

  it('rejects pending calls, terminates the worker, and falls back when worker crashes or construction fails', async () => {
    const factory = vi.fn(() => { throw new Error('CSP blocked Worker'); });
    const throwingBridge = new WasmWorkerBridge(factory);
    expect(throwingBridge.phase).toBe('idle');
    expect(throwingBridge.ensureStarted()).toBe(false);
    expect(throwingBridge.phase).toBe('failed');
    expect(throwingBridge.available).toBe(false);
    expect(throwingBridge.ensureStarted()).toBe(false);
    expect(factory).toHaveBeenCalledTimes(1);

    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
    const crashBridge = new WasmWorkerBridge(() => mockWorker);
    expect(crashBridge.phase).toBe('idle');
    const pending = crashBridge.call('load', { saveJson: '{}' });
    expect(crashBridge.phase).toBe('active');
    mockWorker.crash('WASM OOM');
    await expect(pending).rejects.toThrow('WASM OOM');
    expect(mockWorker.terminated()).toBe(true);
    expect(crashBridge.phase).toBe('failed');
    expect(crashBridge.available).toBe(false);
  });

  it('enforces explicit bridge phases and single-path cleanup across postMessage failure, messageerror, disable, and dispose', async () => {
    // 1. idle -> disposed without ever invoking the factory.
    const unusedFactory = vi.fn(() => null);
    const idleBridge = new WasmWorkerBridge(unusedFactory);
    expect(idleBridge.phase).toBe('idle');
    const epochBeforeDispose = idleBridge.requestEpoch;
    idleBridge.dispose();
    expect(idleBridge.phase).toBe('disposed');
    expect(idleBridge.available).toBe(false);
    expect(idleBridge.active).toBe(false);
    expect(idleBridge.requestEpoch).toBe(epochBeforeDispose + 1);
    expect(idleBridge.ensureStarted()).toBe(false);
    expect(unusedFactory).not.toHaveBeenCalled();
    // Second dispose and disable after dispose are idempotent no-ops.
    idleBridge.dispose();
    idleBridge.disable(new Error('late disable'));
    expect(idleBridge.phase).toBe('disposed');
    expect(idleBridge.requestEpoch).toBe(epochBeforeDispose + 1);

    // 2. active -> failed when postMessage throws: terminates once and rejects both prior and throwing calls.
    let postCount = 0;
    let terminateCount = 0;
    const flakyWorker: WorkerLike = {
      onmessage: null,
      onerror: null,
      onmessageerror: null,
      postMessage() {
        postCount++;
        if (postCount === 2) throw new Error('DataCloneError');
      },
      terminate() { terminateCount++; },
    };
    const postFailBridge = new WasmWorkerBridge(() => flakyWorker);
    const first = postFailBridge.call('load', { saveJson: '{}' });
    const second = postFailBridge.call('planAhead', undefined);
    await expect(first).rejects.toThrow('DataCloneError');
    await expect(second).rejects.toThrow('DataCloneError');
    expect(postFailBridge.phase).toBe('failed');
    expect(postFailBridge.available).toBe(false);
    expect(terminateCount).toBe(1);
    expect(flakyWorker.onmessage).toBeNull();
    expect(flakyWorker.onerror).toBeNull();
    expect(flakyWorker.onmessageerror).toBeNull();
    // Disposing after failed transitions to disposed without double-terminating.
    postFailBridge.dispose();
    expect(postFailBridge.phase).toBe('disposed');
    expect(terminateCount).toBe(1);
    await expect(postFailBridge.call('save', undefined)).rejects.toThrow('WASM worker is unavailable');

    // 3. active -> failed on onmessageerror, and active -> disposed rejects pending calls with cancellation.
    let msgErrTerminated = 0;
    const msgErrWorker: WorkerLike = {
      onmessage: null,
      onerror: null,
      onmessageerror: null,
      postMessage() {},
      terminate() { msgErrTerminated++; },
    };
    const msgErrBridge = new WasmWorkerBridge(() => msgErrWorker);
    const pendingMsgErr = msgErrBridge.call('save', undefined);
    msgErrWorker.onmessageerror?.({});
    await expect(pendingMsgErr).rejects.toThrow('deserialization failed');
    expect(msgErrBridge.phase).toBe('failed');
    expect(msgErrTerminated).toBe(1);

    let disposedTerminated = 0;
    const disposeWorker: WorkerLike = {
      onmessage: null,
      onerror: null,
      onmessageerror: null,
      postMessage() {},
      terminate() { disposedTerminated++; },
    };
    const disposeBridge = new WasmWorkerBridge(() => disposeWorker);
    const pendingDispose = disposeBridge.call('save', undefined);
    disposeBridge.dispose();
    await expect(pendingDispose).rejects.toSatisfy(isWorkerCancelledError);
    expect(disposeBridge.phase).toBe('disposed');
    expect(disposedTerminated).toBe(1);
    // Late disable does not overwrite disposed.
    disposeBridge.disable(new Error('late error'));
    expect(disposeBridge.phase).toBe('disposed');
  });
});

describe('WasmClient state machine: perf invalidation & syncMainNow failure recovery', () => {
  it('tracks explicit syncPhase and saveCacheKind across the dual-engine lifecycle', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(mainSide.FakeGame as never, bridge);

    expect(client.syncPhase).toBe('uninitialized');
    expect(client.saveCacheKind).toBe('empty');

    client.load(JSON.stringify({ turn: 1 }));
    expect(client.syncPhase).toBe('main-ahead');
    expect(client.saveCacheKind).toBe('empty');

    let planLeft: number | null = null;
    const planPromise = client.planAheadAsync().then((left) => { planLeft = left; return left; });
    expect(client.syncPhase).toBe('worker-syncing');
    expect(client.saveCacheKind).toBe('saved');
    await vi.waitFor(async () => {
      await mockWorker.flushAll();
      expect(planLeft).not.toBeNull();
    });
    expect(await planPromise).toBe(1);
    expect(client.syncPhase).toBe('in-sync');

    let endTurnDone = false;
    const endTurnPromise = client.endTurnAsync({}, { viewsFor: [0] }).then((res) => { endTurnDone = true; return res; });
    await vi.waitFor(async () => {
      await mockWorker.flushAll();
      expect(endTurnDone).toBe(true);
    });
    await endTurnPromise;
    expect(client.syncPhase).toBe('main-deferred');
    expect(client.saveCacheKind).toBe('saved');

    client.warm();
    expect(client.syncPhase).toBe('in-sync');

    client.dispose();
    expect(client.syncPhase).toBe('disposed');
    expect(client.saveCacheKind).toBe('empty');
  });

  it.each(['recordTurnTime', 'recordFrameTime'] as const)(
    '%s invalidates the Worker (cancelling in-flight RPCs and forcing reload with updated telemetry)',
    async (method) => {
      const mainSide = makeFakeGameClass();
      const workerSide = makeFakeGameClass();
      const recordedOnMain: string[] = [];
      let loadedIntoWorker: string[] = [];

      class TelemetryMainGame extends mainSide.FakeGame {
        telemetryTag = 'none';
        static override load(json: string) {
          mainSide.counts.loads++;
          const parsed = JSON.parse(json) as { turn?: number; telemetryTag?: string };
          const g = new TelemetryMainGame(parsed.turn ?? 1);
          g.telemetryTag = parsed.telemetryTag ?? 'none';
          return g;
        }
        override record_turn_time() {
          this.telemetryTag = 'turn-time-recorded';
          recordedOnMain.push('turn');
        }
        override record_frame_time() {
          this.telemetryTag = 'frame-time-recorded';
          recordedOnMain.push('frame');
        }
        override save() {
          mainSide.counts.saves++;
          return JSON.stringify({ turn: this.turnNum, telemetryTag: this.telemetryTag });
        }
      }

      class TelemetryWorkerGame extends workerSide.FakeGame {
        static override load(json: string) {
          workerSide.counts.loads++;
          loadedIntoWorker.push(json);
          const parsed = JSON.parse(json) as { turn?: number };
          return new TelemetryWorkerGame(parsed.turn ?? 1);
        }
      }

      const mockWorker = makeMockWorker({ Game: TelemetryWorkerGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
      const bridge = new WasmWorkerBridge(() => mockWorker);
      const client = new WasmClient(TelemetryMainGame as never, bridge);
      client.load(JSON.stringify({ turn: 5 }));

      // Start an in-flight worker sync + planAhead call.
      const epochBefore = bridge.requestEpoch;
      const inFlight = client.planAheadAsync();
      expect(client.syncPhase).toBe('worker-syncing');

      // Recording telemetry while worker sync is in flight must invalidate the bridge and cancel the in-flight RPC.
      if (method === 'recordTurnTime') {
        client.recordTurnTime(5, '2026-12-26T00:00:00Z', 12, 1, 'sess-1');
      } else {
        client.recordFrameTime({ turn: 5, frames: 60, p50: 8, p95: 14, max: 20, dropped: 0 } as never);
      }

      await expect(inFlight).rejects.toSatisfy(isWorkerCancelledError);
      expect(bridge.requestEpoch).toBeGreaterThan(epochBefore);
      expect(client.syncPhase).toBe('main-ahead');
      expect(client.saveCacheKind).toBe('empty');
      expect(client.cachedSave()).toBeNull();
      expect(recordedOnMain).toHaveLength(1);

      // Flushing the stale worker response must not mark the client in-sync.
      await mockWorker.flushAll();
      expect(client.syncPhase).toBe('main-ahead');

      // Next worker operation must reload the updated main state (including telemetry) into the Worker.
      loadedIntoWorker = [];
      let nextLeft: number | null = null;
      const nextPlan = client.planAheadAsync().then((left) => { nextLeft = left; return left; });
      await vi.waitFor(async () => {
        await mockWorker.flushAll();
        expect(nextLeft).not.toBeNull();
      });
      expect(await nextPlan).toBe(1);
      expect(client.syncPhase).toBe('in-sync');
      expect(loadedIntoWorker).toHaveLength(1);
      expect(JSON.parse(loadedIntoWorker[0]).telemetryTag).toBe(
        method === 'recordTurnTime' ? 'turn-time-recorded' : 'frame-time-recorded',
      );

      // Recording telemetry from in-sync also invalidates the worker and forces a subsequent reload.
      const epochAfterSync = bridge.requestEpoch;
      if (method === 'recordTurnTime') {
        client.recordTurnTime(5, '2026-12-26T00:01:00Z', 15, 1, 'sess-1');
      } else {
        client.recordFrameTime({ turn: 5, frames: 120, p50: 8, p95: 14, max: 20, dropped: 0 } as never);
      }
      expect(bridge.requestEpoch).toBeGreaterThan(epochAfterSync);
      expect(client.syncPhase).toBe('main-ahead');

      client.dispose();
    },
  );

  it('recovers coherently when Game.load() throws in syncMainNow() without leaving generation or cached save ahead of this.game', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    let failTurn11Load = false;

    class FlakyMainGame extends mainSide.FakeGame {
      static override load(json: string) {
        const parsed = JSON.parse(json) as { turn?: number };
        if (failTurn11Load && parsed.turn === 11) {
          throw new Error('WASM OOM during main sync');
        }
        mainSide.counts.loads++;
        return new FlakyMainGame(parsed.turn ?? 1);
      }
      player_city_fire_on_unit() { return '[]'; }
    }

    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(FlakyMainGame as never, bridge);
    client.load(JSON.stringify({ turn: 10 }));

    // Resolve Turn 10 -> Turn 11 in the Worker; main remains deferred at Turn 10.
    const res = await client.endTurnAsync({}, {
      viewsFor: [0],
      includeArchive: true,
      includePublicArchive: true,
    });
    expect(res.views[0].turn).toBe(11);
    expect(client.syncPhase).toBe('main-deferred');
    expect(client.saveCacheKind).toBe('saved');
    expect(liveEngineFor(res.views[0])).not.toBeNull();

    // Trigger syncMainNow() while Game.load(turn11Save) fails.
    failTurn11Load = true;
    const epochBeforeFailure = bridge.requestEpoch;
    expect(() => client.validate(0, [])).toThrow('WASM OOM during main sync');
    failTurn11Load = false;

    // Intact Turn 10 main game is kept (not freed), generation/liveViews for Turn 11 are invalidated,
    // cached Turn 11 save/archives are cleared, and worker is invalidated for reload from Turn 10.
    expect(mainSide.counts.freed).toBe(0);
    expect(client.syncPhase).toBe('main-ahead');
    expect(client.saveCacheKind).toBe('empty');
    expect(client.cachedSave()).toBeNull();
    expect(bridge.requestEpoch).toBeGreaterThan(epochBeforeFailure);
    expect(liveEngineFor(res.views[0])).toBeNull();

    // All synchronous reads now coherently reflect Turn 10 and warm() does not retry the failed snapshot.
    client.warm();
    expect(client.hash()).toBe('10');
    expect(client.view(0).turn).toBe(10);
    expect(JSON.parse(client.save()).turn).toBe(10);
    expect(JSON.parse(client.archive()).turn).toBe(10);
    expect(JSON.parse(client.publicArchive()).turn).toBe(10);
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.lastValidatedTurn).toBe(10);

    // Subsequent endTurnAsync reloads Turn 10 into the Worker and cleanly resolves Turn 10 -> Turn 11.
    const workerLoadsBeforeRetry = workerSide.counts.loads;
    const retry = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(workerSide.counts.loads).toBe(workerLoadsBeforeRetry + 1);
    expect(retry.result.turn).toBe(10);
    expect(retry.views[0].turn).toBe(11);
    expect(client.view(0).turn).toBe(11);

    client.dispose();
  });

  it('recovers cleanly if syncMainNow() fails while worker-syncing a deferred save', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    let failTurn6Load = false;

    class FlakyMainGame extends mainSide.FakeGame {
      static override load(json: string) {
        const parsed = JSON.parse(json) as { turn?: number };
        if (failTurn6Load && parsed.turn === 6) {
          throw new Error('Deferred load failed during worker-syncing');
        }
        mainSide.counts.loads++;
        return new FlakyMainGame(parsed.turn ?? 1);
      }
    }

    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(FlakyMainGame as never, bridge);
    client.load(JSON.stringify({ turn: 5 }));

    const firstTurn = client.endTurnAsync({}, { viewsFor: [0] });
    await vi.waitFor(async () => {
      await mockWorker.flushAll();
      expect(client.syncPhase).toBe('main-deferred');
    });
    await firstTurn;

    // Cancel pending so worker needs resync while main is still deferred on Turn 6.
    client.cancelPending('Paused');
    expect(client.syncPhase).toBe('main-deferred');

    // Start planAheadAsync -> enters worker-syncing with pendingSave = Turn 6.
    const pendingPlan = client.planAheadAsync();
    expect(client.syncPhase).toBe('worker-syncing');

    // Triggering warm() while worker-syncing fails Game.load(Turn 6): recovers to Turn 5 and cancels pendingPlan.
    failTurn6Load = true;
    expect(() => client.warm()).toThrow('Deferred load failed during worker-syncing');
    failTurn6Load = false;

    await expect(pendingPlan).rejects.toSatisfy(isWorkerCancelledError);
    await mockWorker.flushAll();
    expect(client.syncPhase).toBe('main-ahead');
    expect(client.cachedSave()).toBeNull();
    expect(client.view(0).turn).toBe(5);

    client.dispose();
  });
});

describe('WasmClient with Worker bridge & autosave caching', () => {
  it('runs planAheadAsync and endTurnAsync in the Worker, caches save/archive, and defers main-thread sync', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] });
    const bridge = new WasmWorkerBridge(() => mockWorker);

    const client = new WasmClient(mainSide.FakeGame as never, bridge);
    client.load(JSON.stringify({ turn: 10 }));
    expect(client.usesWorker).toBe(true);
    expect(mainSide.counts.loads).toBe(1);
    expect(workerSide.counts.loads).toBe(0);

    // Plan ahead runs in the Worker (syncing once via load), never calling main-thread plan_ahead.
    expect(await client.planAheadAsync()).toBe(1);
    expect(await client.planAheadAsync()).toBe(0);
    expect(workerSide.counts.loads).toBe(1);
    expect(workerSide.counts.planAheads).toBe(2);
    expect(mainSide.counts.planAheads).toBe(0);

    // End turn runs in the Worker and caches save + archive without blocking main thread with Game.load().
    const mainLoadsBefore = mainSide.counts.loads;
    const mainSavesBefore = mainSide.counts.saves;
    const res = await client.endTurnAsync({}, {
      viewsFor: [0],
      includeArchive: true,
      includePublicArchive: true,
    });
    expect(res.result.turn).toBe(10);
    expect(res.views[0].turn).toBe(11);
    expect(workerSide.counts.endTurns).toBe(1);
    expect(mainSide.counts.endTurns).toBe(0);

    // Cached save & archive return immediately with ZERO main-thread WASM calls or Game.load().
    expect(client.cachedSave()).toBe(res.save);
    expect(client.save()).toBe(res.save);
    expect(client.archive()).toBe(res.archive);
    expect(client.publicArchive()).toBe(res.publicArchive);
    expect(mainSide.counts.loads).toBe(mainLoadsBefore);
    expect(mainSide.counts.saves).toBe(mainSavesBefore);

    // First synchronous query lazily syncs main-thread WasmGame from the Worker's save.
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.loads).toBe(mainLoadsBefore + 1);
    expect(mainSide.counts.validates).toBe(1);

    // Subsequent sync queries reuse the synced main-thread game without reloading.
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.loads).toBe(mainLoadsBefore + 1);

    client.dispose();
    expect(mockWorker.terminated()).toBe(true);
  });

  it('transparently falls back to direct in-process execution when Worker is unavailable', async () => {
    const mainSide = makeFakeGameClass();
    const client = new WasmClient(mainSide.FakeGame as never, null);
    client.load(JSON.stringify({ turn: 3 }));
    expect(client.usesWorker).toBe(false);

    expect(await client.planAheadAsync()).toBe(1);
    expect(mainSide.counts.planAheads).toBe(1);

    const res = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(res.result.turn).toBe(3);
    expect(res.views[0].turn).toBe(4);
    expect(mainSide.counts.endTurns).toBe(1);
    expect(client.cachedSave()).toBe(res.save);

    // Repeated save() uses the cached value without re-serializing WASM.
    const savesAfter = mainSide.counts.saves;
    expect(client.save()).toBe(res.save);
    expect(mainSide.counts.saves).toBe(savesAfter);
  });

  it('cancels an in-flight Worker endTurnAsync when load() supersedes the game', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(mainSide.FakeGame as never, bridge);
    client.load(JSON.stringify({ turn: 1 }));

    const inFlight = client.endTurnAsync({}, { viewsFor: [0] });
    // Flush the initial sync load, then supersede before endTurn completes.
    await vi.waitFor(() => expect(bridge.active).toBe(true));
    client.load(JSON.stringify({ turn: 99 }));

    await expect(inFlight).rejects.toSatisfy(isWorkerCancelledError);
    await mockWorker.flushAll();
    expect(client.view(0).turn).toBe(99);
  });

  it('disables the worker and falls back cleanly to main thread when worker init/load fails', async () => {
    const mainSide = makeFakeGameClass();
    // Worker construction succeeds, but WASM fetch/init rejects on the initial load RPC.
    const dispatcher = createWorkerDispatcher(async () => {
      throw new Error('Failed to fetch legatum_bg.wasm');
    });
    let terminated = false;
    const brokenWorker: WorkerLike = {
      onmessage: null,
      onerror: null,
      onmessageerror: null,
      postMessage(message: unknown) {
        void dispatcher.dispatch(message as WorkerRequest).then((res) => {
          if (!terminated) brokenWorker.onmessage?.({ data: res });
        });
      },
      terminate() { terminated = true; },
    };
    const bridge = new WasmWorkerBridge(() => brokenWorker);
    const client = new WasmClient(mainSide.FakeGame as never, bridge);
    client.load(JSON.stringify({ turn: 7 }));
    expect(client.usesWorker).toBe(true);

    // Worker init fails during ensureWorkerSynced -> worker is permanently disabled and turn runs once on main thread.
    const res = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(res.result.turn).toBe(7);
    expect(res.views[0].turn).toBe(8);
    expect(mainSide.counts.endTurns).toBe(1);
    expect(client.usesWorker).toBe(false);
    expect(terminated).toBe(true);

    // Subsequent planAheadAsync uses main thread directly without retrying the dead worker.
    expect(await client.planAheadAsync()).toBe(1);
    expect(mainSide.counts.planAheads).toBe(1);
  });

  it('disables the worker and falls back to main thread when worker save() throws after end_turn(), keeping all sync queries coherent', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    class ThrowingSaveGame extends workerSide.FakeGame {
      static override load(json: string) {
        workerSide.counts.loads++;
        const parsed = JSON.parse(json) as { turn?: number };
        return new ThrowingSaveGame(parsed.turn ?? 1);
      }
      override save(): string {
        throw new Error('Out of memory serializing save');
      }
    }
    const mockWorker = makeMockWorker({ Game: ThrowingSaveGame as unknown as WorkerWasmModule['Game'] });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(mainSide.FakeGame as never, bridge);
    client.load(JSON.stringify({ turn: 4 }));

    const res = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(res.result.turn).toBe(4);
    expect(res.views[0].turn).toBe(5);
    expect(res.save).not.toBeNull();
    expect(JSON.parse(res.save!).turn).toBe(5);
    expect(res.saveError).toBeNull();
    expect(workerSide.counts.endTurns).toBe(1);
    expect(mainSide.counts.endTurns).toBe(1);
    expect(client.usesWorker).toBe(false);
    expect(mockWorker.terminated()).toBe(true);

    // Retained synchronous queries must all reflect Turn 5, never stale Turn 4.
    expect(client.view(0).turn).toBe(5);
    expect(client.hash()).toBe('5');
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.lastValidatedTurn).toBe(5);
    expect(client.save()).toBe(res.save);
    expect(client.cachedSave()).toBe(res.save);

    // Subsequent turn continues cleanly on main thread from Turn 5 -> Turn 6.
    const nextRes = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(nextRes.result.turn).toBe(5);
    expect(nextRes.views[0].turn).toBe(6);
    expect(client.view(0).turn).toBe(6);
    expect(client.hash()).toBe('6');
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.lastValidatedTurn).toBe(6);

    client.dispose();
  });

  it('keeps sync queries coherent and surfaces saveError if both worker and main-thread save() fail on the resolved turn', async () => {
    const mainSide = makeFakeGameClass();
    class Turn5ThrowingSaveGame extends mainSide.FakeGame {
      static override load(json: string) {
        mainSide.counts.loads++;
        const parsed = JSON.parse(json) as { turn?: number };
        return new Turn5ThrowingSaveGame(parsed.turn ?? 1);
      }
      override save(): string {
        if (this.turnNum === 5) throw new Error('Main-thread save serialization failed');
        return super.save();
      }
    }
    const workerSide = makeFakeGameClass();
    class WorkerThrowingSaveGame extends workerSide.FakeGame {
      static override load(json: string) {
        workerSide.counts.loads++;
        const parsed = JSON.parse(json) as { turn?: number };
        return new WorkerThrowingSaveGame(parsed.turn ?? 1);
      }
      override save(): string {
        throw new Error('Worker save serialization failed');
      }
    }
    const mockWorker = makeMockWorker({ Game: WorkerThrowingSaveGame as unknown as WorkerWasmModule['Game'] });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(Turn5ThrowingSaveGame as never, bridge);
    client.load(JSON.stringify({ turn: 4 }));

    const res = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(res.result.turn).toBe(4);
    expect(res.views[0].turn).toBe(5);
    expect(res.save).toBeNull();
    expect(res.saveError).toContain('Main-thread save serialization failed');
    expect(client.usesWorker).toBe(false);
    expect(mockWorker.terminated()).toBe(true);

    // Even when save() fails on main thread too, the retained game IS at Turn 5.
    expect(client.view(0).turn).toBe(5);
    expect(client.hash()).toBe('5');
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.lastValidatedTurn).toBe(5);
    expect(() => client.save()).toThrow('Main-thread save serialization failed');
    expect(client.cachedSave()).toBeNull();

    // Next turn advances coherently from Turn 5 -> Turn 6 and recovers save serialization.
    const nextRes = await client.endTurnAsync({}, { viewsFor: [0] });
    expect(nextRes.result.turn).toBe(5);
    expect(nextRes.views[0].turn).toBe(6);
    expect(nextRes.save).not.toBeNull();
    expect(JSON.parse(nextRes.save!).turn).toBe(6);
    expect(client.view(0).turn).toBe(6);
    expect(client.hash()).toBe('6');
    expect(client.validate(0, [])).toEqual([]);
    expect(mainSide.counts.lastValidatedTurn).toBe(6);

    client.dispose();
  });

  it('cancelPending() rejects in-flight endTurnAsync without advancing client state and re-syncs the Worker on Resume', async () => {
    const mainSide = makeFakeGameClass();
    const workerSide = makeFakeGameClass();
    const mockWorker = makeMockWorker({ Game: workerSide.FakeGame as unknown as WorkerWasmModule['Game'] }, { manual: true });
    const bridge = new WasmWorkerBridge(() => mockWorker);
    const client = new WasmClient(mainSide.FakeGame as never, bridge);
    client.load(JSON.stringify({ turn: 5 }));
    const turn5Hash = client.hash();
    const turn5Save = client.save();

    const inFlight = client.endTurnAsync({}, { viewsFor: [0] });
    await vi.waitFor(() => expect(bridge.active).toBe(true));

    // Cancel while in flight (simulating exitToTitle).
    client.cancelPending('Exited to title');
    await expect(inFlight).rejects.toSatisfy(isWorkerCancelledError);

    // Late worker completion must not advance main client state, cached save, or hash.
    await mockWorker.flushAll();
    expect(client.hash()).toBe(turn5Hash);
    expect(client.save()).toBe(turn5Save);
    expect(client.view(0).turn).toBe(5);

    // Next turn after Resume re-loads Turn 5 into the Worker and resolves cleanly to Turn 6.
    const workerLoadsBeforeResume = workerSide.counts.loads;
    let resolved: import('./client').EndTurnAsyncResult | null = null;
    const nextTurnPromise = client.endTurnAsync({}, { viewsFor: [0] }).then((r) => { resolved = r; return r; });
    await vi.waitFor(async () => {
      await mockWorker.flushAll();
      expect(resolved).not.toBeNull();
    });
    const res = await nextTurnPromise;
    expect(workerSide.counts.loads).toBe(workerLoadsBeforeResume + 1);
    expect(res.result.turn).toBe(5);
    expect(res.views[0].turn).toBe(6);

    client.dispose();
  });
});

describe('a resolved turn read in steps between drawn frames', () => {
  /** A visible page whose frames are drawn by hand. */
  function setup(slow = 10) {
    const frames: (() => void)[] = [];
    vi.stubGlobal('document', { hidden: false });
    vi.stubGlobal('requestAnimationFrame', (f: () => void) => frames.push(f));
    // Every look at the clock finds `slow` ms gone.
    let clock = 0;
    vi.spyOn(performance, 'now').mockImplementation(() => (clock += slow));
    const main = makeFakeGameClass(), worker = makeFakeGameClass();
    const bridge = new WasmWorkerBridge(() => makeMockWorker({ Game: worker.FakeGame as never }));
    const client = new WasmClient(main.FakeGame as never, bridge);
    client.load(JSON.stringify({ turn: 5 }));
    const frame = async () => { await vi.waitFor(() => expect(frames.length).toBe(1)); frames.pop()!(); };
    return { client, frame, frames, loads: worker.counts, mainLoads: main.counts };
  }
  afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

  it('leaves the old state standing until the last step, then moves at once', async () => {
    const { client, frame } = setup();
    const before = client.save();
    const turn = client.endTurnAsync({}, { viewsFor: [0], prepare: [] });
    await frame(); // the view
    await vi.waitFor(() => expect(client.save()).toBe(before));
    expect(client.view(0).turn).toBe(5);
    await frame();
    const { views, save } = await turn;
    expect(views[0].turn).toBe(6);
    expect(client.save()).toBe(save);
    expect(client.view(0).turn).toBe(6);
    client.dispose();
  });

  it.each(['load', 'exit'] as const)('drops the turn on %s between steps and loads the Worker again', async (how) => {
    const { client, frame, loads } = setup();
    const turn = client.endTurnAsync({}, { viewsFor: [0], prepare: [] });
    const dropped = expect(turn).rejects.toSatisfy(isWorkerCancelledError);
    await frame();
    if (how === 'load') client.load(JSON.stringify({ turn: 5 })); else client.cancelPending('Exited to title');
    await dropped;
    expect(client.view(0).turn).toBe(5);
    const before = loads.loads, again = client.endTurnAsync({}, { viewsFor: [0], prepare: [] });
    for (let i = 0; i < 2; i++) await frame();
    expect((await again).views[0].turn).toBe(6);
    expect(loads.loads).toBe(before + 1);
    client.dispose();
  });

  it('shares one frame between quick steps, for every seat', async () => {
    const { client, frame } = setup(0.1);
    const ran: number[] = [];
    const turn = client.endTurnAsync({}, { viewsFor: [0, 1, 2, 3], prepare: [() => ran.push(1), () => ran.push(2)] });
    await frame();
    expect((await turn).views).toHaveLength(4);
    expect(ran).toEqual([1, 2]);
    client.dispose();
  });

  it('waits for no frame when a replay takes the turn', async () => {
    const { client, frames } = setup();
    const { views } = await client.endTurnAsync({}, { observerView: true });
    expect(views[0].turn).toBe(6);
    expect(frames).toHaveLength(0);
    client.dispose();
  });

  it('loads the turn into the main engine when warmed, once', async () => {
    const { client, mainLoads } = setup();
    await client.endTurnAsync({}, { viewsFor: [0] });
    const before = mainLoads.loads;
    client.warm();
    client.warm();
    client.validate(0, []);
    expect(mainLoads.loads).toBe(before + 1);
    client.dispose();
  });
});

describe('worker city fire snapshot', () => {
  const shot = { unit: 7, city: 9, damage: 13 };
  const json = (shots = [shot], player = 0, turn = 2) => JSON.stringify({ player, turn, shots });
  function setup(snapshot?: (p: number) => string) {
    const main = makeFakeGameClass();
    const worker = makeFakeGameClass();
    const calls: string[] = [];
    const live = vi.fn((p: number, unit: number) =>
      JSON.stringify(unit === 7 && p === 0 ? [{ city: 9, damage: 13 }] : []));
    Object.assign(main.FakeGame.prototype, { player_city_fire_on_unit: live });
    Object.assign(worker.FakeGame.prototype, {
      view(this: { turnNum: number }, p: number) {
        calls.push('view' + p);
        return JSON.stringify({ me: p, turn: this.turnNum, cities: [{ id: 9 }],
          units: [{ id: 7, owner: 0, hp: 20 }, { id: 8, owner: 1, hp: 20 }] });
      },
      record_turn_time() { calls.push("clock"); },
      player_city_fire_snapshot: snapshot && ((p: number) => {
        calls.push('snapshot' + p);
        return snapshot(p);
      }),
    });
    const bridge = new WasmWorkerBridge(() => makeMockWorker({ Game: worker.FakeGame as never }));
    const client = new WasmClient(main.FakeGame as never, bridge);
    client.load('{"turn":1}');
    return { client, calls, live, counts: main.counts };
  }

  it('reads the turn projection before the archive clock invalidates it', async () => {
    const { client, calls } = setup(() => json());
    await client.endTurnAsync({}, { viewsFor: [0], turnTime: {
      turn: 1, endedAt: '2026-12-21T00:00:00Z', activeSeconds: 3, era: 1, sessionId: 'one'
    } });
    expect(calls).toEqual(['view0', 'snapshot0', 'clock']);
    client.dispose();
  });

  it('binds the answers of every seat the engine sends them for, empty ones too, and defers reload until another query', async () => {
    const { client, calls, live, counts } = setup(p => p === 1 ? json([], 1) : json());
    const { views } = await client.endTurnAsync({}, { viewsFor: [1, 0] });
    expect(calls).toEqual(['view1', 'snapshot1', 'view0', 'snapshot0']);
    expect(liveEngineFor(views[0])!.engine.player_city_fire_on_unit!(1, 8)).toBe('[]');
    const query = liveEngineFor(views[1])!.engine.player_city_fire_on_unit!;
    const damage = query(0, 7);
    expect(JSON.parse(damage)).toEqual([{ city: 9, damage: 13 }]);
    expect(live).not.toHaveBeenCalled();
    expect(counts.loads).toBe(1);
    client.validate(0, []);
    expect(counts.loads).toBe(2);
    expect(damage).toBe(live(0, 7));
    await client.endTurnAsync({}, { viewsFor: [0] });
    expect(liveEngineFor(views[1])).toBeNull();
    client.dispose();
  });

  it('keeps observers outside both the snapshot and live view paths', async () => {
    const { client, calls } = setup(() => json());
    const { views } = await client.endTurnAsync({}, { observerView: true });
    expect(calls).toEqual([]);
    expect(liveEngineFor(views[0])).toBeNull();
    client.dispose();
  });

  it.each([
    undefined, () => { throw new Error('no cache'); }, () => 'null', () => '{', () => '{}',
    () => json([], 1), () => json([], 0, 3), () => json([{ ...shot, unit: 8 }]),
    () => json([{ ...shot, city: 42 }]), () => json([shot, shot]),
    () => json([{ ...shot, damage: 21 }]), () => json([{ ...shot, damage: -1 }]),
  ])('falls back to current main game for unavailable or invalid snapshot #%#', async snapshot => {
    const { client, live, counts } = setup(snapshot);
    const { views } = await client.endTurnAsync({}, { viewsFor: [0] });
    const query = liveEngineFor(views[0])!.engine.player_city_fire_on_unit!;
    expect(JSON.parse(query(0, 7))).toEqual([{ city: 9, damage: 13 }]);
    expect(live).toHaveBeenCalledWith(0, 7);
    expect(counts.loads).toBe(2);
    client.dispose();
  });
});
