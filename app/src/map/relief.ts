// Shaded relief for Mountains and Hills: a procedural height field per connected highland, lit from the
// north-west like an atlas hillshade. Ranges join by construction (ridges run between neighbouring peaks), no
// two are alike (world-keyed noise), and the result is baked once into a small RGBA patch per highland that the
// terrain cache draws under its chunks. Pure: no canvas, so the coverage tests read the same pixels the map draws.
import type { Terrain } from '../types';
import { HEX_SIZE, centerX, centerY, nearestTile, neighborIndex } from './grid';
import { rnd } from './noise';

/** Pixels per world unit of a patch: fine enough for the closest zoom of a range to keep its ridges. */
export const RELIEF_SCALE = 2;
/** How far relief reaches past the outer hex centres (world units). */
const REACH = HEX_SIZE * 1.75;
const S = HEX_SIZE;
const RIDGE_PROFILE = 1.35;

export interface ReliefPatch {
  /** World position of pixel (0, 0). */
  x0: number;
  y0: number;
  /** Size in pixels. */
  w: number;
  h: number;
  scale: number;
  /** Unpremultiplied RGBA. */
  rgba: Uint8ClampedArray<ArrayBuffer>;
  /** Where the rock is (white, alpha = mountain coverage): the crisp rock detail is cut to it. */
  rock: Uint8ClampedArray<ArrayBuffer>;
  /** The tiles the patch is built from (its fog state and repaint area). */
  tiles: number[];
  /** Changes whenever anything the patch depends on changes. */
  sig: string;
}

export interface ReliefInput {
  w: number;
  h: number;
  /** Terrain of an explored tile, null when unexplored. */
  terrainAt: (i: number) => Terrain | null;
}

const isHigh = (t: Terrain | null): t is 'Mountains' | 'Hills' => t === 'Mountains' || t === 'Hills';
const isWater = (t: Terrain | null) => t === 'Ocean' || t === 'Coast';
const smooth = (e0: number, e1: number, x: number) => {
  const t = Math.min(1, Math.max(0, (x - e0) / (e1 - e0)));
  return t * t * (3 - 2 * t);
};

/**
 * Periodic noise tiles (built once, sampled bilinearly: a few multiplies a pixel). `fbm` sums smooth value-noise
 * octaves; `ridged` sums (1 - |2v - 1|)^2 per octave, which makes crests and gullies.
 */
const TILE = 256;
const tiles = new Map<string, Float32Array>();
function tile(cell: number, oct: number, seed: number, ridge: boolean): Float32Array {
  const key = `${cell}:${oct}:${seed}:${ridge}`;
  let t = tiles.get(key);
  if (t) return t;
  t = new Float32Array(TILE * TILE);
  let norm = 0;
  for (let o = 0, a = 1; o < oct; o++, a *= ridge ? 0.55 : 0.5) {
    const c = cell / 2 ** o;
    const lat = Math.round(TILE / c);
    for (let y = 0; y < TILE; y++) {
      const fy = (y / TILE) * lat, yi = Math.floor(fy);
      let v = fy - yi; v = v * v * (3 - 2 * v);
      for (let x = 0; x < TILE; x++) {
        const fx = (x / TILE) * lat, xi = Math.floor(fx);
        let u = fx - xi; u = u * u * (3 - 2 * u);
        const s = seed + o * 13;
        const A = rnd(xi % lat, yi % lat, s), B = rnd((xi + 1) % lat, yi % lat, s);
        const C = rnd(xi % lat, (yi + 1) % lat, s), D = rnd((xi + 1) % lat, (yi + 1) % lat, s);
        const n = A + (B - A) * u + (C - A) * v + (A - B - C + D) * u * v;
        t[y * TILE + x] += ridge ? a * (1 - Math.abs(2 * n - 1)) ** 2 : a * n;
      }
    }
    norm += a;
  }
  for (let i = 0; i < t.length; i++) t[i] /= norm;
  tiles.set(key, t);
  return t;
}
/** A sampler of a tile whose base lattice spacing is `cell` world units, at world points. */
function field(cell: number, oct: number, seed: number, ridge: boolean): (x: number, y: number) => number {
  const t = tile(cell, oct, seed, ridge);
  // The base octave spans TILE / round(TILE / cell) texels per lattice cell.
  const k = TILE / Math.round(TILE / cell) / cell;
  const M = TILE - 1;
  return (x, y) => {
    const fx = x * k, fy = y * k;
    const xi = Math.floor(fx), yi = Math.floor(fy);
    const u = fx - xi, v = fy - yi;
    const x0 = xi & M, y0 = yi & M, x1 = (x0 + 1) & M, y1 = (y0 + 1) & M;
    const a = t[y0 * TILE + x0], b = t[y0 * TILE + x1], c = t[y1 * TILE + x0], d = t[y1 * TILE + x1];
    return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
  };
}
let F: Record<'edge' | 'warpX' | 'warpY' | 'crest' | 'gullyX' | 'gullyY' | 'gully' | 'grain' | 'fine', (x: number, y: number) => number> | null = null;
const fields = () => F ??= {
  edge: field(22, 3, 12, false),
  warpX: field(45, 3, 51, false),
  warpY: field(45, 3, 52, false),
  crest: field(55, 3, 10, true),
  gullyX: field(20, 2, 61, false),
  gullyY: field(20, 2, 62, false),
  gully: field(18, 2, 70, true),
  grain: field(6, 2, 9, false),
  fine: field(3, 3, 77, false),
};

