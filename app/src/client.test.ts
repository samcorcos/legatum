import { afterEach, describe, expect, it, vi } from 'vitest';
import { createClient } from './client';

const wasm = vi.hoisted(() => ({
  wasmAvailable: vi.fn<() => boolean>(),
  createWasmClient: vi.fn(),
}));
vi.mock('./wasmClient', () => wasm);
afterEach(() => { vi.resetAllMocks(); vi.unstubAllGlobals(); });

describe('createClient', () => {
  it('rejects when the WASM engine is missing', async () => {
    wasm.wasmAvailable.mockReturnValue(false);
    await expect(createClient()).rejects.toThrow('The game engine (WASM) is missing from this build. Run scripts/build-wasm.sh.');
    expect(wasm.createWasmClient).not.toHaveBeenCalled();
  });

  it.each([undefined, '', '?client=wasm', '?client=other', '?client=mock'])('uses WASM with location search %j', async (search) => {
    vi.stubGlobal('location', search === undefined ? undefined : { search });
    const client = { kind: 'wasm' };
    wasm.wasmAvailable.mockReturnValue(true);
    wasm.createWasmClient.mockResolvedValue(client);
    await expect(createClient()).resolves.toBe(client);
    expect(wasm.createWasmClient).toHaveBeenCalledOnce();
  });
});
