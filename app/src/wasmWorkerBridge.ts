// Typed RPC bridge to the WASM Web Worker (`wasmWorker.ts`).
//
// Runs heavy engine work (AI planning, turn resolution, and full-state save serialization)
// off the browser's main thread. Falls back cleanly when `Worker` is unavailable
// (Node/Vitest) or construction fails (e.g. restricted CSP).

export interface WorkerTurnTime {
  turn: number;
  endedAt: string;
  activeSeconds: number;
  era: number;
  sessionId: string;
  workloadJson?: string;
}

export interface WorkerEndTurnRequest {
  humanOrdersJson: string;
  viewsFor: number[];
  observerView?: boolean;
  turnTime?: WorkerTurnTime;
  frameTimeJson?: string;
  includeArchive?: boolean;
  includePublicArchive?: boolean;
}

export interface WorkerEndTurnResponse {
  resultJson: string;
  save: string | null;
  saveError?: string | null;
  viewsJson: string[];
  /** Same seat order as viewsJson. Null means unavailable, distinct from an empty shot list. */
  cityFireJson?: (string | null)[];
  archiveJson?: string | null;
  publicArchiveJson?: string | null;
}

export interface WorkerMethodMap {
  load: { args: { saveJson: string }; result: null };
  newGame: { args: { setupJson: string }; result: { save: string } };
  planAhead: { args: undefined; result: { left: number } };
  endTurn: { args: WorkerEndTurnRequest; result: WorkerEndTurnResponse };
  save: { args: undefined; result: { save: string } };
  forkArchive: { args: undefined; result: null };
  dispose: { args: undefined; result: null };
}

export type WorkerMethod = keyof WorkerMethodMap;

export interface WorkerRequest<M extends WorkerMethod = WorkerMethod> {
  id: number;
  method: M;
  args: WorkerMethodMap[M]['args'];
}

export type WorkerResponse =
  | { id: number; ok: true; result: unknown }
  | { id: number; ok: false; error: string };

/** Minimal Worker surface needed by the bridge (allows lightweight mock workers in unit tests). */
export interface WorkerLike {
  postMessage(message: unknown): void;
  terminate(): void;
  onmessage: ((event: { data: unknown }) => void) | null;
  onerror: ((event: { message?: string; error?: unknown }) => void) | null;
  onmessageerror?: ((event: unknown) => void) | null;
}

/** Thrown when an in-flight Worker request is superseded by a newer game state or disposal. */
export class WasmWorkerCancelledError extends Error {
  readonly cancelled = true;
  constructor(message = 'WASM worker request cancelled') {
    super(message);
    this.name = 'WasmWorkerCancelledError';
  }
}

export function isWorkerCancelledError(error: unknown): error is WasmWorkerCancelledError {
  return error instanceof WasmWorkerCancelledError ||
    (typeof error === 'object' && error !== null && (error as { cancelled?: unknown }).cancelled === true);
}

interface PendingCall {
  resolve: (value: unknown) => void;
  reject: (reason: unknown) => void;
  epoch: number;
}

/**
 * Default browser Worker factory using Vite's native module worker bundling.
 * Returns null when Workers are unavailable or blocked by environment/CSP.
 */
export function createBrowserWasmWorker(): WorkerLike | null {
  if (typeof Worker === 'undefined') return null;
  try {
    return new Worker(new URL('./wasmWorker.ts', import.meta.url), { type: 'module' }) as unknown as WorkerLike;
  } catch {
    return null;
  }
}

export class WasmWorkerBridge {
  private worker: WorkerLike | null = null;
  private nextId = 1;
  private epoch = 0;
  private disposed = false;
  private failed = false;
  private pending = new Map<number, PendingCall>();

  constructor(private readonly factory: () => WorkerLike | null = createBrowserWasmWorker) {}

