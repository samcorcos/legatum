// The iPhone app's engine runs as native code (crates/native, issue 2280), not WebAssembly: with Lockdown Mode on,
// iOS turns WebAssembly off in the app's web view, or runs it with no compilers at about 30 s a turn. The app's shell
// (mobile/ios/App/LegatumEngine/Sources/LegatumEngine/EngineBridge.swift) answers `prompt()` calls that start with PREFIX synchronously, so every
// engine call stays an ordinary function call, as with WebAssembly. Native turns take milliseconds, so the engine
// runs on the main thread and the background Worker is not used.
//
// The shell marks the page before it loads (`window.legatumNativeEngine = PROTOCOL`); without the mark (the website,
// the desktop app, an older iPhone shell) nothing here runs and the game uses WebAssembly.

const PREFIX = 'legatum-engine:';
/** Must match `legatum_native::PROTOCOL`. */
export const NATIVE_PROTOCOL = 1;

type Answer = { ok: true; v: unknown } | { ok: false; e: string };
interface Request { m: string; h?: number; a?: unknown[] }

let marked: boolean | null = null;
let opened = false;

/** The app shell provides the native engine (checked once; the mark is set before the page's scripts run). */
export function nativeEngineAvailable(): boolean {
  if (marked === null) {
    try {
      marked = typeof window !== 'undefined'
        && (window as Window & { legatumNativeEngine?: unknown }).legatumNativeEngine === NATIVE_PROTOCOL
        && typeof window.prompt === 'function';
    } catch {
      marked = false;
    }
  }
  return marked;
}

/** Tests only: forget the cached answer. */
export function resetNativeEngineForTests(): void { marked = null; opened = false; }

function send(request: Request): unknown {
  // A page's first call tells the engine a new page started in this web view, so it drops the games an earlier page
  // left behind (after a reload, or when WebKit restarts a crashed page, that page can no longer free them).
  if (!opened) {
    opened = true;
    ask({ m: 'open' });
  }
  return ask(request);
}

function ask(request: Request): unknown {
  const raw = window.prompt(PREFIX + JSON.stringify(request));
  if (raw === null || raw === undefined) throw new Error('The game engine did not answer');
  const answer = JSON.parse(raw) as Answer;
  if (!answer.ok) throw new Error(answer.e);
  return answer.v;
}

/** `undefined` arguments (optional ones left out) travel as `null`, as WebAssembly receives them. */
const args = (list: unknown[]): unknown[] => list.map((v) => (v === undefined ? null : v));

const freeHandle = (h: number): void => { try { send({ m: 'free', h }); } catch { /* the game is gone either way */ } };
const finalizer = typeof FinalizationRegistry === 'function' ? new FinalizationRegistry<number>(freeHandle) : null;

// The methods each game answers (legatum_wasm::Game; crates/native/src/lib.rs dispatches them).
export const GAME_METHODS = [
  'archive', 'assault', 'combined_forecast', 'continue_after_victory', 'end_early', 'end_turn', 'forecast', 'fork_archive', 'hash',
  'observer_view', 'observer_view_for', 'plan_ahead', 'player_city_fire_on_unit', 'player_city_fire_snapshot', 'player_game_report', 'player_raze_lost_aircraft',
  'player_settlement_site', 'player_settlement_sites', 'player_site_blocker', 'player_site_blockers',
  'player_units_can_reach', 'public_archive', 'record_frame_time', 'record_turn_time', 'save', 'settlement_answer', 'suggest_deal_gold',
  'suggest_trade_gold', 'training_begin', 'training_finish', 'training_game_id', 'training_step', 'turn', 'validate',
  'view',
] as const;
// Functions of the Game class that need no game.
export const STATIC_METHODS = [
  'city_fire_on_unit', 'client_call', 'combat_projection', 'known_threats', 'lobby_call', 'music_call', 'production_cost',
  'replay_tape', 'settlement_site', 'settlement_sites', 'settlement_sites_full', 'site_blocker', 'site_blockers',
  'standard_setup', 'units_can_reach',
] as const;
export const FREE_FUNCTIONS = ['advisor_orders', 'city_automation_orders', 'explore_step', 'mission_trees', 'province_joins', 'visible_events_json'] as const;

type Fn = (...a: unknown[]) => unknown;

/** A game held by the native engine, with the same methods as the WebAssembly `Game`. */
export class NativeGame {
  private handle: number | null;

  constructor(setupJson: string) {
    this.handle = NativeGame.adopt(send({ m: 'new', a: [setupJson] }), this);
  }

  static load(json: string): NativeGame {
    const game = Object.create(NativeGame.prototype) as NativeGame;
    game.handle = NativeGame.adopt(send({ m: 'load', a: [json] }), game);
    return game;
  }

  private static adopt(h: unknown, game: NativeGame): number {
    if (typeof h !== 'number') throw new Error('The game engine could not start this game');
    finalizer?.register(game, h, game);
    return h;
  }

  /** Drop the engine's copy of this game now rather than when the page forgets it. */
  free(): void {
    if (this.handle === null) return;
    finalizer?.unregister(this);
    freeHandle(this.handle);
    this.handle = null;
  }

  /** @internal */
  call(m: string, a: unknown[]): unknown {
    if (this.handle === null) throw new Error('This game was already closed');
    return send({ m, h: this.handle, a: args(a) });
  }
}

for (const m of GAME_METHODS) {
  Object.defineProperty(NativeGame.prototype, m, { value(this: NativeGame, ...a: unknown[]) { return this.call(m, a); } });
}
for (const m of STATIC_METHODS) {
  Object.defineProperty(NativeGame, m, { value: (...a: unknown[]) => send({ m, a: args(a) }) });
}

let module: Record<string, unknown> | null = null;

/**
 * The native engine in the shape of the WebAssembly package (`wasm-pkg/legatum.js`): `Game` and the free functions.
 * Online hosting (`BrowserHost`) is not in it: hosting loads the WebAssembly package itself.
 */
export function nativeEngineModule(): Record<string, unknown> {
  if (!module) {
    module = { Game: NativeGame };
    for (const m of FREE_FUNCTIONS) module[m] = ((...a: unknown[]) => send({ m, a: args(a) })) as Fn;
  }
  return module;
}
