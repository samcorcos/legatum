// Drift guard for the iPhone's native engine (issue 2280): every function the WebAssembly package offers the game
// must also reach the native engine, through nativeEngine.ts's lists and a dispatcher arm in crates/native/src/lib.rs.
// A method added to legatum_wasm::Game without both would work on the website and fail on the phone.
import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { FREE_FUNCTIONS, GAME_METHODS, STATIC_METHODS } from './nativeEngine';

const read = (path: string) => readFileSync(new URL(path, import.meta.url), 'utf8');
const dts = read('../wasm-pkg/legatum.d.ts');
const native = read('../../../crates/native/src/lib.rs');

// Functions the phone does not need: online hosting keeps WebAssembly, WASM-only challenger benchmarks stay in Node,
// campaign previews are web-only, and the rest are the package's own plumbing.
const NOT_NATIVE = new Set(['free', 'constructor', 'initSync', 'online_rules_version', 'set_hard_search_spec', 'campaign_preview']);

function gameClass(): { methods: string[]; statics: string[] } {
  const start = dts.indexOf('export class Game {');
  const body = dts.slice(start, dts.indexOf('\n}\n', start));
  const methods: string[] = [];
  const statics: string[] = [];
  for (const m of body.matchAll(/^ {4}(static )?([a-z_]+)\(/gm)) {
    if (NOT_NATIVE.has(m[2])) continue;
    (m[1] ? statics : methods).push(m[2]);
  }
  return { methods, statics };
}

it('lists every Game method, static function and free function the WebAssembly package has', () => {
  const { methods, statics } = gameClass();
  expect(methods.length).toBeGreaterThan(20);
  expect([...GAME_METHODS].sort()).toEqual([...methods].sort());
  // `new` and `load` are sent by NativeGame itself.
  expect([...STATIC_METHODS, 'load'].sort()).toEqual([...statics].sort());
  const free = [...dts.matchAll(/^export function ([a-z_A-Z]+)\(/gm)].map((m) => m[1]).filter((f) => !NOT_NATIVE.has(f));
  expect([...FREE_FUNCTIONS].sort()).toEqual(free.sort());
});

it('the native dispatcher answers every listed name', () => {
  expect(native).toContain('method == "free"');
  const missing = [...GAME_METHODS, ...STATIC_METHODS, ...FREE_FUNCTIONS, 'new', 'load', 'protocol', 'open']
    .filter((name) => !native.includes(`"${name}" =>`));
  expect(missing).toEqual([]);
});