/** In-place separable box blur, three passes (close to a Gaussian of the given sigma, in pixels). */
function blur(f: Float32Array, w: number, h: number, sigma: number) {
  const r = Math.max(1, Math.round(sigma * 0.87));
  const tmp = new Float32Array(Math.max(w, h));
  for (let pass = 0; pass < 3; pass++) {
    for (let y = 0; y < h; y++) {
      let acc = 0;
      const o = y * w;
      for (let x = -r; x <= r; x++) acc += f[o + Math.min(w - 1, Math.max(0, x))];
      for (let x = 0; x < w; x++) {
        tmp[x] = acc / (2 * r + 1);
        acc += f[o + Math.min(w - 1, x + r + 1)] - f[o + Math.max(0, x - r)];
      }
      f.set(tmp.subarray(0, w), o);
    }
    for (let x = 0; x < w; x++) {
      let acc = 0;
      for (let y = -r; y <= r; y++) acc += f[Math.min(h - 1, Math.max(0, y)) * w + x];
      for (let y = 0; y < h; y++) {
        tmp[y] = acc / (2 * r + 1);
        acc += f[Math.min(h - 1, y + r + 1) * w + x] - f[Math.max(0, y - r) * w + x];
      }
      for (let y = 0; y < h; y++) f[y * w + x] = tmp[y];
    }
  }
}

/** Connected highlands (Mountains and Hills together, explored only). */
export function highlands(inp: ReliefInput): number[][] {
  const n = inp.w * inp.h;
  const seen = new Uint8Array(n);
  const out: number[][] = [];
  for (let i = 0; i < n; i++) {
    if (seen[i] || !isHigh(inp.terrainAt(i))) continue;
    const comp: number[] = [];
    const stack = [i];
    seen[i] = 1;
    while (stack.length) {
      const j = stack.pop()!;
      comp.push(j);
      for (let e = 0; e < 6; e++) {
        const k = neighborIndex(j, e, inp.w, inp.h);
        if (k >= 0 && !seen[k] && isHigh(inp.terrainAt(k))) { seen[k] = 1; stack.push(k); }
      }
    }
    out.push(comp.sort((a, b) => a - b));
  }
  return out;
}

/** Every highland's relief patch. */
export function buildRelief(inp: ReliefInput): ReliefPatch[] {
  return highlands(inp).map((tiles) => buildReliefPatch(inp, tiles, reliefSig(inp, tiles)));
}

