import { afterEach, expect, it, vi } from 'vitest';
import { rustMapFlag } from './flag';

afterEach(() => vi.unstubAllGlobals());

it('is off unless the address asks for the Rust map', () => {
  vi.stubGlobal('OffscreenCanvas', class {});
  for (const search of ['', '?client=wasm', '?rustmap=0', '?rustmap', '?map3d=1']) expect(rustMapFlag(search), search).toBeNull();
  expect(rustMapFlag('?client=wasm&rustmap=1')).toBe('auto');
  expect(rustMapFlag('?rustmap=webgl2')).toBe('webgl2');
});

it('keeps the ordinary map where the renderer cannot run', () => {
  expect(rustMapFlag('?rustmap=1')).toBeNull(); // no OffscreenCanvas here
  vi.stubGlobal('OffscreenCanvas', class {});
  // Lockdown Mode turns WebAssembly off.
  vi.stubGlobal('WebAssembly', undefined);
  expect(rustMapFlag('?rustmap=1')).toBeNull();
});
