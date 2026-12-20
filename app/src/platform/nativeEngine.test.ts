import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { NATIVE_PROTOCOL, NativeGame, nativeEngineAvailable, nativeEngineModule, resetNativeEngineForTests } from './nativeEngine';
import { Game } from '../engineGame';

type Req = { m: string; h?: number; a?: unknown[] };
let requests: Req[] = [];

/** A stand-in for the iPhone shell: answers each engine request like crates/native does. */
function shell(answer: (req: Req) => unknown = () => null, opts: { mark?: unknown } = {}) {
  requests = [];
  vi.stubGlobal('window', {
    legatumNativeEngine: 'mark' in opts ? opts.mark : NATIVE_PROTOCOL,
    prompt: (text: string) => {
      expect(text.startsWith('legatum-engine:')).toBe(true);
      const req = JSON.parse(text.slice('legatum-engine:'.length)) as Req;
      requests.push(req);
      try {
        return JSON.stringify({ ok: true, v: answer(req) });
      } catch (e) {
        return JSON.stringify({ ok: false, e: (e as Error).message });
      }
    },
  });
}

beforeEach(() => resetNativeEngineForTests());
afterEach(() => { vi.unstubAllGlobals(); resetNativeEngineForTests(); });

it('is off without the shell\'s mark, so the website and older iPhone shells keep WebAssembly', () => {
  vi.stubGlobal('window', { prompt: () => null });
  expect(nativeEngineAvailable()).toBe(false);
  resetNativeEngineForTests();
  shell(undefined, { mark: 2 });
  expect(nativeEngineAvailable()).toBe(false);
});

it('turns each method into one request with the game handle, leaving out nothing', () => {
  shell((req) => (req.m === 'new' ? 7 : req.m === 'turn' ? 3 : `${req.m}-answer`));
  expect(nativeEngineAvailable()).toBe(true);
  const game = new NativeGame('{"seed":1}') as unknown as Record<string, (...a: unknown[]) => unknown>;
  // The page's first call opens it, so the engine drops games an earlier page in this web view left behind.
  expect(requests.slice(0, 2)).toEqual([{ m: 'open' }, { m: 'new', a: ['{"seed":1}'] }]);
  expect(game.turn()).toBe(3);
  expect(requests.filter((r) => r.m === 'open')).toHaveLength(1);
  expect(game.end_turn('{}')).toBe('end_turn-answer');
  // Optional arguments left out travel as null, as WebAssembly receives them.
  game.forecast(0, 5, 1, -2, 'Melee', undefined, '[1]');
  expect(requests.at(-1)).toEqual({ m: 'forecast', h: 7, a: [0, 5, 1, -2, 'Melee', null, '[1]'] });
});

it('reports the engine\'s own message when a call fails', () => {
  shell((req) => { if (req.m === 'load') throw new Error('incompatible rules version: saved 3, current 4'); return null; });
  expect(() => NativeGame.load('{}')).toThrow('incompatible rules version: saved 3, current 4');
});

it('frees a game once, and refuses calls after', () => {
  shell((req) => (req.m === 'load' ? 2 : null));
  const game = NativeGame.load('{"save":1}');
  game.free();
  game.free();
  expect(requests.filter((r) => r.m === 'free')).toEqual([{ m: 'free', h: 2 }]);
  expect(() => (game as unknown as { hash(): string }).hash()).toThrow('already closed');
});

it('answers the Game class functions and the free functions without a game', () => {
  shell((req) => `${req.m}:${(req.a ?? []).join(',')}`);
  expect((NativeGame as unknown as { site_blocker(...a: unknown[]): string }).site_blocker('{}', 1, 2)).toBe('site_blocker:{},1,2');
  const mod = nativeEngineModule() as { advisor_orders(v: string): string; Game: unknown };
  expect(mod.Game).toBe(NativeGame);
  expect(mod.advisor_orders('{"v":1}')).toBe('advisor_orders:{"v":1}');
});

it('sends the modules that call the engine directly to the native engine in the iPhone app', () => {
  shell((req) => (req.m === 'standard_setup' ? '{"players":[]}' : req.m === 'new' ? 9 : null));
  expect(Game.standard_setup('1', 'India', 'India', 'A', 'B')).toBe('{"players":[]}');
  expect(new Game('{}')).toBeInstanceOf(NativeGame);
});
