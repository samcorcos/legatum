// Idle life: a held frame of the map is never dead (trailer research, 2026-10-24: "something moves in every frame").
// Light glints on the water now and then. Subtle by design: low contrast, slow, sparse, and only on tiles in view.
// No ambient town smoke: smoke over a city always means it is damaged (smoulder.ts). The map loop redraws for idle
// life at IDLE_FPS, not every frame, only while water in view can glint, and the Map animations toggle and reduced
// motion turn it off (MapCanvas).
import type { PlayerView } from '../types';
import { rnd, type Pt } from './combatFx';
import { centerX, centerY } from './grid';

/** How often the map redraws for idle life alone. */
export const IDLE_FPS = 8;
const GLINT_PERIOD = 5200;
const GLINT_MS = 700;
const WATER = new Set(['Ocean', 'Coast']);

type WaterTile = { index: number; x: number; y: number };
const waterTileCache = new WeakMap<PlayerView, WaterTile[]>();
function waterTilesOf(view: PlayerView): WaterTile[] {
  let list = waterTileCache.get(view);
  if (list) return list;
  list = [];
  for (let i = 0; i < view.tiles.length; i++) {
    const tile = view.tiles[i];
    if (!tile.visible || !tile.terrain || !WATER.has(tile.terrain)) continue;
    list.push({ index: i, x: centerX(i, view.width), y: centerY(i, view.width) });
  }
  waterTileCache.set(view, list);
  return list;
}

export interface IdleView { toScreen(p: Pt): Pt; hexPx: number; far: boolean; w: number; h: number; dpr: number }

/** How far through its glint a water tile is at `t` (0 to 1), or null when it isn't glinting. */
function glintAt(i: number, t: number): number | null {
  const phase = rnd(i, 7) * GLINT_PERIOD;
  const dt = (t + phase) % GLINT_PERIOD;
  // About one tile in seven glints in any one cycle.
  if (dt > GLINT_MS || rnd(i, Math.floor((t + phase) / GLINT_PERIOD)) > 0.15) return null;
  return dt / GLINT_MS;
}

export interface Box { x: number; y: number; w: number; h: number }

/**
 * Where idle life paints at `t` (CSS px): each glinting water tile. An idle tick
 * repaints only these boxes and the last tick's (MapCanvas), instead of the whole map.
 */
export function idleBoxes(view: PlayerView, t: number, v: IdleView): Box[] {
  if (v.far) return [];
  const R = v.hexPx;
  const out: Box[] = [];
  for (const wt of waterTilesOf(view)) {
    const c = v.toScreen(wt);
    if (c.x < -R || c.x > v.w + R || c.y < -R || c.y > v.h + R || glintAt(wt.index, t) === null) continue;
    // The strokes sit within 0.45 R of the centre across and 0.35 R down, plus up to 0.28 R of stroke and its width.
    out.push({ x: c.x - R * 0.85, y: c.y - R * 0.5, w: R * 1.7, h: R * 1.0 });
  }
  return out;
}

/** Light on the water: a few short vellum strokes that brighten and fade on a handful of tiles at a time. */
/** Returns how many water tiles in view could glint (0: nothing for idle life to animate here). */
export function drawWaterGlints(ctx: CanvasRenderingContext2D, view: PlayerView, t: number, v: IdleView): number {
  if (v.far) return 0;
  let candidates = 0;
  const R = v.hexPx;
  ctx.save();
  ctx.setTransform(v.dpr, 0, 0, v.dpr, 0, 0);
  ctx.strokeStyle = '#fbf6ea';
  ctx.lineCap = 'round';
  ctx.lineWidth = Math.max(0.8, R * 0.045);
  for (const wt of waterTilesOf(view)) {
    const cc = v.toScreen(wt);
    if (cc.x < -R || cc.x > v.w + R || cc.y < -R || cc.y > v.h + R) continue;
    candidates++;
    const k = glintAt(wt.index, t);
    if (k === null) continue;
    const i = wt.index;
    const c = cc;
    ctx.globalAlpha = Math.sin(Math.PI * k) * 0.55;
    const x = c.x + (rnd(i, 11) - 0.5) * R * 0.9, y = c.y + (rnd(i, 13) - 0.5) * R * 0.7;
    const len = R * (0.16 + 0.12 * rnd(i, 17));
    ctx.beginPath();
    ctx.moveTo(x - len, y); ctx.quadraticCurveTo(x, y - len * 0.22, x + len, y);
    ctx.moveTo(x - len * 0.4, y + R * 0.09); ctx.lineTo(x + len * 0.5, y + R * 0.09);
    ctx.stroke();
  }
  ctx.restore();
  return candidates;
}