/** A cheap signature of what a highland's patch depends on: its tiles, their terrain and the explored ring round it. */
export function reliefSig(inp: ReliefInput, tiles: number[]): string {
  const ring = new Set<number>();
  for (const i of tiles) for (let e = 0; e < 6; e++) { const j = neighborIndex(i, e, inp.w, inp.h); if (j >= 0) ring.add(j); }
  let s = '';
  for (const i of [...tiles, ...[...ring].sort((a, b) => a - b)]) s += `${i}:${inp.terrainAt(i) ?? '-'},`;
  return s;
}

/** One highland's patch at `k` pixels per world unit; `sig` is its reliefSig. */
export function buildReliefPatch(inp: ReliefInput, tiles: number[], sig: string, k = RELIEF_SCALE): ReliefPatch {
  const { w: W, h: H } = inp;
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const i of tiles) {
    const x = centerX(i, W), y = centerY(i, W);
    minX = Math.min(minX, x); maxX = Math.max(maxX, x); minY = Math.min(minY, y); maxY = Math.max(maxY, y);
  }
  const x0 = Math.floor(minX - REACH), y0 = Math.floor(minY - REACH);
  const pw = Math.ceil((maxX + REACH - x0) * k), ph = Math.ceil((maxY + REACH - y0) * k);
  const n = pw * ph;
  const N = fields();
  const wx = (px: number) => x0 + (px + 0.5) / k;
  const wy = (py: number) => y0 + (py + 0.5) / k;

  // Per pixel: the nearest tile, its terrain, and the irregular region masks.
  const near = new Int32Array(n);
  const regM = new Float32Array(n), regH = new Float32Array(n), keep = new Float32Array(n);
  // Only pixels whose nearest tile is a highland or touches one can carry relief.
  const reach = new Uint8Array(W * H);
  for (const i of tiles) { reach[i] = 1; for (let e = 0; e < 6; e++) { const j = neighborIndex(i, e, W, H); if (j >= 0) reach[j] = 1; } }
  const live = new Uint8Array(n);
  for (let py = 0, p = 0; py < ph; py++) {
    const y = wy(py);
    for (let px = 0; px < pw; px++, p++) {
      const x = wx(px);
      const i = nearestTile(x, y, W, H);
      if (!reach[i]) continue;
      near[p] = i;
      const t = inp.terrainAt(i);
      const dx = x - centerX(i, W), dy = y - centerY(i, W);
      const d = Math.sqrt(dx * dx + dy * dy);
      const edge = N.edge(x, y);
      if (t === 'Mountains' && d < S * (0.95 + 0.4 * edge)) regM[p] = 1;
      if (t === 'Hills' && d < S * (0.92 + 0.3 * edge)) regH[p] = 1;
      // Relief never reaches into water or the unknown.
      keep[p] = t === null || isWater(t) ? 0 : 1;
      live[p] = 1;
    }
  }
  blur(keep, pw, ph, 2 * k);

  // Mountains: a peak per tile and a ridge to each neighbouring peak, on a warped plane so ridges bend.
  const peaks = new Map<number, [number, number, number]>();
  for (const i of tiles) {
    if (inp.terrainAt(i) !== 'Mountains') continue;
    const c = i % W, r = (i - c) / W;
    // A lone peak stands in the middle of its hex at full height; a range's peaks wander and vary.
    const lone = ![0, 1, 2, 3, 4, 5].some((e) => { const j = neighborIndex(i, e, W, H); return j >= 0 && inp.terrainAt(j) === 'Mountains'; });
    const jit = lone ? 0.12 : 1;
    peaks.set(i, [centerX(i, W) + (rnd(c, r, 1) - 0.5) * S * 0.45 * jit, centerY(i, W) + (rnd(c, r, 2) - 0.5) * S * 0.35 * jit, lone ? 0.86 + 0.14 * rnd(c, r, 3) : 0.8 + 0.2 * rnd(c, r, 3)]);
  }
  const warpX = new Float32Array(n), warpY = new Float32Array(n);
  for (let py = 0, p = 0; py < ph; py++) for (let px = 0; px < pw; px++, p++) {
    if (!live[p]) continue;
    const x = wx(px), y = wy(py);
    warpX[p] = x + (N.warpX(x, y) - 0.5) * S * 0.6;
    warpY[p] = y + (N.warpY(x, y) - 0.5) * S * 0.6;
  }
  // Each pixel keeps the crest it is highest under: its height, how far down that crest's flank it is (0 at the
  // crest, 1 at the foot) and where along the crest it sits, so spurs can run down the flanks.
  const B = new Float32Array(n), D = new Float32Array(n), A = new Float32Array(n);
  const R = S * 1.3;
  const stamp = (bx0: number, by0: number, bx1: number, by1: number, f: (x: number, y: number) => number, rad: number, along: (x: number, y: number) => number, dist: (x: number, y: number) => number) => {
    const m = S * 0.5;
    const ax = Math.max(0, Math.floor((bx0 - m - x0) * k)), bx = Math.min(pw - 1, Math.ceil((bx1 + m - x0) * k));
    const ay = Math.max(0, Math.floor((by0 - m - y0) * k)), by = Math.min(ph - 1, Math.ceil((by1 + m - y0) * k));
    for (let py = ay; py <= by; py++) for (let px = ax; px <= bx; px++) {
      const p = py * pw + px;
      if (!live[p]) continue;
      const x = warpX[p], y = warpY[p];
      const v = f(x, y);
      if (v > B[p]) { B[p] = v; A[p] = along(x, y); D[p] = Math.min(1, dist(x, y) / rad); }
    }
  };
  // Crests join neighbouring peaks along a spanning tree (level links first, so ranges run long), never in a
  // closed triangle, whose inside would be one flat face.
  const crestLinks = new Map<number, number[]>();
  {
    const parent = new Map<number, number>();
    const find = (a: number): number => { while (parent.get(a) !== a) a = parent.get(a)!; return a; };
    for (const i of peaks.keys()) parent.set(i, i);
    const edges: [number, number, number][] = [];
    for (const i of peaks.keys()) for (let e = 0; e < 6; e++) {
      const j = neighborIndex(i, e, W, H);
      if (j > i && peaks.has(j)) edges.push([e === 0 || e === 3 ? 0 : 1 + rnd(i, j, 41), i, j]);
    }
    edges.sort((a, b) => a[0] - b[0]);
    for (const [, i, j] of edges) {
      const a = find(i), b = find(j);
      if (a === b) continue;
      parent.set(a, b);
      (crestLinks.get(i) ?? crestLinks.set(i, []).get(i)!).push(j);
    }
  }
  // Shoulders: two lower summits leaning off each peak, so no mountain is a lone cone.
  for (const [i, [px, py, h]] of peaks) {
    const c = i % W, r = (i - c) / W;
    for (let q = 0; q < 2; q++) {
      const ang = (rnd(c, r, 140 + q) + q * 0.5) * Math.PI * 2;
      const off = S * (0.3 + 0.2 * rnd(c, r, 150 + q));
      const sx = px + Math.cos(ang) * off, sy = py + Math.sin(ang) * off * 0.8;
      const sh = h * (0.55 + 0.2 * rnd(c, r, 160 + q)), Rs = R * 0.7;
      stamp(sx - Rs, sy - Rs, sx + Rs, sy + Rs, (x, y) => {
        const qq = ((x - sx) * (x - sx) + (y - sy) * (y - sy)) / (Rs * Rs);
        return qq >= 1 ? 0 : sh * (1 - Math.sqrt(qq)) ** RIDGE_PROFILE;
      }, Rs, (x, y) => Math.atan2(y - sy, x - sx) * Rs * 0.6 + 50 * q + 20, (x, y) => Math.sqrt((x - sx) * (x - sx) + (y - sy) * (y - sy)));
    }
  }
  for (const [i, [px, py, h]] of peaks) {
    const pd = (x: number, y: number) => Math.sqrt((x - px) * (x - px) + (y - py) * (y - py));
    stamp(px - R, py - R, px + R, py + R, (x, y) => {
      const q = ((x - px) * (x - px) + (y - py) * (y - py)) / (R * R);
      return q >= 1 ? 0 : h * (1 - Math.sqrt(q)) ** RIDGE_PROFILE;
    }, R, (x, y) => Math.atan2(y - py, x - px) * R * 0.6, pd);
    for (const j of crestLinks.get(i) ?? []) {
      const other = peaks.get(j)!;
      const [qx, qy, qh] = other;
      const vx = qx - px, vy = qy - py, L = vx * vx + vy * vy, len = Math.sqrt(L);
      const Rr = R * 0.95;
      const tAt = (x: number, y: number) => Math.min(1, Math.max(0, ((x - px) * vx + (y - py) * vy) / L));
      const sd = (x: number, y: number) => { const t = tAt(x, y); const ex = x - px - t * vx, ey = y - py - t * vy; return Math.sqrt(ex * ex + ey * ey); };
      stamp(Math.min(px, qx) - Rr, Math.min(py, qy) - Rr, Math.max(px, qx) + Rr, Math.max(py, qy) + Rr, (x, y) => {
        const t = tAt(x, y);
        const d = sd(x, y) / Rr;
        return d >= 1 ? 0 : (h * (1 - t) + qh * t) * (0.9 - 0.32 * Math.sin(t * Math.PI)) * (1 - d) ** RIDGE_PROFILE;
      }, Rr, (x, y) => tAt(x, y) * len + i * 7.3, sd);
    }
  }

  // Hills: organic anisotropic rolling ridges blended via smooth-max so multi-hex clusters form
  // flowing natural uplands with real valleys instead of flat plateaus or repeating egg-carton bumps.
  const domeH = Float32Array.from(regH);
  blur(domeH, pw, ph, 0.34 * S * k);
  const Bh = new Float32Array(n);
  for (const i of tiles) {
    if (inp.terrainAt(i) !== 'Hills') continue;
    const c = i % W, r = (i - c) / W;
    // Two primary elongated rolling ridges per hex (varying size, angle, and offset) that spill
    // slightly across hex edges so adjacent hills flow together naturally.
    const count = rnd(c, r, 9) > 0.35 ? 2 : 3;
    for (let q = 0; q < count; q++) {
      const ang = (q / count + rnd(c, r, 10) * 0.65) * Math.PI * 2;
      const rad = q === 0 ? S * (0.14 + 0.24 * rnd(c, r, 14)) : S * (0.42 + 0.22 * rnd(c, r, 15 + q));
      const hx = centerX(i, W) + Math.cos(ang) * rad + (rnd(c, r, 11 + q) - 0.5) * S * 0.28;
      const hy = centerY(i, W) + Math.sin(ang) * rad * 0.85 + (rnd(c, r, 21 + q) - 0.5) * S * 0.24;
      const amp = (q === 0 ? 0.86 : 0.64) + 0.26 * rnd(c, r, 30 + q);
      // Elongated ridge orientation (gentle ±35° around horizontal so hills roll across the landscape).
      const rot = (rnd(c, r, 40 + q) - 0.5) * 1.25;
      const ca = Math.cos(rot), sa = Math.sin(rot);
      const sx = S * (0.50 + 0.22 * rnd(c, r, 50 + q));
      const sy = S * (0.28 + 0.12 * rnd(c, r, 60 + q));
      const span = Math.max(sx, sy) * 2.5;
      const ax = Math.max(0, Math.floor((hx - span - x0) * k)), bx = Math.min(pw - 1, Math.ceil((hx + span - x0) * k));
      const ay = Math.max(0, Math.floor((hy - span - y0) * k)), by = Math.min(ph - 1, Math.ceil((hy + span - y0) * k));
      for (let py = ay; py <= by; py++) for (let px = ax; px <= bx; px++) {
        const x = wx(px), y = wy(py);
        // Gentle domain warp breaks up perfect mathematical ellipses into natural terrain contours.
        const rx0 = x - hx + (N.warpX(x * 0.9, y * 0.9) - 0.5) * S * 0.22;
        const ry0 = y - hy + (N.warpY(x * 0.9, y * 0.9) - 0.5) * S * 0.22;
        const dx = (rx0 * ca + ry0 * sa) / sx;
        const dy = (-rx0 * sa + ry0 * ca) / sy;
        const mnd = amp * Math.exp(-(dx * dx + dy * dy) * 1.25);
        const idx = py * pw + px;
        const prev = Bh[idx];
        Bh[idx] = Math.max(prev, mnd) + Math.min(prev, mnd) * 0.16;
      }
    }
  }

  // Heights and coverage.
  const Ht = new Float32Array(n), aM = new Float32Array(n), aH = new Float32Array(n), Hm = new Float32Array(n);
  blur(regM, pw, ph, 2.5 * k);
  for (let py = 0, p = 0; py < ph; py++) for (let px = 0; px < pw; px++, p++) {
    const b = B[p];
    if (b < 0.001 && domeH[p] < 0.01) continue;
    const x = wx(px), y = wy(py);
    const val = N.gully(x + (N.gullyX(x, y) - 0.5) * 30, y + (N.gullyY(x, y) - 0.5) * 30);
    // Spurs: ribs running down each flank, valleys between them deepening toward the foot.
    // Ridged noise stretched down the slope: irregular, branching spurs rather than evenly spaced ribs.
    const dd = D[p];
    const spur = N.gully(A[p] * 0.9 + 14 * N.warpX(x * 1.7, y * 1.7), dd * R * 0.3 + 40);
    const m = b * (1 - 0.42 * dd ** 0.8 * (1 - spur) ** 1.3) * (0.8 + 0.25 * val + 0.2 * N.crest(x, y)) + 0.015 * N.grain(x, y) * smooth(0.05, 0.2, b);
    // Let the rocky foothills feather onto adjoining terrain while leaving the grassy hills' centres clear.
    const hillInterior = smooth(0.16, 0.64, domeH[p]) * (1 - regM[p]);
    Hm[p] = m * (1 - 0.62 * hillInterior);
    aM[p] = smooth(0.03, 0.26, b) * keep[p] * (1 - 0.88 * hillInterior);
    const hb = Math.min(1.1, Bh[p]) * smooth(0.08, 0.46, domeH[p]);
    aH[p] = smooth(0.14, 0.52, domeH[p]) * keep[p] * (1 - aM[p]);
    // Elevated enough for clear 3D rolling relief, while staying well below Mountain peak height.
    Ht[p] = Hm[p] + hb * (0.38 + 0.055 * val + 0.018 * N.grain(x, y)) * (1 - aM[p]);
  }
  blur(Hm, pw, ph, 0.3 * k);

  // Light from the upper left, as on the city art: limestone crests and sepia faces above olive hills.
  const lx = -0.68, ly = 0.12, lz = 0.72, ln = Math.sqrt(lx * lx + ly * ly + lz * lz), flat = lz / ln;
  const g = S * 1.2 * k / 2;
  const rgba = new Uint8ClampedArray(n * 4);
  const rock = new Uint8ClampedArray(n * 4);
  for (let py = 0, p = 0; py < ph; py++) for (let px = 0; px < pw; px++, p++) {
    const am = aM[p], ah = aH[p];
    if (am < 0.004 && ah < 0.004) continue;
    const hx = (Ht[py * pw + Math.min(pw - 1, px + 1)] - Ht[py * pw + Math.max(0, px - 1)]) * g;
    const hy = (Ht[Math.min(ph - 1, py + 1) * pw + px] - Ht[Math.max(0, py - 1) * pw + px]) * g;
    const nl = Math.sqrt(hx * hx + hy * hy + 1);
    const lit = (-hx * lx - hy * ly + lz) / nl / ln - flat;
    const x = wx(px), y = wy(py);
    let r: number, gg: number, bb: number, a: number;
    if (am >= ah) {
      const fine = 0.95 + 0.1 * N.fine(x, y);
      // The feathered foot keeps only a little of the shading, so a shade side never bleeds a dark smudge onto the grass.
      const lift = (1 + (Math.min(1.36, (1 + 0.66 * Math.tanh(lit * 1.8)) * (1 + 0.14 * Hm[p])) - 1) * smooth(0.18, 0.78, am)) * fine;
      const warm = lit > 0;
      // Warm umber rock in the vellum's pigments: ochre lights, sepia shade (never a cold blue-grey).
      r = 155 * lift * (warm ? 1.05 : 0.94);
      gg = 141 * lift * (warm ? 1.03 : 0.95);
      bb = 117 * lift * (warm ? 1 : 0.97);
      // The rock brightens to broken scree near the crest, with pale snow in the upper, lit pockets.
      const snowLine = 0.64 + 0.18 * N.crest(x, y);
      const snow = smooth(snowLine, snowLine + 0.18, Hm[p]) * 0.86 * smooth(-0.2, 0.18, lit);
      r = r * (1 - snow) + 240 * snow; gg = gg * (1 - snow) + 236 * snow; bb = bb * (1 - snow) + 226 * snow;
      // A faint engraved hatch in the shade.
      const hatch = 0.5 + 0.5 * Math.sin((x * 0.6 + y * 0.8) * 1.3);
      const shade = 1 - 0.08 * hatch * smooth(0.02, 0.3, -lit);
      r *= shade; gg *= shade; bb *= shade;
      a = am;
    } else {
      // Grassy rolling hills: warm sunlit NW slopes and soft cool-olive SE leeward shadows.
      const f = Math.tanh(lit * 2.7);
      if (f >= 0) { r = 234; gg = 224; bb = 170; a = f * 0.68; }
      else { r = 98; gg = 96; bb = 58; a = -f * 0.58; }
      const tint = 0.30 * (1 - a);
      const opacity = tint + a;
      r = (r * a + 160 * tint) / opacity;
      gg = (gg * a + 153 * tint) / opacity;
      bb = (bb * a + 104 * tint) / opacity;
      a = opacity * ah;
    }
    const o = p * 4;
    rgba[o] = r; rgba[o + 1] = gg; rgba[o + 2] = bb; rgba[o + 3] = a * 255;
    rock[o] = rock[o + 1] = rock[o + 2] = 255; rock[o + 3] = am * 255;
  }
  return project(rgba, rock, Ht, pw, ph, k, x0, y0, tiles, sig);
}

