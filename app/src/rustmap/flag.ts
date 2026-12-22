// The dev flag for the map drawn by the Rust renderer (crates/render in WebAssembly; plans/native-client.md, Phase 3).
// `?rustmap=1` draws with WebGPU, or WebGL2 where there is none; `?rustmap=webgl2` leaves WebGPU out.
type RustMapFlag = 'auto' | 'webgl2' | null;

/** What the address asks for. Null without the flag, and where WebAssembly is off (Lockdown Mode). */
export function rustMapFlag(search: string = globalThis.location?.search ?? ''): RustMapFlag {
  if (typeof WebAssembly === 'undefined' || typeof OffscreenCanvas === 'undefined') return null;
  const asked = new URLSearchParams(search).get('rustmap');
  return asked === '1' ? 'auto' : asked === 'webgl2' ? 'webgl2' : null;
}
