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

let worker: Worker | null | undefined;
let nextId = 1;
const pending = new Map<number, string>();
const asked = new Set<string>();
const ready: ReliefPatch[] = [];
const listeners = new Set<() => void>();

function getWorker(): Worker | null {
  if (worker !== undefined) return worker;
  try {
    worker = typeof Worker === 'undefined' ? null : new Worker(new URL('./relief.worker.ts', import.meta.url), { type: 'module' });
  } catch {
    worker = null;
  }
  worker?.addEventListener('message', (ev: MessageEvent<{ id: number; patch: ReliefPatch }>) => {
    const sig = pending.get(ev.data.id);
    pending.delete(ev.data.id);
    if (sig !== undefined) asked.delete(sig);
    ready.push(ev.data.patch);
    for (const cb of listeners) cb();
  });
  return worker;
}

/** Ask for a patch; returns it at once only when there is no worker. */
export function requestRelief(w: number, h: number, codes: Uint8Array, tiles: number[], sig: string, scale?: number): ReliefPatch | null {
  const wk = getWorker();
  if (!wk) return buildReliefPatch({ w, h, terrainAt: decodeTerrain(codes) }, tiles, sig, scale);
  if (asked.has(sig)) return null;
  asked.add(sig);
  const id = nextId++;
  pending.set(id, sig);
  wk.postMessage({ id, w, h, codes, tiles, sig, scale } satisfies ReliefJob);
  return null;
}

/** Patches finished since the last call. */
export function takeRelief(): ReliefPatch[] {
  return ready.splice(0, ready.length);
}
export const reliefPending = () => pending.size > 0;

export function onReliefLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}
