// Builds relief patches off the main thread (relief.ts is pure TS); see reliefJobs.ts.
import { buildReliefPatch } from './relief';
import { decodeTerrain, type ReliefJob } from './reliefJobs';

self.onmessage = (ev: MessageEvent<ReliefJob>) => {
  const { id, w, h, codes, tiles, sig, scale } = ev.data;
  const patch = buildReliefPatch({ w, h, terrainAt: decodeTerrain(codes) }, tiles, sig, scale);
  (self as unknown as Worker).postMessage({ id, patch }, [patch.rgba.buffer, patch.rock.buffer]);
};
