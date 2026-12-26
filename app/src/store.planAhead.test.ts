// @vitest-environment happy-dom
// The AI empires decide while the player plans (store.ts startPlanningAhead): one empire per idle moment, so End Turn
// only resolves. The engine side (the same game however often it is called) is tested in crates/wasm/src/session.rs.
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { coopVsAiSetup } from './gameSetup';
import { FixtureClient } from './test/fixtureEngine';
import { useGame } from './store';
import { WasmWorkerCancelledError } from './wasmWorkerBridge';
import { autosavesSettled, listAutosaves, resetAutosaveStoreForTests } from './platform/autosaveStore';

vi.mock('./client', async (orig) => ({
  ...(await orig<typeof import('./client')>()),
  createClient: async () => new FixtureClient(),
}));

beforeEach(() => {
  resetAutosaveStoreForTests();
  const items = new Map<string, string>();
  vi.stubGlobal('indexedDB', new IDBFactory());
  vi.stubGlobal('localStorage', { getItem: (k: string) => items.get(k) ?? null, setItem: (k: string, v: string) => { items.set(k, v); }, removeItem: (k: string) => { items.delete(k); } });
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const start = () => useGame.getState().startGame(coopVsAiSetup('7', [{ name: 'Ann', faction: 'India' }]));
const endTurn = async () => {
  const turn = useGame.getState().views![0].turn;
  await useGame.getState().toggleReady();
  await vi.waitFor(() => expect(useGame.getState().views![0].turn).toBe(turn + 1), { timeout: 10000 });
};
type Planner = {
  usesWorker?: boolean;
  workerSynced?: boolean;
  planAhead?: () => number;
  planAheadAsync?: () => Promise<number | null>;
};

it('asks the engine for one empire at a time after a turn starts, until none is left', async () => {
  await start();
  const client = useGame.getState().client as unknown as Planner;
  let left = 3;
  client.planAhead = vi.fn(() => (left = Math.max(0, left - 1)));
  await endTurn();
  await vi.waitFor(() => expect(client.planAhead).toHaveBeenCalledTimes(3), { timeout: 8000 });
  await new Promise((done) => setTimeout(done, 400));
  expect(client.planAhead).toHaveBeenCalledTimes(3);
});

it('stops deciding ahead when End Turn is pressed, and starts again for the next turn', async () => {
  await start();
  const client = useGame.getState().client as unknown as Planner;
  client.planAhead = vi.fn(() => 5);
  await endTurn();
  await vi.waitFor(() => expect(client.planAhead).toHaveBeenCalled(), { timeout: 8000 });
  await endTurn();
  const after = vi.mocked(client.planAhead).mock.calls.length;
  // Nothing is asked in the first second of a turn: its playback has the frames to itself.
  await new Promise((done) => setTimeout(done, 600));
  expect(client.planAhead).toHaveBeenCalledTimes(after);
  await vi.waitFor(() => expect(vi.mocked(client.planAhead!).mock.calls.length).toBeGreaterThan(after), { timeout: 8000 });
});

it('a failure while deciding ahead restores the engine and leaves the turn playable', async () => {
  await start();
  const client = useGame.getState().client!;
  vi.spyOn(console, 'error').mockImplementation(() => {});
  const load = vi.spyOn(client, 'load');
  (client as unknown as Planner).planAhead = vi.fn(() => { throw new Error('unreachable'); });
  await endTurn();
  await vi.waitFor(() => expect(load).toHaveBeenCalledTimes(1), { timeout: 8000 });
  await new Promise((done) => setTimeout(done, 400));
  expect((client as unknown as Planner).planAhead).toHaveBeenCalledTimes(1);
  expect(useGame.getState().error).toBeNull();
  await endTurn();
});

it('writes the autosave before the next End Turn resolves, with no frame in between', async () => {
  await start();
  await autosavesSettled();
  const turn = useGame.getState().views![0].turn;
  await endTurn();
  await endTurn();
  await new Promise<void>((done) => requestAnimationFrame(() => setTimeout(done, 0)));
  await autosavesSettled();
  const turns = (await listAutosaves()).map((r) => r.turn).sort((a, b) => a - b);
  expect(turns).toContain(turn + 1);
  expect(turns).toContain(turn + 2);
});

it('starts Web Worker preplanning immediately on ordinary turns without the 1200ms delay', async () => {
  await start();
  const client = useGame.getState().client!;
  const planner = client as unknown as Planner;
  let left = 3;
  Object.defineProperty(client, 'usesWorker', { value: true, configurable: true });
  client.publicArchive = vi.fn(() => '{}');
  planner.planAhead = vi.fn(() => 0);
  planner.planAheadAsync = vi.fn(async () => (left = Math.max(0, left - 1)));
  await endTurn();
  const afterTurn = performance.now();
  await vi.waitFor(() => expect(planner.planAheadAsync).toHaveBeenCalledTimes(3), { timeout: 800 });
  const elapsed = performance.now() - afterTurn;
  expect(elapsed).toBeLessThan(800);
  expect(planner.planAhead).not.toHaveBeenCalled();
});

it('ignores WasmWorkerCancelledError from an in-flight planAheadAsync rejection without reloading and resumes on the next turn', async () => {
  await start();
  const client = useGame.getState().client!;
  const planner = client as unknown as Planner;
  const errSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
  const load = vi.spyOn(client, 'load');
  Object.defineProperty(planner, 'usesWorker', { value: true, configurable: true });
  Object.defineProperty(planner, 'workerSynced', { value: true, configurable: true });
  client.publicArchive = vi.fn(() => '{}');
  planner.planAhead = vi.fn(() => 0);
  let call = 0;
  const deferred: { reject: ((err: unknown) => void) | null } = { reject: null };
  planner.planAheadAsync = vi.fn(() => {
    call++;
    if (call === 1) {
      return new Promise<number>((_resolve, reject) => { deferred.reject = reject; });
    }
    return Promise.resolve(0);
  });

  await endTurn();
  await vi.waitFor(() => expect(planner.planAheadAsync).toHaveBeenCalledTimes(1), { timeout: 600 });

  // Simulate the Worker rejecting the superseded preplan with WasmWorkerCancelledError when End Turn advances.
  const nextTurn = endTurn();
  deferred.reject?.(new WasmWorkerCancelledError());
  await nextTurn;
  await vi.waitFor(() => expect(planner.planAheadAsync).toHaveBeenCalledTimes(2), { timeout: 600 });
  expect(load).not.toHaveBeenCalled();
  expect(errSpy).not.toHaveBeenCalled();
});

it('switches cleanly to main-thread idle scheduling when the Worker fails mid-turn instead of blocking at 0ms', async () => {
  await start();
  const client = useGame.getState().client!;
  const planner = client as unknown as Planner;
  const errSpy = vi.spyOn(console, 'error').mockImplementation(() => {});
  const load = vi.spyOn(client, 'load');
  client.publicArchive = vi.fn(() => '{}');

  vi.useFakeTimers();
  try {
    const idleQueue = new Map<number, () => void>();
    let idleId = 1;
    const requestIdle = vi.fn((cb: () => void) => {
      const id = idleId++;
      idleQueue.set(id, cb);
      return id;
    });
    const cancelIdle = vi.fn((id: number) => { idleQueue.delete(id); });
    vi.stubGlobal('requestIdleCallback', requestIdle);
    vi.stubGlobal('cancelIdleCallback', cancelIdle);

    let workerAvailable = true;
    Object.defineProperty(client, 'usesWorker', { get: () => workerAvailable, configurable: true });
    Object.defineProperty(client, 'workerSynced', { get: () => workerAvailable, configurable: true });

    let syncLeft = 2;
    planner.planAhead = vi.fn(() => (syncLeft = Math.max(0, syncLeft - 1)));
    let workerCall = 0;
    planner.planAheadAsync = vi.fn(async () => {
      workerCall++;
      if (workerCall === 1) return 2;
      // Second step simulates Worker loss (e.g. init/sync failure or crash): Worker becomes unavailable.
      workerAvailable = false;
      return null;
    });

    const turnBefore = useGame.getState().views![0].turn;
    void useGame.getState().toggleReady();
    // Resolve turn (30 ms sync delay) and let the 0 ms Worker loop run both steps.
    await vi.advanceTimersByTimeAsync(35);
    expect(useGame.getState().views![0].turn).toBe(turnBefore + 1);
    expect(planner.planAheadAsync).toHaveBeenCalledTimes(2);
    // Worker loss must NOT have run synchronous main-thread planAhead() on the 0 ms Worker loop.
    expect(planner.planAhead).not.toHaveBeenCalled();
    expect(requestIdle).not.toHaveBeenCalled();

    // Still waiting through the 1,200 ms main-thread playback grace window.
    await vi.advanceTimersByTimeAsync(1000);
    expect(planner.planAhead).not.toHaveBeenCalled();
    expect(requestIdle).not.toHaveBeenCalled();

    // After PLAN_AHEAD_START_MS (1,200 ms), main-thread planning schedules via requestIdleCallback.
    await vi.advanceTimersByTimeAsync(250);
    expect(requestIdle).toHaveBeenCalledTimes(1);
    expect(planner.planAhead).not.toHaveBeenCalled();

    // Flushing the first idle slice plans one seat; the second seat waits PLAN_AHEAD_GAP_MS (60 ms) + idle.
    const firstIdle = [...idleQueue.values()][0];
    idleQueue.clear();
    firstIdle();
    await Promise.resolve();
    expect(planner.planAhead).toHaveBeenCalledTimes(1);
    expect(requestIdle).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(60);
    expect(requestIdle).toHaveBeenCalledTimes(2);
    const secondIdle = [...idleQueue.values()][0];
    idleQueue.clear();
    secondIdle();
    await Promise.resolve();
    expect(planner.planAhead).toHaveBeenCalledTimes(2);
    expect(load).not.toHaveBeenCalled();
    expect(errSpy).not.toHaveBeenCalled();
  } finally {
    useGame.setState(useGame.getInitialState(), true);
    vi.useRealTimers();
  }
});

it('defers unsynced Worker preplanning until after requestAnimationFrame so save sync never blocks first paint', async () => {
  await start();
  const client = useGame.getState().client!;
  const planner = client as unknown as Planner;
  client.publicArchive = vi.fn(() => '{}');

  vi.useFakeTimers();
  try {
    const frames = new Map<number, FrameRequestCallback>();
    let frameId = 1;
    vi.stubGlobal('requestAnimationFrame', vi.fn((cb: FrameRequestCallback) => {
      const id = frameId++;
      frames.set(id, cb);
      return id;
    }));
    vi.stubGlobal('cancelAnimationFrame', vi.fn((id: number) => { frames.delete(id); }));

    Object.defineProperty(client, 'usesWorker', { value: true, configurable: true });
    Object.defineProperty(client, 'workerSynced', { value: false, configurable: true });
    planner.planAhead = vi.fn(() => 0);
    planner.planAheadAsync = vi.fn(async () => 0);

    const turnBefore = useGame.getState().views![0].turn;
    void useGame.getState().toggleReady();
    // Turn resolves after 30 ms, but before any animation frame is drawn, unsynced Worker must wait.
    await vi.advanceTimersByTimeAsync(150);
    expect(useGame.getState().views![0].turn).toBe(turnBefore + 1);
    expect(planner.planAheadAsync).not.toHaveBeenCalled();
    expect(frames.size).toBeGreaterThan(0);

    // Once the animation frame fires, the Worker sync + preplan starts on the next tick.
    const pendingFrames = [...frames.values()];
    frames.clear();
    for (const cb of pendingFrames) cb(performance.now());
    await vi.advanceTimersByTimeAsync(0);
    expect(planner.planAheadAsync).toHaveBeenCalledTimes(1);
    expect(planner.planAhead).not.toHaveBeenCalled();
  } finally {
    useGame.setState(useGame.getInitialState(), true);
    vi.useRealTimers();
  }
});