/** World px a full-height peak rises on screen: the oblique view the towns are drawn in. */
const LIFT = S * 0.82;

/**
 * Stand the relief up in the towns' oblique view: each pixel rises by its height, nearer (lower) ground hides
 * what stands behind it, and the steep faces this exposes fill down to the ground in front. A ridge seen
 * against land well behind it gets a faint darker edge, so silhouettes read at a distance.
 */
function project(rgba: Uint8ClampedArray, rock: Uint8ClampedArray, Ht: Float32Array, pw: number, ph: number, k: number, x0: number, y0: number, tiles: number[], sig: string): ReliefPatch {
  const lp = Math.ceil(LIFT * k);
  const oh = ph + lp;
  const out = new Uint8ClampedArray(pw * oh * 4);
  const orock = new Uint8ClampedArray(pw * oh * 4);
  const src = new Int32Array(pw * oh).fill(-1);
  // Rows are stepped at a quarter pixel with height and colour blended between them, so a steep slope fills from its
  // own samples instead of stretching one pixel's colour down a face (which drew vertical streaks).
  const SUB = 4;
  for (let px = 0; px < pw; px++) {
    let top = oh;
    for (let s4 = (ph - 1) * SUB; s4 >= 0; s4--) {
      const fy = s4 / SUB, py = Math.floor(fy), t = fy - py;
      const p = py * pw + px, pn = Math.min(ph - 1, py + 1) * pw + px;
      const i = p * 4, j = pn * 4;
      const a = rgba[i + 3] + (rgba[j + 3] - rgba[i + 3]) * t;
      if (a < 0.5) continue;
      const hgt = Ht[p] + (Ht[pn] - Ht[p]) * t;
      const sy = Math.round(fy + lp - hgt * lp);
      if (sy >= top) continue;
      const span = top - sy;
      for (let y = Math.max(0, sy); y < top; y++) {
        const q = y * pw + px;
        const o = q * 4;
        // A face still taller than a pixel darkens a little toward its foot.
        const sh = span > 1 ? 1 - 0.13 * ((y - sy) / span) : 1;
        out[o] = (rgba[i] + (rgba[j] - rgba[i]) * t) * sh;
        out[o + 1] = (rgba[i + 1] + (rgba[j + 1] - rgba[i + 1]) * t) * sh;
        out[o + 2] = (rgba[i + 2] + (rgba[j + 2] - rgba[i + 2]) * t) * sh;
        out[o + 3] = a;
        orock[o] = orock[o + 1] = orock[o + 2] = 255; orock[o + 3] = rock[i + 3] + (rock[j + 3] - rock[i + 3]) * t;
        src[q] = py;
      }
      top = sy;
    }
  }
  // Silhouette: the top pixel of a face that stands well in front of what shows above it.
  const gap = 5 * k;
  for (let y = 1; y < oh; y++) for (let x = 0; x < pw; x++) {
    const q = y * pw + x, a = src[q], b = src[q - pw];
    if (a < 0 || out[q * 4 + 3] < 40 || Ht[a * pw + x] < 0.08) continue;
    if (b >= 0 && a - b < gap) continue;
    const o = q * 4;
    // Rocky ridges keep a crisp cut edge (0.40); grassy hill crests get a soft rim (0.10)
    // so rolling domes stand out in oblique view without reading as craggy rock.
    const rockEdge = smooth(0.4, 0.8, orock[o + 3] / 255);
    const edge = 0.10 + 0.30 * rockEdge;
    out[o] *= 1 - edge;
    out[o + 1] *= 1 - edge;
    out[o + 2] *= 1 - edge * 0.95;
  }
  return { x0, y0: y0 - lp / k, w: pw, h: oh, scale: k, rgba: out, rock: orock, tiles, sig };
}

