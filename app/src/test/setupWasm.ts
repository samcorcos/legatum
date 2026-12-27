import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { vi } from 'vitest';
import { Game, mission_trees } from '../wasm-pkg/legatum.js';

const MODULE_KEY = Symbol.for('legatum.test.wasmModule');

function cachedWasmModule(): WebAssembly.Module {
  const g = globalThis as Record<symbol, WebAssembly.Module | undefined>;
  let mod = g[MODULE_KEY];
  if (!mod) {
    mod = new WebAssembly.Module(readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')));
    g[MODULE_KEY] = mod;
  }
  return mod;
}

// Lazily initialize WASM on first actual engine call across every export (including direct
// imports of Game / free functions), so non-WASM unit tests never pay the 15 MB compile cost.
vi.mock('../wasm-pkg/legatum.js', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../wasm-pkg/legatum.js')>();
  let initialized = false;
  const ensure = () => {
    if (initialized) return;
    actual.initSync({ module: cachedWasmModule() });
    initialized = true;
  };
  const wrapped: Record<string, unknown> = {
    ...actual,
    initSync: (arg?: Parameters<typeof actual.initSync>[0]) => {
      const res = actual.initSync(arg ?? { module: cachedWasmModule() });
      initialized = true;
      return res;
    },
    default: async (arg?: Parameters<typeof actual.default>[0]) => {
      if (arg === undefined) {
        ensure();
        return;
      }
      const res = await actual.default(arg);
      initialized = true;
      return res;
    },
  };
  for (const [k, v] of Object.entries(actual)) {
    if (k === 'default' || k === 'initSync') continue;
    if (typeof v === 'function') {
      wrapped[k] = new Proxy(v, {
        apply(target, thisArg, args) {
          ensure();
          return Reflect.apply(target, thisArg, args);
        },
        construct(target, args, newTarget) {
          ensure();
          return Reflect.construct(target, args, newTarget);
        },
        get(target, prop, receiver) {
          const val = Reflect.get(target, prop, receiver);
          if (typeof val === 'function') {
            return (...args: unknown[]) => {
              ensure();
              return Reflect.apply(val, target, args);
            };
          }
          return val;
        },
      });
    }
  }
  return wrapped;
});

(globalThis as { __legatumClientCall?: (view: string, request: string) => string }).__legatumClientCall =
  (view, request) => Game.client_call(view, request);
(globalThis as { __legatumLobbyCall?: (request: string) => string }).__legatumLobbyCall =
  (request) => Game.lobby_call(request);
// The missions' words, as the app reads them once its engine is loaded (missions/catalog.ts).
(globalThis as { __legatumMissionTrees?: () => string }).__legatumMissionTrees = mission_trees;
