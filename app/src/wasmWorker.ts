// Dedicated Web Worker hosting a `legatum-wasm` Game instance for off-main-thread
// AI planning (`planAhead`), turn resolution (`endTurn`),
// and full-state save/archive serialization (`save`).
import type {
  WorkerEndTurnRequest,
  WorkerEndTurnResponse,
  WorkerRequest,
  WorkerResponse,
} from './wasmWorkerBridge';

export interface WorkerWasmGame {
  view(p: number): string;
  player_city_fire_snapshot?(player: number): string;
  player_game_report?(player: number, neutral: boolean, compact: boolean): string;
  observer_view?(): string;
  end_turn(humanOrdersJson: string): string;
  plan_ahead?(): number;
  save(): string;
  archive(): string;
  public_archive?(): string;
  record_turn_time?(turn: number, endedAt: string, activeSeconds: number, era: number, sessionId: string, workloadJson?: string): void;
  record_frame_time?(timeJson: string): void;
  fork_archive(): void;
  free?(): void;
}

export interface WorkerWasmModule {
  default?: (input?: unknown) => Promise<unknown>;
  Game: {
    new (setupJson: string): WorkerWasmGame;
    load(json: string): WorkerWasmGame;
  };
}

/**
 * Pure request dispatcher used by both the Web Worker runtime and unit tests.
 * Keeps a single `WorkerWasmGame` instance initialized lazily via `loadMod`.
 */
export function createWorkerDispatcher(loadMod: () => Promise<WorkerWasmModule>) {
  let modPromise: Promise<WorkerWasmModule> | null = null;
  let game: WorkerWasmGame | null = null;

  const ensureMod = (): Promise<WorkerWasmModule> => {
    modPromise ??= loadMod().catch((err) => {
      modPromise = null;
      throw err;
    });
    return modPromise;
  };

  const requireGame = (): WorkerWasmGame => {
    if (!game) throw new Error('No game in progress');
    return game;
  };

  const replaceGame = (next: WorkerWasmGame) => {
    const prev = game;
    game = next;
    prev?.free?.();
  };

  async function dispatch(req: WorkerRequest): Promise<WorkerResponse> {
    try {
      switch (req.method) {
        case 'newGame': {
          const mod = await ensureMod();
          const args = req.args as { setupJson: string };
          const next = new mod.Game(args.setupJson);
          replaceGame(next);
          return { id: req.id, ok: true, result: { save: next.save() } };
        }
        case 'load': {
          const mod = await ensureMod();
          const args = req.args as { saveJson: string };
          const next = mod.Game.load(args.saveJson);
          replaceGame(next);
          return { id: req.id, ok: true, result: null };
        }
        case 'planAhead': {
          const g = requireGame();
          const left = g.plan_ahead?.() ?? 0;
          return { id: req.id, ok: true, result: { left } };
        }
        case 'endTurn': {
          const g = requireGame();
          const args = req.args as WorkerEndTurnRequest;
          const resultJson = g.end_turn(args.humanOrdersJson);
          // Record the resolved views before archive timing clears Rust's view cache.
          // The save and archives below still include both timing records.
          const cityFireJson: (string | null)[] = [];
          const viewsJson = args.observerView
            ? [typeof g.observer_view === 'function' ? g.observer_view() : g.view(0)]
            : args.viewsFor.map((p) => {
              const view = g.view(p);
              // Read immediately, while this seat's fogged view is still cached in Rust.
              try {
                cityFireJson.push(g.player_city_fire_snapshot?.(p) ?? null);
              } catch {
                cityFireJson.push(null); // Optional forecast, never replay a committed turn for it.
              }
              return view;
            });
          if (args.turnTime && typeof g.record_turn_time === 'function') {
            try {
              const t = args.turnTime;
              g.record_turn_time(t.turn, t.endedAt, t.activeSeconds, t.era, t.sessionId, t.workloadJson);
            } catch { /* Non-fatal telemetry; matches main-thread behavior. */ }
          }
          if (args.frameTimeJson && typeof g.record_frame_time === 'function') {
            try {
              g.record_frame_time(args.frameTimeJson);
            } catch { /* Non-fatal telemetry; matches main-thread behavior. */ }
          }
          let save: string | null = null;
          let saveError: string | null = null;
          try {
            save = g.save();
          } catch (e) {
            saveError = e instanceof Error ? e.message : String(e);
          }
          const parsedFinished = (() => {
            try { return Boolean((JSON.parse(resultJson) as { finished?: boolean }).finished); } catch { return false; }
          })();
          let gameReportsJson: (string | null)[] | undefined;
          let neutralGameReportJson: string | null | undefined;
          if (parsedFinished && typeof g.player_game_report === 'function') {
            const reportPlayers = args.observerView ? [0] : args.viewsFor;
            gameReportsJson = reportPlayers.map((p) => {
              try {
                const raw = g.player_game_report!(p, false, true);
                return raw && raw !== 'null' ? raw : null;
              } catch {
                return null;
              }
            });
            try {
              const raw = g.player_game_report(reportPlayers[0] ?? 0, true, true);
              neutralGameReportJson = raw && raw !== 'null' ? raw : null;
            } catch {
              neutralGameReportJson = null;
            }
          }
          let archiveJson: string | null = null;
          let publicArchiveJson: string | null = null;
          if (args.includeArchive || parsedFinished) {
            try { archiveJson = g.archive(); } catch { archiveJson = null; }
          }
          if (args.includePublicArchive || parsedFinished) {
            try {
              publicArchiveJson = typeof g.public_archive === 'function' ? g.public_archive() : (archiveJson ?? g.archive());
            } catch {
              publicArchiveJson = null;
            }
          }
          const response: WorkerEndTurnResponse = {
            resultJson,
            save,
            saveError,
            viewsJson,
            cityFireJson: args.observerView ? undefined : cityFireJson,
            gameReportsJson,
            neutralGameReportJson,
            archiveJson,
            publicArchiveJson,
          };
          return { id: req.id, ok: true, result: response };
        }
        case 'save': {
          const g = requireGame();
          return { id: req.id, ok: true, result: { save: g.save() } };
        }
        case 'forkArchive': {
          const g = requireGame();
          g.fork_archive();
          return { id: req.id, ok: true, result: null };
        }
        case 'dispose': {
          const prev = game;
          game = null;
          prev?.free?.();
          return { id: req.id, ok: true, result: null };
        }
        default:
          return { id: (req as WorkerRequest).id, ok: false, error: `Unknown worker method: ${String((req as WorkerRequest).method)}` };
      }
    } catch (err) {
      const error = err instanceof Error ? err.message : String(err);
      return { id: req.id, ok: false, error };
    }
  }

  return { dispatch };
}

