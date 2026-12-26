// Relief patches take tens to hundreds of milliseconds each, so they are built in a worker and arrive later: the
// terrain cache asks for the patches it needs, keeps drawing what it has, and repaints when one arrives. Where no
// worker exists (tests, very old browsers) a patch is built at once on the asking thread.
import type { Terrain } from '../types';
import { buildReliefPatch, type ReliefPatch } from './relief';

const CODES: (Terrain | null)[] = [null, 'Ocean', 'Coast', 'Grassland', 'Plains', 'Forest', 'Hills', 'Desert', 'Tundra', 'Mountains'];
export interface ReliefJob { id: number; w: number; h: number; codes: Uint8Array; tiles: number[]; sig: string; scale?: number }

export function encodeTerrain(n: number, terrainAt: (i: number) => Terrain | null): Uint8Array {
  const out = new Uint8Array(n);
  for (let i = 0; i < n; i++) out[i] = Math.max(0, CODES.indexOf(terrainAt(i)));
  return out;
}
export const decodeTerrain = (codes: Uint8Array) => (i: number) => CODES[codes[i]] ?? null;

type WorkerState =
  | { kind: 'uninit' }
  | { kind: 'ready'; worker: Worker }
  | { kind: 'fallback' };

const MAX_COMPLETED = 64;

let state: WorkerState = { kind: 'uninit' };
let nextId = 1;
let epoch = 0;
const pending = new Map<number, string>();
const asked = new Set<string>();
const completed = new Map<string, ReliefPatch>();
const listeners = new Set<() => void>();

function notify(): void {
  epoch++;
  for (const cb of listeners) cb();
}

function cachePatch(patch: ReliefPatch): void {
  completed.delete(patch.sig);
  completed.set(patch.sig, patch);
  if (completed.size > MAX_COMPLETED) {
    const oldest = completed.keys().next().value;
    if (oldest !== undefined) completed.delete(oldest);
  }
}

function failWorker(wk: Worker): void {
  if (state.kind !== 'ready' || state.worker !== wk) return;
  state = { kind: 'fallback' };
  try { wk.terminate?.(); } catch { /* Already stopped. */ }
  pending.clear();
  asked.clear();
  notify();
}

function getWorker(): Worker | null {
  if (state.kind === 'ready') return state.worker;
  if (state.kind === 'fallback') return null;
  let wk: Worker | null = null;
  try {
    wk = typeof Worker === 'undefined' ? null : new Worker(new URL('./relief.worker.ts', import.meta.url), { type: 'module' });
  } catch {
    wk = null;
  }
  if (!wk) {
    state = { kind: 'fallback' };
    return null;
  }
  state = { kind: 'ready', worker: wk };
  wk.addEventListener('message', (ev: MessageEvent<{ id?: number; patch?: ReliefPatch }>) => {
    if (state.kind !== 'ready' || state.worker !== wk) return;
    const id = ev.data?.id;
    if (typeof id === 'number') {
      const sig = pending.get(id);
      pending.delete(id);
      if (sig !== undefined) asked.delete(sig);
    }
    if (ev.data?.patch) cachePatch(ev.data.patch);
    notify();
  });
  wk.addEventListener('error', () => failWorker(wk));
  wk.addEventListener('messageerror', () => failWorker(wk));
  return wk;
}

/** Ask for a patch; returns it at once when cached or when there is no worker. */
export function requestRelief(w: number, h: number, codes: Uint8Array, tiles: number[], sig: string, scale?: number): ReliefPatch | null {
  const cached = completed.get(sig);
  if (cached) {
    cachePatch(cached);
    return cached;
  }
  const wk = getWorker();
  if (!wk) {
    const patch = buildReliefPatch({ w, h, terrainAt: decodeTerrain(codes) }, tiles, sig, scale);
    cachePatch(patch);
    return patch;
  }
  if (asked.has(sig)) return null;
  asked.add(sig);
  const id = nextId++;
  pending.set(id, sig);
  try {
    wk.postMessage({ id, w, h, codes, tiles, sig, scale } satisfies ReliefJob);
  } catch {
    pending.delete(id);
    asked.delete(sig);
    failWorker(wk);
    const patch = buildReliefPatch({ w, h, terrainAt: decodeTerrain(codes) }, tiles, sig, scale);
    cachePatch(patch);
    return patch;
  }
  return null;
}

/**
 * Finished patches matching `wanted` (and not already in `have`), without removing them from the shared cache
 * so sibling `TerrainCache`s (hot-seat seats, `WorldBackdrop`) never steal or discard each other's patches.
 * With no arguments, returns all currently cached finished patches.
 */
export function takeRelief(
  wanted?: ReadonlySet<string> | ReadonlyMap<string, unknown>,
  have?: ReadonlySet<string> | ReadonlyMap<string, unknown>,
): ReliefPatch[] {
  if (!wanted) return [...completed.values()];
  const out: ReliefPatch[] = [];
  for (const sig of wanted.keys()) {
    if (have?.has(sig)) continue;
    const patch = completed.get(sig);
    if (patch) out.push(patch);
  }
  return out;
}

export const reliefEpoch = () => epoch;

export function reliefPending(wanted?: string | ReadonlySet<string> | ReadonlyMap<string, unknown>): boolean {
  if (wanted === undefined) return pending.size > 0;
  if (typeof wanted === 'string') return asked.has(wanted);
  for (const sig of wanted.keys()) if (asked.has(sig)) return true;
  return false;
}

export function onReliefLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}
