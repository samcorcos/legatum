// Natural, tapered Atlas-style river rendering along hex edges.
//
// Core `TileView::river` uses bit `d` (0..5 = E, NE, NW, W, SW, SE from `hex.ts`), which maps to
// `grid.ts` edge `e = (6 - d) % 6` (CORNERS[e] -> CORNERS[(e + 1) % 6]). Rivers are traced into
// a vertex-and-edge network once per map update, assigned upstream discharge from headwaters to
// coastal mouths for smooth width tapering, and painted into `TerrainCache` chunks in world space.
import type { PlayerView, TileView } from '../types';
import type { MapStyle } from './style';
import { CORNERS, HEX_SIZE, K, centerX, centerY, neighborIndex } from './grid';
import type { Ctx2D } from './noise';

interface Pt {
  x: number;
  y: number;
}

interface RiverVertex {
  id: number;
  x: number;
  y: number;
  /** Slightly perturbed world coordinate for natural meandering (zero offset at coastal mouths). */
  wx: number;
  wy: number;
  /** True when at least one touching tile is Coast or Ocean. */
  isMouth: boolean;
  /** Unit vector pointing toward adjacent coastal water (for estuary flare), if `isMouth`. */
  waterDir: Pt | null;
  edges: number[];
  distFromMouth: number;
  discharge: number;
}

interface RiverEdge {
  id: number;
  v0: number;
  v1: number;
  /** Edge midpoint with subtle organic offset. */
  mx: number;
  my: number;
  /** Width at v0, midpoint, and v1 (world px). */
  w0: number;
  wm: number;
  w1: number;
  biome: RiverBiome;
}

export type RiverBiome = 'temperate' | 'arid' | 'alpine';