// Worker runtime entrypoint (skipped when imported in Node/Vitest unit tests).
const workerSelf = globalThis as unknown as {
  postMessage?: (msg: unknown) => void;
  onmessage?: ((event: { data: unknown }) => void) | null;
  document?: unknown;
};

if (typeof workerSelf.document === 'undefined' && typeof workerSelf.postMessage === 'function') {
  // Begin fetching and instantiating WASM immediately on Worker startup so it runs in parallel with main-thread setup.
  let eagerMod: Promise<WorkerWasmModule> | null = (async () => {
    const mod = (await import('./wasm-pkg/legatum.js')) as unknown as WorkerWasmModule;
    if (typeof mod.default === 'function') await mod.default();
    return mod;
  })().catch((err) => {
    eagerMod = null;
    throw err;
  });
  const dispatcher = createWorkerDispatcher(() => {
    if (eagerMod) return eagerMod;
    return (async () => {
      const mod = (await import('./wasm-pkg/legatum.js')) as unknown as WorkerWasmModule;
      if (typeof mod.default === 'function') await mod.default();
      return mod;
    })();
  });

  // Process messages strictly in FIFO order so `load` always finishes before `planAhead`/`endTurn`.
  let queue: Promise<void> = Promise.resolve();
  workerSelf.onmessage = (event: { data: unknown }) => {
    const req = event.data as WorkerRequest;
    queue = queue.then(async () => {
      const res = await dispatcher.dispatch(req);
      workerSelf.postMessage!(res);
    });
  };
}