/** Texels of the rock detail tile per world unit: finer than the closest zoom, so the detail stays crisp. */
export const ROCK_DETAIL_TEXELS = 4;
/**
 * A seamless rock detail tile (white with fine dark strata, cracks and grit) multiplied over the relief's rock at
 * device resolution: the relief gives the form, this gives the engraving-fine surface.
 */
export function rockDetailTile(size = 512): Uint8ClampedArray<ArrayBuffer> {
  const strata = tile(9, 3, 301, true), crack = tile(5, 2, 302, true), grit = tile(2, 2, 303, false), wob = tile(14, 2, 304, false);
  const out = new Uint8ClampedArray(size * size * 4);
  const at = (t: Float32Array, x: number, y: number) => t[(Math.floor(y) & (TILE - 1)) * TILE + (Math.floor(x) & (TILE - 1))];
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    const u = (x / size) * TILE, v = (y / size) * TILE;
    // Strata run roughly level, bent by a slow wobble; cracks cut across; grit speckles.
    const sv = at(strata, u * 0.35, v * 1.6 + at(wob, u, v) * 40);
    const line = smooth(0.82, 0.97, sv);
    const cr = smooth(0.9, 0.99, at(crack, u, v));
    const g = at(grit, u, v);
    const val = 1 - 0.32 * line - 0.25 * cr - 0.1 * smooth(0.55, 0.9, g);
    const o = (y * size + x) * 4;
    out[o] = 255 * val; out[o + 1] = 255 * val * 0.99; out[o + 2] = 255 * val * 0.96; out[o + 3] = 255;
  }
  return out;
}