export interface RiverCurve {
  /** Quadratic Bézier control points (world px). */
  p0: Pt;
  pc: Pt;
  p1: Pt;
  /** Width at p0 and p1 (world px). */
  w0: number;
  w1: number;
  /** True for the final estuary tongue extending into Coast water. */
  estuary: boolean;
  /** Local biome tone for natural regional water variation (arid Nile-green, alpine glacial-slate, temperate river-teal). */
  biome: RiverBiome;
  /** Bounding box for fast chunk culling. */
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export interface RiverNetwork {
  curves: RiverCurve[];
}

export const RIVER_WARP_PAD = 12 * K;

function curveSig(c: RiverCurve): string {
  const q = (v: number) => Math.round(v * 10);
  return `${q(c.p0.x)},${q(c.p0.y)},${q(c.pc.x)},${q(c.pc.y)},${q(c.p1.x)},${q(c.p1.y)},${q(c.w0)},${q(c.w1)},${c.biome},${c.estuary ? 1 : 0}`;
}

/**
 * Return padded world bounding rects for every river curve whose presence, geometry, width, or
 * biome changed between `prev` and `next`. Used by `TerrainLayer` to invalidate upstream cached
 * chunks when revealing downstream terrain (e.g. a river mouth) changes discharge widths.
 */
export function changedRiverRects(
  prev: RiverNetwork | null,
  next: RiverNetwork | null,
): [number, number, number, number][] {
  const prevMap = new Map<string, RiverCurve>();
  if (prev) for (const c of prev.curves) prevMap.set(curveSig(c), c);
  const nextMap = new Map<string, RiverCurve>();
  if (next) for (const c of next.curves) nextMap.set(curveSig(c), c);
  const out: [number, number, number, number][] = [];
  for (const [sig, c] of prevMap) {
    if (!nextMap.has(sig)) {
      out.push([c.minX - RIVER_WARP_PAD, c.minY - RIVER_WARP_PAD, c.maxX + RIVER_WARP_PAD, c.maxY + RIVER_WARP_PAD]);
    }
  }
  for (const [sig, c] of nextMap) {
    if (!prevMap.has(sig)) {
      out.push([c.minX - RIVER_WARP_PAD, c.minY - RIVER_WARP_PAD, c.maxX + RIVER_WARP_PAD, c.maxY + RIVER_WARP_PAD]);
    }
  }
  return out;
}

const isWater = (t: TileView | undefined) => t?.terrain === 'Ocean' || t?.terrain === 'Coast';

/** Deterministic hash in [-1, 1] from integer coordinates. */
function hash2(ix: number, iy: number, salt: number): number {
  let h = (ix * 374761393 + iy * 668265263 + salt * 1442695041) | 0;
  h = ((h ^ (h >>> 13)) * 1274126177) | 0;
  return (((h ^ (h >>> 16)) >>> 0) / 0xffffffff) * 2 - 1;
}

/** Smooth river width (world px) from upstream discharge count. */
function widthFromDischarge(discharge: number, isHeadwater: boolean): number {
  if (isHeadwater) return 0.7 * K;
  return Math.min(4.8 * K, (1.45 + Math.sqrt(Math.max(0, discharge)) * 0.95) * K);
}

/**
 * Continuous 2D world-space meander displacement field.
 * Applied identically to vertices and curve samples so rivers NEVER pinch at hex corners,
 * NEVER form straight segments, and join seamlessly across every junction.
 */
function meanderWarp(x: number, y: number, scale = 1): Pt {
  // Multi-octave incommensurate waves give bold, non-repeating Mississippi/Nile S-bends.
  const dx =
    Math.sin(y * 0.068 + x * 0.029) * 5.4 +
    Math.cos(y * 0.145 - x * 0.092) * 2.6 +
    Math.sin(y * 0.29 + x * 0.23) * 0.95;
  const dy =
    Math.cos(x * 0.064 - y * 0.031) * 5.4 +
    Math.sin(x * 0.138 + y * 0.097) * 2.6 +
    Math.cos(x * 0.27 - y * 0.24) * 0.95;
  return { x: dx * K * scale, y: dy * K * scale };
}

/**
 * Build the river curve network for all explored tiles in `view`.
 * Returns `null` when no explored tile carries a river edge.
 */
export function buildRiverNetwork(view: Pick<PlayerView, 'width' | 'height' | 'tiles'>): RiverNetwork | null {
  const { width: w, height: h, tiles } = view;
  const vertexByKey = new Map<string, number>();
  const vertices: RiverVertex[] = [];
  const edgeKeys = new Set<string>();
  const edges: RiverEdge[] = [];

  const getVertex = (x: number, y: number): number => {
    const qx = Math.round(x * 4);
    const qy = Math.round(y * 4);
    const key = `${qx},${qy}`;
    const existing = vertexByKey.get(key);
    if (existing !== undefined) return existing;
    const id = vertices.length;
    const ox = hash2(qx, qy, 11) * 4.2 * K;
    const oy = hash2(qx, qy, 29) * 4.2 * K;
    vertices.push({
      id,
      x,
      y,
      wx: x + ox,
      wy: y + oy,
      isMouth: false,
      waterDir: null,
      edges: [],
      distFromMouth: 1e9,
      discharge: 1,
    });
    vertexByKey.set(key, id);
    return id;
  };

  // Track water tiles touching each river vertex so coastal mouths flare cleanly into the sea.
  const mouthWaterVec = new Map<number, { dx: number; dy: number }>();

  for (let i = 0; i < tiles.length; i++) {
    const t = tiles[i];
    const mask = t.river ?? 0;
    if (!mask || !t.explored) continue;
    const cx = centerX(i, w);
    const cy = centerY(i, w);

    for (let d = 0; d < 6; d++) {
      if (!(mask & (1 << d))) continue;
      // Core direction d (0..5: E, NE, NW, W, SW, SE) -> grid edge e = (6 - d) % 6.
      const e = (6 - d) % 6;
      const c0 = CORNERS[e];
      const c1 = CORNERS[(e + 1) % 6];
      const v0 = getVertex(cx + c0[0] * HEX_SIZE, cy + c0[1] * HEX_SIZE);
      const v1 = getVertex(cx + c1[0] * HEX_SIZE, cy + c1[1] * HEX_SIZE);

      // Check the two tiles sharing corners c0 and c1 for adjacent water (coastal mouth detection).
      const checkMouthCorner = (vid: number, cornerIdx: number) => {
        const vx = vertices[vid].x;
        const vy = vertices[vid].y;
        // The 2 other tiles meeting corner `cornerIdx` of tile `i` lie across edges `cornerIdx` and `(cornerIdx + 5) % 6`.
        for (const adjEdge of [cornerIdx, (cornerIdx + 5) % 6]) {
          const nb = neighborIndex(i, adjEdge, w, h);
          if (nb >= 0 && isWater(tiles[nb])) {
            vertices[vid].isMouth = true;
            const ncx = centerX(nb, w);
            const ncy = centerY(nb, w);
            const acc = mouthWaterVec.get(vid) ?? { dx: 0, dy: 0 };
            acc.dx += ncx - vx;
            acc.dy += ncy - vy;
            mouthWaterVec.set(vid, acc);
          }
        }
      };
      checkMouthCorner(v0, e);
      checkMouthCorner(v1, (e + 1) % 6);

      const lo = Math.min(v0, v1);
      const hi = Math.max(v0, v1);
      const eKey = `${lo}:${hi}`;
      if (edgeKeys.has(eKey)) continue;
      edgeKeys.add(eKey);

      const a = vertices[v0];
      const b = vertices[v1];
      const midX = (a.x + b.x) / 2;
      const midY = (a.y + b.y) / 2;
      // Organic perpendicular meander at edge midpoint so edges read as natural winding bends.
      const ex = b.x - a.x;
      const ey = b.y - a.y;
      const len = Math.hypot(ex, ey) || 1;
      const perp = hash2(Math.round(midX * 2), Math.round(midY * 2), 47) * 5.2 * K;
      const mx = midX + (-ey / len) * perp;
      const my = midY + (ex / len) * perp;

      const across = neighborIndex(i, e, w, h);
      const t2 = across >= 0 ? tiles[across]?.terrain : null;
      const biome: RiverBiome =
        t.terrain === 'Tundra' || t2 === 'Tundra' || t.terrain === 'Mountains' || t2 === 'Mountains'
          ? 'alpine'
          : t.terrain === 'Desert' || t2 === 'Desert'
            ? 'arid'
            : 'temperate';
      const eid = edges.length;
      edges.push({ id: eid, v0, v1, mx, my, w0: 2 * K, wm: 2 * K, w1: 2 * K, biome });
      a.edges.push(eid);
      b.edges.push(eid);
    }
  }

  if (edges.length === 0) return null;

  // Anchor coastal mouth vertices on the coastline and normalize their water direction.
  for (const v of vertices) {
    if (v.isMouth) {
      v.wx = v.x;
      v.wy = v.y;
      const acc = mouthWaterVec.get(v.id);
      if (acc) {
        const len = Math.hypot(acc.dx, acc.dy) || 1;
        v.waterDir = { x: acc.dx / len, y: acc.dy / len };
      }
    }
  }

  // BFS from coastal mouths to compute downstream flow distance.
  const queue: number[] = [];
  for (const v of vertices) {
    if (v.isMouth) {
      v.distFromMouth = 0;
      queue.push(v.id);
    }
  }
  for (let qi = 0; qi < queue.length; qi++) {
    const vid = queue[qi];
    const v = vertices[vid];
    for (const eid of v.edges) {
      const e = edges[eid];
      const nb = e.v0 === vid ? e.v1 : e.v0;
      if (vertices[nb].distFromMouth > v.distFromMouth + 1) {
        vertices[nb].distFromMouth = v.distFromMouth + 1;
        queue.push(nb);
      }
    }
  }

  // Accumulate upstream discharge from headwaters down toward mouths.
  const order = vertices.map((v) => v.id).sort((a, b) => vertices[b].distFromMouth - vertices[a].distFromMouth);
  for (const vid of order) {
    const v = vertices[vid];
    if (v.isMouth) continue;
    let bestDown = -1;
    let bestDist = v.distFromMouth;
    for (const eid of v.edges) {
      const e = edges[eid];
      const nb = e.v0 === vid ? e.v1 : e.v0;
      if (vertices[nb].distFromMouth < bestDist) {
        bestDist = vertices[nb].distFromMouth;
        bestDown = nb;
      }
    }
    if (bestDown >= 0) {
      vertices[bestDown].discharge += v.discharge;
    }
  }

  // Gentle 1-pass corner softening (22%) to round sharp 120° hex corners without straightening
  // the river into a ruler; the continuous meander field below supplies bold organic S-bends.
  const nextPos = vertices.map((v) => ({ x: v.wx, y: v.wy }));
  for (const v of vertices) {
    if (v.isMouth || v.edges.length !== 2) continue;
    const e0 = edges[v.edges[0]];
    const e1 = edges[v.edges[1]];
    const nb0 = vertices[e0.v0 === v.id ? e0.v1 : e0.v0];
    const nb1 = vertices[e1.v0 === v.id ? e1.v1 : e1.v0];
    const avgX = (nb0.wx + nb1.wx) * 0.5;
    const avgY = (nb0.wy + nb1.wy) * 0.5;
    nextPos[v.id] = { x: v.wx * 0.78 + avgX * 0.22, y: v.wy * 0.78 + avgY * 0.22 };
  }
  for (let i = 0; i < vertices.length; i++) {
    vertices[i].wx = nextPos[i].x;
    vertices[i].wy = nextPos[i].y;
  }

  // Recompute edge midpoints from softened vertices with strong asymmetric bend offsets.
  for (const e of edges) {
    const a = vertices[e.v0];
    const b = vertices[e.v1];
    const midX = (a.wx + b.wx) * 0.5;
    const midY = (a.wy + b.wy) * 0.5;
    const ex = b.wx - a.wx;
    const ey = b.wy - a.wy;
    const len = Math.hypot(ex, ey) || 1;
    const perp = hash2(Math.round(midX * 2), Math.round(midY * 2), 47) * 5.8 * K;
    e.mx = midX + (-ey / len) * perp;
    e.my = midY + (ex / len) * perp;
  }

  // Assign smooth widths to every edge based on its endpoint discharges.
  for (const e of edges) {
    const a = vertices[e.v0];
    const b = vertices[e.v1];
    e.w0 = widthFromDischarge(a.discharge, a.edges.length === 1 && !a.isMouth);
    e.w1 = widthFromDischarge(b.discharge, b.edges.length === 1 && !b.isMouth);
    e.wm = (e.w0 + e.w1) * 0.5;
  }

  // Build quadratic Bézier curves through every vertex for seamless, organic joins.
  const curves: RiverCurve[] = [];
  const pushCurve = (p0: Pt, pc: Pt, p1: Pt, w0: number, w1: number, biome: RiverBiome, estuary = false) => {
    const pad = Math.max(w0, w1) * 2.5 + 4 * K;
    curves.push({
      p0,
      pc,
      p1,
      w0,
      w1,
      estuary,
      biome,
      minX: Math.min(p0.x, pc.x, p1.x) - pad,
      minY: Math.min(p0.y, pc.y, p1.y) - pad,
      maxX: Math.max(p0.x, pc.x, p1.x) + pad,
      maxY: Math.max(p0.y, pc.y, p1.y) + pad,
    });
  };

  for (const v of vertices) {
    if (v.edges.length === 2) {
      const e0 = edges[v.edges[0]];
      const e1 = edges[v.edges[1]];
      pushCurve(
        { x: e0.mx, y: e0.my },
        { x: v.wx, y: v.wy },
        { x: e1.mx, y: e1.my },
        e0.wm,
        e1.wm,
        e0.biome,
      );
    } else if (v.edges.length === 1) {
      const e = edges[v.edges[0]];
      const vw = e.v0 === v.id ? e.w0 : e.w1;
      if (v.isMouth && v.waterDir) {
        // Extend a gentle estuary tongue into the coastal shallows.
        const mouthTip: Pt = {
          x: v.wx + v.waterDir.x * HEX_SIZE * 0.34,
          y: v.wy + v.waterDir.y * HEX_SIZE * 0.34,
        };
        pushCurve(
          { x: e.mx, y: e.my },
          { x: v.wx, y: v.wy },
          mouthTip,
          e.wm,
          vw * 1.18,
          e.biome,
          true,
        );
      } else {
        // Headwater tip: taper gently to a fine stream source.
        const mid: Pt = { x: (e.mx + v.wx) * 0.5, y: (e.my + v.wy) * 0.5 };
        pushCurve({ x: v.wx, y: v.wy }, mid, { x: e.mx, y: e.my }, vw, e.wm, e.biome);
      }
    } else if (v.edges.length >= 3) {
      // Confluence: each branch curves smoothly into the vertex.
      const vw = widthFromDischarge(v.discharge, false);
      for (const eid of v.edges) {
        const e = edges[eid];
        const mid: Pt = { x: (e.mx + v.wx) * 0.5, y: (e.my + v.wy) * 0.5 };
        pushCurve({ x: e.mx, y: e.my }, mid, { x: v.wx, y: v.wy }, e.wm, vw, e.biome);
      }
      if (v.isMouth && v.waterDir) {
        const mouthTip: Pt = {
          x: v.wx + v.waterDir.x * HEX_SIZE * 0.34,
          y: v.wy + v.waterDir.y * HEX_SIZE * 0.34,
        };
        const mid: Pt = { x: (v.wx + mouthTip.x) * 0.5, y: (v.wy + mouthTip.y) * 0.5 };
        pushCurve({ x: v.wx, y: v.wy }, mid, mouthTip, vw, vw * 1.18, edges[v.edges[0]].biome, true);
      }
    }
  }

  return { curves };
}

/** Evaluate a point on quadratic Bézier (p0, pc, p1) at parameter t in [0, 1]. */
function quadAt(p0: Pt, pc: Pt, p1: Pt, t: number): Pt {
  const u = 1 - t;
  return {
    x: u * u * p0.x + 2 * u * t * pc.x + t * t * p1.x,
    y: u * u * p0.y + 2 * u * t * pc.y + t * t * p1.y,
  };
}

/** Apply continuous world-space meander warp to a curve sample (tapers smoothly at estuary tip). */
function organicPoint(p0: Pt, pc: Pt, p1: Pt, t: number, warpScale: number, taperEnd = false): Pt {
  const base = quadAt(p0, pc, p1, t);
  if (warpScale <= 0) return base;
  const s = taperEnd ? warpScale * (1 - t) : warpScale;
  const w = meanderWarp(base.x, base.y, s);
  return { x: base.x + w.x, y: base.y + w.y };
}

/** Organic width modulation (pools, narrows, and braided swells along the channel). */
function widthMod(p: Pt): number {
  const n = Math.sin(p.x * 0.095 - p.y * 0.082) * 0.22 + Math.cos(p.x * 0.19 + p.y * 0.16) * 0.12;
  return 1 + n;
}

/** A curve's water as drawn below: its winding centre line and half its width, for the 3D map's ground. */
export function riverCourse(c: RiverCurve): (Pt & { half: number })[] {
  const steps = c.estuary ? 8 : 12;
  const [a, b] = c.estuary ? [1.05, 1.75] : [1, 1];
  const w0 = Math.max(0.95 * K, c.w0) * a, w1 = Math.max(0.95 * K, c.w1) * b;
  return Array.from({ length: steps + 1 }, (_, s) => {
    const t = s / steps;
    const p = organicPoint(c.p0, c.pc, c.p1, t, 1, c.estuary);
    return { ...p, half: ((w0 + (w1 - w0) * t) * widthMod(p)) / 2 };
  });
}

/** Draw a smoothly tapered, organically meandering quadratic Bézier. */
function strokeTapered(
  ctx: Ctx2D,
  p0: Pt,
  pc: Pt,
  p1: Pt,
  w0: number,
  w1: number,
  dx = 0,
  dy = 0,
  steps = 12,
  warpScale = 1,
  taperEnd = false,
) {
  let prev = organicPoint(p0, pc, p1, 0, warpScale, taperEnd);
  for (let s = 1; s <= steps; s++) {
    const t = s / steps;
    const next = organicPoint(p0, pc, p1, t, warpScale, taperEnd);
    const tm = (s - 0.5) / steps;
    const mid: Pt = { x: (prev.x + next.x) * 0.5, y: (prev.y + next.y) * 0.5 };
    ctx.lineWidth = Math.max(0.4, (w0 + (w1 - w0) * tm) * widthMod(mid));
    ctx.beginPath();
    ctx.moveTo(prev.x + dx, prev.y + dy);
    ctx.lineTo(next.x + dx, next.y + dy);
    ctx.stroke();
    prev = next;
  }
}

/**
 * Paint all rivers overlapping world rect `[x0, y0, x1, y1]` in aerial cartographic watercolor:
 * 1. Lush fertile riparian valley / floodplain (Nile/Mississippi valley green along the bends)
 * 2. Pale silty point-bar / riverbank margin
 * 3. Recessed NW-lit earthen bank shadow
 * 4. Deep earthy river-slate / dark olive-teal water body (realistic aerial river tone, not sky-blue)
 * 5. Deeper central thalweg channel for natural depth variation
 */
export function drawRivers(
  ctx: Ctx2D,
  network: RiverNetwork | null,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  _style: MapStyle,
  px: number,
) {
  if (!network || network.curves.length === 0) return;

  // Pad visibility query by max meander warp so curves near chunk borders never clip.
  const warpPad = 12 * K;
  const visible: RiverCurve[] = [];
  for (const c of network.curves) {
    if (c.maxX + warpPad < x0 || c.minX - warpPad > x1 || c.maxY + warpPad < y0 || c.minY - warpPad > y1) continue;
    visible.push(c);
  }
  if (visible.length === 0) return;

  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  const minW = Math.max(0.95 * K, 1.05 * px);
  const wAt = (w: number) => Math.max(minW, w);

  // 1. Lush fertile riparian valley / floodplain wash (visually conveys +1 Food river fertility).
  ctx.strokeStyle = 'rgba(88, 110, 64, 0.24)';
  for (const c of visible) {
    if (c.estuary) continue;
    strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) * 2.8, wAt(c.w1) * 2.8, 0, 0, 12, 0.92);
  }

  // 2. Subtle sandy/silty inner riverbank margin (alluvial banks like the Mississippi).
  ctx.strokeStyle = 'rgba(174, 166, 134, 0.28)';
  for (const c of visible) {
    if (c.estuary) continue;
    strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) * 1.65, wAt(c.w1) * 1.65, -0.45 * K, -0.35 * K, 12, 1);
  }

  // 3. Recessed NW-lit earthen bank shadow (carves the riverbed into the terrain).
  ctx.strokeStyle = 'rgba(54, 62, 52, 0.34)';
  const shOff = 0.55 * K;
  for (const c of visible) {
    if (c.estuary) continue;
    strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) * 1.28, wAt(c.w1) * 1.28, shOff, shOff, 12, 1);
  }

  // 4. Biome-varied earthy river water body (arid Nile-green, alpine glacial-slate, temperate river-teal).
  const bodyColor: Record<RiverBiome, string> = {
    temperate: 'rgba(92, 122, 118, 0.92)',
    arid: 'rgba(78, 112, 98, 0.92)',
    alpine: 'rgba(104, 134, 142, 0.92)',
  };
  for (const c of visible) {
    if (c.estuary) {
      // Blend earthy river water smoothly into the paler coastal shallows at the mouth.
      ctx.strokeStyle = 'rgba(136, 164, 166, 0.92)';
      strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) * 1.05, wAt(c.w1) * 1.75, 0, 0, 8, 1, true);
    } else {
      ctx.strokeStyle = bodyColor[c.biome];
      strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0), wAt(c.w1), 0, 0, 12, 1);
    }
  }

  // 5. Deeper central thalweg channel (biome-matched depth gradient).
  const coreColor: Record<RiverBiome, string> = {
    temperate: 'rgba(60, 88, 86, 0.58)',
    arid: 'rgba(48, 80, 68, 0.60)',
    alpine: 'rgba(70, 100, 110, 0.56)',
  };
  for (const c of visible) {
    if (c.estuary) continue;
    ctx.strokeStyle = coreColor[c.biome];
    strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) * 0.54, wAt(c.w1) * 0.54, 0, 0, 12, 1.04);
  }

  ctx.restore();
}
