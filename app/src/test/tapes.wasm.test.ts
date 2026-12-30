// The WebAssembly engine replays the recorded games that `crates/sim/tests/determinism.rs` replays natively.
// `replay_tape` throws unless the start and every turn have the recorded hash, also after a save and load.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';

const wasm = (file: string) => fileURLToPath(new URL(`../wasm-pkg/${file}`, import.meta.url));
const TAPES = fileURLToPath(new URL('../../../crates/sim/tests/fixtures/', import.meta.url));

describe.skipIf(!existsSync(wasm('legatum.js')))('recorded games in WebAssembly', () => {
  let replay: (tape: string) => string;
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js' as string);
    await mod.default({ module_or_path: readFileSync(wasm('legatum_bg.wasm')) });
    replay = mod.Game.replay_tape;
  });

  it.each(readdirSync(TAPES).filter((f) => f.endsWith('.json')))('%s', (file) => {
    const tape = readFileSync(TAPES + file, 'utf8');
    const recorded = (JSON.parse(tape) as { turns: { hash: string }[] }).turns.map((t) => t.hash);
    expect(recorded.length).toBeGreaterThan(0);
    expect(JSON.parse(replay(tape))).toEqual(recorded);
  }, 120_000);
});
