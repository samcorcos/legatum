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
}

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
  /** Bounding box for fast chunk culling. */
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
}

export interface RiverNetwork {
  curves: RiverCurve[];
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
  if (isHeadwater) return 0.9 * K;
  return Math.min(5.8 * K, (1.75 + Math.sqrt(Math.max(0, discharge)) * 1.15) * K);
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
    const ox = hash2(qx, qy, 11) * 1.9 * K;
    const oy = hash2(qx, qy, 29) * 1.9 * K;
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
      // Subtle perpendicular meander at edge midpoint so edges read as natural river bends.
      const ex = b.x - a.x;
      const ey = b.y - a.y;
      const len = Math.hypot(ex, ey) || 1;
      const perp = hash2(Math.round(midX * 2), Math.round(midY * 2), 47) * 2.1 * K;
      const mx = midX + (-ey / len) * perp;
      const my = midY + (ex / len) * perp;

      const eid = edges.length;
      edges.push({ id: eid, v0, v1, mx, my, w0: 2 * K, wm: 2 * K, w1: 2 * K });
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
  const pushCurve = (p0: Pt, pc: Pt, p1: Pt, w0: number, w1: number, estuary = false) => {
    const pad = Math.max(w0, w1) * 2.5 + 4 * K;
    curves.push({
      p0,
      pc,
      p1,
      w0,
      w1,
      estuary,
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
          true,
        );
      } else {
        // Headwater tip: taper gently to a fine stream source.
        const mid: Pt = { x: (e.mx + v.wx) * 0.5, y: (e.my + v.wy) * 0.5 };
        pushCurve({ x: v.wx, y: v.wy }, mid, { x: e.mx, y: e.my }, vw, e.wm);
      }
    } else if (v.edges.length >= 3) {
      // Confluence: each branch curves smoothly into the vertex.
      const vw = widthFromDischarge(v.discharge, false);
      for (const eid of v.edges) {
        const e = edges[eid];
        const mid: Pt = { x: (e.mx + v.wx) * 0.5, y: (e.my + v.wy) * 0.5 };
        pushCurve({ x: e.mx, y: e.my }, mid, { x: v.wx, y: v.wy }, e.wm, vw);
      }
      if (v.isMouth && v.waterDir) {
        const mouthTip: Pt = {
          x: v.wx + v.waterDir.x * HEX_SIZE * 0.34,
          y: v.wy + v.waterDir.y * HEX_SIZE * 0.34,
        };
        const mid: Pt = { x: (v.wx + mouthTip.x) * 0.5, y: (v.wy + mouthTip.y) * 0.5 };
        pushCurve({ x: v.wx, y: v.wy }, mid, mouthTip, vw, vw * 1.18, true);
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

/** Draw a smoothly tapered quadratic Bézier by subdividing into overlapping rounded segments. */
function strokeTapered(
  ctx: Ctx2D,
  p0: Pt,
  pc: Pt,
  p1: Pt,
  w0: number,
  w1: number,
  dx = 0,
  dy = 0,
  steps = 5,
) {
  let prev = p0;
  for (let s = 1; s <= steps; s++) {
    const t = s / steps;
    const next = quadAt(p0, pc, p1, t);
    const tm = (s - 0.5) / steps;
    ctx.lineWidth = w0 + (w1 - w0) * tm;
    ctx.beginPath();
    ctx.moveTo(prev.x + dx, prev.y + dy);
    ctx.lineTo(next.x + dx, next.y + dy);
    ctx.stroke();
    prev = next;
  }
}

/**
 * Paint all rivers overlapping world rect `[x0, y0, x1, y1]` in Atlas painterly style:
 * 1. Soft valley bank shading (integrates river into surrounding terrain)
 * 2. Engraved bank ink (matches Atlas coast ink `#3c4745`, keeps crossings legible over forests/hills)
 * 3. Deep river water body (harmonizes with Atlas Coast/Ocean palette)
 * 4. Sunlit NW current sheen
 */
export function drawRivers(
  ctx: Ctx2D,
  network: RiverNetwork | null,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  style: MapStyle,
  px: number,
) {
  if (!network || network.curves.length === 0) return;

  const visible: RiverCurve[] = [];
  for (const c of network.curves) {
    if (c.maxX < x0 || c.minX > x1 || c.maxY < y0 || c.minY > y1) continue;
    visible.push(c);
  }
  if (visible.length === 0) return;

  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';

  // Ensure rivers stay legible even when zoomed far out.
  const minW = Math.max(1.2 * K, 1.35 * px);
  const wAt = (w: number) => Math.max(minW, w);

  // 1. Soft valley bank tint (skip on estuary tongues so coast water stays clean).
  ctx.strokeStyle = 'rgba(72, 86, 56, 0.22)';
  for (const c of visible) {
    if (c.estuary) continue;
    strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) * 2.15, wAt(c.w1) * 2.15);
  }

  // 2. Engraved shoreline bank ink (matches style.coast).
  ctx.strokeStyle = style.coast;
  ctx.globalAlpha = 0.62;
  const bankExtra = Math.max(1.6 * K, 1.2 * px);
  for (const c of visible) {
    if (c.estuary) {
      // Fade bank ink smoothly into the coastal water along the first half of the estuary.
      const mid = quadAt(c.p0, c.pc, c.p1, 0.55);
      const ctrl = quadAt(c.p0, c.pc, c.p1, 0.28);
      strokeTapered(ctx, c.p0, ctrl, mid, wAt(c.w0) + bankExtra, wAt(c.w1) * 0.9 + bankExtra * 0.4, 0, 0, 3);
    } else {
      strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0) + bankExtra, wAt(c.w1) + bankExtra);
    }
  }

  // 3. Deep Atlas river water body.
  ctx.globalAlpha = 0.96;
  ctx.strokeStyle = '#6c9ca8';
  for (const c of visible) {
    if (c.estuary) {
      // Blend estuary water gently into Coast shallow color.
      ctx.strokeStyle = '#88b4be';
      strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0), wAt(c.w1));
      ctx.strokeStyle = '#6c9ca8';
    } else {
      strokeTapered(ctx, c.p0, c.pc, c.p1, wAt(c.w0), wAt(c.w1));
    }
  }

  // 4. Sunlit NW current highlight for depth and visual polish.
  ctx.globalAlpha = 0.46;
  ctx.strokeStyle = '#d8ecee';
  for (const c of visible) {
    const off0 = -wAt(c.w0) * 0.16;
    strokeTapered(ctx, c.p0, c.pc, c.p1, Math.max(0.55 * K, wAt(c.w0) * 0.3), Math.max(0.55 * K, wAt(c.w1) * 0.3), off0, off0);
  }

  ctx.restore();
}