  /** True while this bridge can dispatch work to a Worker (either live or lazily constructible). */
  get available(): boolean {
    if (this.disposed || this.failed) return false;
    return this.worker !== null || typeof Worker !== 'undefined' || this.factory !== createBrowserWasmWorker;
  }

  /** Changes whenever `invalidate` or `dispose` supersedes the requests made so far. */
  get requestEpoch(): number {
    return this.epoch;
  }

  /** True if the underlying Worker has been instantiated and is currently alive. */
  get active(): boolean {
    return this.worker !== null && !this.disposed && !this.failed;
  }

  /**
   * Ensure the Worker is started and wired up. Returns false if Worker creation fails so callers
   * can fall back cleanly to in-process execution.
   */
  ensureStarted(): boolean {
    if (this.disposed || this.failed) return false;
    if (this.worker) return true;
    let w: WorkerLike | null = null;
    try {
      w = this.factory();
    } catch {
      w = null;
    }
    if (!w) {
      this.failed = true;
      return false;
    }
    w.onmessage = (event) => this.handleMessage(event.data as WorkerResponse);
    w.onerror = (event) => {
      const msg = event?.message || (event?.error instanceof Error ? event.error.message : 'WASM worker crashed');
      this.failAll(new Error(msg));
    };
    w.onmessageerror = () => {
      this.failAll(new Error('WASM worker message deserialization failed'));
    };
    this.worker = w;
    return true;
  }

  /**
   * Bump the request epoch and reject any in-flight calls from earlier epochs.
   * Call when switching games (New Game, Load Game, Exit/Reset) so stale responses are never applied.
   */
  invalidate(reason = 'Superseded by a new game state'): void {
    this.epoch++;
    for (const [id, entry] of this.pending) {
      if (entry.epoch < this.epoch) {
        this.pending.delete(id);
        entry.reject(new WasmWorkerCancelledError(reason));
      }
    }
  }

  call<M extends WorkerMethod>(method: M, args: WorkerMethodMap[M]['args']): Promise<WorkerMethodMap[M]['result']> {
    if (!this.ensureStarted() || !this.worker) {
      return Promise.reject(new Error('WASM worker is unavailable'));
    }
    const id = this.nextId++;
    const callEpoch = this.epoch;
    return new Promise((resolve, reject) => {
      this.pending.set(id, {
        resolve: resolve as (value: unknown) => void,
        reject,
        epoch: callEpoch,
      });
      const req: WorkerRequest<M> = { id, method, args };
      try {
        this.worker!.postMessage(req);
      } catch (err) {
        this.pending.delete(id);
        this.failAll(err instanceof Error ? err : new Error(String(err)));
        reject(err);
      }
    });
  }

  /** Permanently disable this worker (e.g. WASM fetch/init or initial sync failed) and terminate it. */
  disable(error = new Error('WASM worker disabled')): void {
    if (this.disposed || this.failed) return;
    this.failAll(error);
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.epoch++;
    for (const entry of this.pending.values()) {
      entry.reject(new WasmWorkerCancelledError('WASM worker disposed'));
    }
    this.pending.clear();
    if (this.worker) {
      try { this.worker.terminate(); } catch { /* ignore */ }
      this.worker = null;
    }
  }

  private handleMessage(res: WorkerResponse): void {
    if (!res || typeof res.id !== 'number') return;
    const entry = this.pending.get(res.id);
    if (!entry) return;
    this.pending.delete(res.id);
    if (entry.epoch !== this.epoch) {
      entry.reject(new WasmWorkerCancelledError());
      return;
    }
    if (res.ok) entry.resolve(res.result);
    else entry.reject(new Error(res.error));
  }

  private failAll(error: Error): void {
    this.failed = true;
    const w = this.worker;
    this.worker = null;
    if (w) {
      try { w.terminate(); } catch { /* ignore */ }
    }
    for (const entry of this.pending.values()) {
      entry.reject(error);
    }
    this.pending.clear();
  }
}
