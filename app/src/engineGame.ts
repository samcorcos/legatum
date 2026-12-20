// The engine's `Game` class for the modules that call it directly (forecasts, settlement hints, the title backdrop):
// the native engine in the iPhone app (platform/nativeEngine.ts), WebAssembly everywhere else.
import { Game as WasmGame } from './wasm-pkg/legatum.js';
import { NativeGame, nativeEngineAvailable } from './platform/nativeEngine';

export const Game = new Proxy(WasmGame, {
  get: (target, key) => Reflect.get(nativeEngineAvailable() ? NativeGame : target, key),
  construct: (target, a: unknown[]) => (nativeEngineAvailable() ? new NativeGame(a[0] as string) : new target(a[0] as string)) as object,
}) as typeof WasmGame;
