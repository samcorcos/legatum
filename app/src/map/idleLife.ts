// MapCanvas runs one idle clock for the 3D map's water, which moves in its shader. Nothing on the flat map moves by itself.
// Visible Ancient Ruins use the same 8 fps for their gleam, even inland, and so do woods, hedges and grass for the
// wind. Breathing figures alone need only 4 fps. Map animations off and reduced motion both stop the clock.
// Smoke over a city always means damage (smoulder.ts).
import type { PlayerView } from '../types';
import { pixelToHex, tileIndex } from '../hex';
import type { Pt } from './combatFx';
import { HEX_SIZE, centerX, centerY } from './grid';
import { buildRiverNetwork } from './riverArt';

/** How often the map redraws for idle life alone. */
export const IDLE_FPS = 8;
const WATER = new Set(['Ocean', 'Coast']);

type WaterTile = { x: number; y: number };
const waterTileCache = new WeakMap<PlayerView, WaterTile[]>();
function waterTilesOf(view: PlayerView): WaterTile[] {
  let list = waterTileCache.get(view);
  if (list) return list;
  list = [];
  for (let i = 0; i < view.tiles.length; i++) {
    const tile = view.tiles[i];
    if (!tile.visible || !tile.terrain || !WATER.has(tile.terrain)) continue;
    list.push({ x: centerX(i, view.width), y: centerY(i, view.width) });
  }
  waterTileCache.set(view, list);
  return list;
}

type RiverSegment = { mx: number; my: number };
const riverSegCache = new WeakMap<PlayerView, RiverSegment[]>();
function riverSegmentsOf(view: PlayerView): RiverSegment[] {
  let list = riverSegCache.get(view);
  if (list) return list;
  list = [];
  const net = buildRiverNetwork(view);
  if (net) {
    for (let i = 0; i < net.curves.length; i++) {
      const curve = net.curves[i];
      if (curve.estuary) continue;
      const mx = 0.25 * curve.p0.x + 0.5 * curve.pc.x + 0.25 * curve.p1.x;
      const my = 0.25 * curve.p0.y + 0.5 * curve.pc.y + 0.25 * curve.p1.y;
      const ti = tileIndex(pixelToHex(mx, my, HEX_SIZE), view.width, view.height);
      if (ti >= 0 && !view.tiles[ti]?.visible) continue;
      list.push({ mx, my });
    }
  }
  riverSegCache.set(view, list);
  return list;
}

export interface IdleView { toScreen(p: Pt): Pt; hexPx: number; far: boolean; w: number; h: number; dpr: number }

/** Whether any visible water tile or river segment is in view to drive the 3D water's motion. */
export function hasIdleWater(view: PlayerView, v: Pick<IdleView, 'toScreen' | 'hexPx' | 'far' | 'w' | 'h'>): boolean {
  if (v.far) return false;
  const R = v.hexPx;
  for (const wt of waterTilesOf(view)) {
    const c = v.toScreen(wt);
    if (c.x >= -R && c.x <= v.w + R && c.y >= -R && c.y <= v.h + R) return true;
  }
  for (const seg of riverSegmentsOf(view)) {
    const mid = v.toScreen({ x: seg.mx, y: seg.my });
    if (mid.x >= -R && mid.x <= v.w + R && mid.y >= -R && mid.y <= v.h + R) return true;
  }
  return false;
}

/** Light on the water and visible rivers: short vellum strokes that brighten and fade on a handful of tiles at a time. */
