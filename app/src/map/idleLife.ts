// On the tabletop, the shared idle clock also runs while a visible figure breathes.
// MapCanvas ticks more slowly when only figures move.

// 2D water glints
// Idle life: a held frame of the map is never dead (trailer research, 2026-10-24: "something moves in every frame").
// In 2D, light glints on the water and visible rivers now and then. In 3D, water moves in its own shader (ground.wgsl)
// without 2D glint strokes, sharing the same IDLE_FPS clock through `hasIdleWater`.
// No ambient town smoke: smoke over a city always means it is damaged (smoulder.ts). The map loop redraws for idle
// life at IDLE_FPS, not every frame, only while visible water or rivers are in view, and the Map animations toggle and
// reduced motion turn it off (MapCanvas).
import type { PlayerView } from '../types';
import { hexToPixel, pixelToHex, tileIndex } from '../hex';
import { rnd, type Pt } from './combatFx';
import { HEX_SIZE, centerX, centerY, isFar } from './grid';
import { buildRiverNetwork, type RiverCurve } from './riverArt';

/** How often the map redraws for idle life alone. */
export const IDLE_FPS = 8;
const GLINT_PERIOD = 5200;
const GLINT_MS = 700;
const RIVER_GLINT_PERIOD = 5600;
const RIVER_GLINT_MS = 820;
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

type RiverSegment = { id: number; curve: RiverCurve; mx: number; my: number };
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
      list.push({ id: i, curve, mx, my });
    }
  }
  riverSegCache.set(view, list);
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

/** How far through its downstream glint a river curve is at `t` (0 to 1), or null when quiet. */
function riverGlintAt(id: number, t: number): number | null {
  const phase = rnd(id + 4096, 19) * RIVER_GLINT_PERIOD;
  const dt = (t + phase) % RIVER_GLINT_PERIOD;
  if (dt > RIVER_GLINT_MS || rnd(id + 4096, Math.floor((t + phase) / RIVER_GLINT_PERIOD)) > 0.14) return null;
  return dt / RIVER_GLINT_MS;
}

/** Evaluate a point on a quadratic Bézier curve at parameter `u` in [0, 1]. */
function quadAt(c: RiverCurve, u: number): Pt {
  const m = 1 - u;
  return {
    x: m * m * c.p0.x + 2 * m * u * c.pc.x + u * u * c.p1.x,
    y: m * m * c.p0.y + 2 * m * u * c.pc.y + u * u * c.p1.y,
  };
}

/** Full period of the gentle vertical water swell on embarked units, in ms. */
export const EMBARKED_SWELL_MS = 3600;

/**
 * Subtle vertical bob (CSS px) for an embarked unit floating on Coast water.
 * Zero when motion is off or zoomed out to the far tier.
 */
export function embarkedSwellOffset(unitId: number, t: number, hexPx: number, still: boolean): number {
  if (still || hexPx <= 0 || isFar(hexPx)) return 0;
  const phase = (unitId * 577) % EMBARKED_SWELL_MS;
  const angle = (((t + phase) % EMBARKED_SWELL_MS + EMBARKED_SWELL_MS) % EMBARKED_SWELL_MS) / EMBARKED_SWELL_MS * Math.PI * 2;
  return Math.sin(angle) * Math.min(1.1, hexPx * 0.022);
}

const embarkedCache = new WeakMap<PlayerView, Pt[]>();
function embarkedPositionsOf(view: PlayerView): Pt[] {
  let list = embarkedCache.get(view);
  if (list) return list;
  list = [];
  for (const u of view.units ?? []) {
    const ti = tileIndex(u.pos, view.width, view.height);
    if (ti < 0) continue;
    const tile = view.tiles[ti];
    if (!tile?.visible || tile.terrain !== 'Coast') continue;
    list.push(hexToPixel(u.pos, HEX_SIZE));
  }
  embarkedCache.set(view, list);
  return list;
}

export interface Box { x: number; y: number; w: number; h: number }

/**
 * Where idle life paints at `t` (CSS px): each glinting water tile, river segment, and embarked unit. An idle tick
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
  for (const seg of riverSegmentsOf(view)) {
    const c = v.toScreen({ x: seg.mx, y: seg.my });
    if (c.x < -R || c.x > v.w + R || c.y < -R || c.y > v.h + R || riverGlintAt(seg.id, t) === null) continue;
    out.push({ x: c.x - R * 0.75, y: c.y - R * 0.75, w: R * 1.5, h: R * 1.5 });
  }
  for (const ep of embarkedPositionsOf(view)) {
    const c = v.toScreen(ep);
    if (c.x < -R || c.x > v.w + R || c.y < -R || c.y > v.h + R) continue;
    out.push({ x: c.x - R * 1.05, y: c.y - R * 1.2, w: R * 2.1, h: R * 2.4 });
  }
  return out;
}

/** Whether any visible water tile or river segment is in view to drive idle water motion (without drawing 2D glints). */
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
/** Returns how many water tiles or river segments in view could glint (0: nothing for idle life to animate here). */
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
  ctx.lineWidth = Math.max(0.7, R * 0.032);
  for (const seg of riverSegmentsOf(view)) {
    const mid = v.toScreen({ x: seg.mx, y: seg.my });
    if (mid.x < -R || mid.x > v.w + R || mid.y < -R || mid.y > v.h + R) continue;
    candidates++;
    const k = riverGlintAt(seg.id, t);
    if (k === null) continue;
    // A faint vellum current stroke drifting slightly along the river Bézier curve.
    const u0 = 0.18 + 0.38 * k;
    const u1 = Math.min(0.92, u0 + 0.24);
    const a = v.toScreen(quadAt(seg.curve, u0));
    const m = v.toScreen(quadAt(seg.curve, (u0 + u1) / 2));
    const b = v.toScreen(quadAt(seg.curve, u1));
    ctx.globalAlpha = Math.sin(Math.PI * k) * 0.44;
    ctx.beginPath();
    ctx.moveTo(a.x, a.y);
    ctx.quadraticCurveTo(m.x, m.y, b.x, b.y);
    ctx.stroke();
  }
  for (const ep of embarkedPositionsOf(view)) {
    const c = v.toScreen(ep);
    if (c.x < -R || c.x > v.w + R || c.y < -R || c.y > v.h + R) continue;
    candidates++;
  }
  ctx.restore();
  return candidates;
}
