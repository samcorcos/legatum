// Landscape-integrated ground layer for map improvements (#875).
// Draws continuous world-space aerial farmland patchwork, organic dendritic irrigation canals,
// cohesive pastoral meadows with outer-perimeter timber fencing, irregular forest-glade clearings,
// and hillside-carved excavation aprons so improvements feel woven into the land at every zoom.
import type { ImprovementKind, PlayerView, Terrain, TileView } from '../types';
import { centerX, centerY, HEX_SIZE, neighborIndex } from './grid';
import type { Camera } from './render';

const SQRT3_2 = Math.sqrt(3) / 2;

/** Edge midpoints in unit hex space for directions 0..5 (E, SE, SW, W, NW, NE). */
const EDGE_DIR: readonly [number, number][] = [
  [SQRT3_2, 0],
  [SQRT3_2 * 0.5, 0.75],
  [-SQRT3_2 * 0.5, 0.75],
  [-SQRT3_2, 0],
  [-SQRT3_2 * 0.5, -0.75],
  [SQRT3_2 * 0.5, -0.75],
];

/** Pointy-top hex vertices (corners 0..5, where edge e connects corner e to (e+1)%6). */
const CORNER: readonly [number, number][] = [0, 1, 2, 3, 4, 5].map((k) => {
  const a = ((60 * k - 30) * Math.PI) / 180;
  return [Math.cos(a), Math.sin(a)];
});

/** Edge e (0=E, 1=SE, 2=SW, 3=W, 4=NW, 5=NE) runs between these two vertex indices. */
const EDGE_VERTS: readonly [number, number][] = [
  [0, 1], // E:  -30° to +30°
  [1, 2], // SE: +30° to +90°
  [2, 3], // SW: +90° to +150°
  [3, 4], // W:  +150° to +210°
  [4, 5], // NW: +210° to +270°
  [5, 0], // NE: +270° to +330°
];

/** Deterministic [0, 1) hash from integer coordinates. */
function hash(a: number, b: number, salt = 0): number {
  let n = Math.imul(a * 374761393 + b * 668265263 + salt * 1442695041, 1274126177);
  n = (n ^ (n >>> 16)) >>> 0;
  return n / 4294967296;
}

const isFarm = (t: TileView | undefined): boolean =>
  !!t?.explored && t.improvement?.kind === 'Farm' && !t.improvement.pillaged;

const isIrrigated = (t: TileView | undefined): boolean =>
  isFarm(t) && !!t?.improvement?.upgraded;

const isPasture = (t: TileView | undefined): boolean =>
  !!t?.explored && t.improvement?.kind === 'Pasture' && !t.improvement.pillaged;

const isExtractive = (kind: ImprovementKind | undefined): boolean =>
  kind === 'Mine' || kind === 'Quarry' || kind === 'SaltpetreWorks' || kind === 'QuartzMine' || kind === 'OilWell';

const isWater = (terrain: Terrain | null | undefined): boolean =>
  terrain === 'Coast' || terrain === 'Ocean';

/** Build an organic, neighbor-aware polygon for a tile that reaches flush to shared edges
 *  (erasing hex seams without double-darkening overlap) and rounds softly inside outer edges. */
function traceOrganicHex(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  col: number,
  row: number,
  matchMask: number,
  innerScale: number,
  outerScale: number,
): void {
  const pts: [number, number][] = [];
  for (let e = 0; e < 6; e++) {
    const [v0] = EDGE_VERTS[e];
    const ePrev = (e + 5) % 6;
    const prevMatch = (matchMask & (1 << ePrev)) !== 0;
    const curMatch = (matchMask & (1 << e)) !== 0;
    const cornerScale = prevMatch && curMatch
      ? outerScale * 1.12
      : prevMatch || curMatch
        ? (innerScale + outerScale) * 0.52
        : innerScale * (0.86 + 0.12 * hash(col, row, 10 + e));
    pts.push([x + CORNER[v0][0] * r * cornerScale, y + CORNER[v0][1] * r * cornerScale]);

    const midScale = curMatch
      ? outerScale
      : innerScale * (0.90 + 0.12 * hash(col, row, 20 + e));
    pts.push([x + EDGE_DIR[e][0] * r * midScale, y + EDGE_DIR[e][1] * r * midScale]);
  }

  ctx.beginPath();
  const n = pts.length;
  const last = pts[n - 1];
  const first = pts[0];
  ctx.moveTo((last[0] + first[0]) * 0.5, (last[1] + first[1]) * 0.5);
  for (let k = 0; k < n; k++) {
    const curr = pts[k];
    const next = pts[(k + 1) % n];
    ctx.quadraticCurveTo(curr[0], curr[1], (curr[0] + next[0]) * 0.5, (curr[1] + next[1]) * 0.5);
  }
  ctx.closePath();
}

/** Warm vellum-atlas crop tones calibrated closely to Legatum's painted farm.png palette. */
const CROP_PARCELS = [
  'rgba(204, 174, 108, 0.68)', // toasted golden wheat
  'rgba(186, 154, 96, 0.66)',  // ripe barley ochre
  'rgba(214, 190, 124, 0.64)', // pale sunlit oat
  'rgba(170, 142, 92, 0.64)',  // ploughed umber loam
  'rgba(176, 176, 112, 0.60)', // warm sage fallow
] as const;

const IRRIGATED_PARCELS = [
  'rgba(172, 190, 116, 0.70)', // lush irrigated grain
  'rgba(206, 188, 114, 0.68)', // rich watered wheat
  'rgba(148, 176, 112, 0.68)', // verdant clover terrace
  'rgba(184, 172, 108, 0.64)', // warm fertile soil
  'rgba(162, 184, 118, 0.68)', // watered meadow-crop
] as const;

/** Coherent valley orientation shared across a broad 12x12 watershed so contiguous farm valleys
 *  never show abrupt angle-jump seams between neighboring tiles. */
function valleyAngle(col: number, row: number): number {
  const regX = Math.floor(col / 12);
  const regY = Math.floor(row / 12);
  return (hash(regX, regY, 1) - 0.5) * 0.30 + 0.24;
}

/** Deterministic edge weight between two tile indices (symmetric: same value from either endpoint). */
function edgeOrder(a: number, b: number): number {
  const lo = a < b ? a : b;
  const hi = a < b ? b : a;
  return hash(lo, hi, 313);
}

/** Decide whether an irrigation canal should bridge edge `e` from tile `i` to neighbor `nb`.
 *  Always bridges to Water (`Coast`/`Ocean`). Between two Irrigated Farms, prunes the highest-weight
 *  chord of any 3-tile triangle so dense clusters form graceful branching canal networks instead of
 *  rigid triangulated spiderwebs. */
export function shouldBridgeCanal(view: PlayerView, i: number, e: number): boolean {
  const W = view.width, H = view.height;
  const nb = neighborIndex(i, e, W, H);
  if (nb < 0) return false;
  const nt = view.tiles[nb];
  if (nt.explored && isWater(nt.terrain)) return true;
  if (!isIrrigated(nt)) return false;

  const wSelf = edgeOrder(i, nb);
  // Check the two triangles sharing edge (i, nb): vertices are (i, nb, cPrev) and (i, nb, cNext).
  for (const delta of [5, 1]) {
    const eOther = (e + delta) % 6;
    const c = neighborIndex(i, eOther, W, H);
    if (c < 0 || !isIrrigated(view.tiles[c])) continue;
    // All 3 tiles (i, nb, c) are irrigated: drop the single heaviest edge of this triangle.
    const wIC = edgeOrder(i, c);
    const wNbC = edgeOrder(nb, c);
    if (wSelf > wIC && wSelf > wNbC) return false;
  }
  return true;
}

/** Draw world-space continuous aerial farmland patchwork + furrow hatching + soft outer hedgerows. */
function drawFarmLandscape(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  wx: number,
  wy: number,
  r: number,
  zoom: number,
  col: number,
  row: number,
  irrigated: boolean,
  farmMask: number,
  alpha: number,
): void {
  const angle = valleyAngle(col, row);
  const cosA = Math.cos(-angle);
  const sinA = Math.sin(-angle);
  const uCenter = wx * cosA - wy * sinA;
  const vCenter = wx * sinA + wy * cosA;
  const cellW = HEX_SIZE * 0.70;
  const cellH = HEX_SIZE * 0.54;

  ctx.save();
  ctx.globalAlpha = alpha;

  // Soft outer transition halo along non-farm edges so farmland blends into wild grassland/plains.
  if (farmMask !== 63) {
    traceOrganicHex(ctx, x, y, r, col, row, farmMask, 0.93, 1.015);
    ctx.fillStyle = irrigated ? 'rgba(156, 178, 112, 0.24)' : 'rgba(188, 168, 112, 0.22)';
    ctx.fill();
  }

  // Main organic farmland footprint: flush across shared farm edges, softly rounded on outer edges.
  traceOrganicHex(ctx, x, y, r, col, row, farmMask, 0.85, 1.018);
  ctx.clip();

  // 1. Warm cultivated soil wash.
  ctx.fillStyle = irrigated ? 'rgba(160, 178, 112, 0.48)' : 'rgba(190, 164, 108, 0.46)';
  ctx.fillRect(x - r * 1.15, y - r * 1.15, r * 2.3, r * 2.3);

  // 2. World-space aligned rectangular crop parcels (continue unbroken across hex edges).
  const palette = irrigated ? IRRIGATED_PARCELS : CROP_PARCELS;
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);

  const halfWorld = HEX_SIZE * 1.25;
  const uMin = Math.floor((uCenter - halfWorld) / cellW);
  const uMax = Math.floor((uCenter + halfWorld) / cellW);
  const vMin = Math.floor((vCenter - halfWorld) / cellH);
  const vMax = Math.floor((vCenter + halfWorld) / cellH);

  for (let gu = uMin; gu <= uMax; gu++) {
    for (let gv = vMin; gv <= vMax; gv++) {
      const stagger = (gv & 1) ? cellW * 0.35 : 0;
      const sx = (gu * cellW + stagger - uCenter) * zoom;
      const sy = (gv * cellH - vCenter) * zoom;
      const sw = cellW * zoom;
      const sh = cellH * zoom;

      const toneIdx = Math.floor(hash(gu, gv, irrigated ? 41 : 40) * palette.length);
      ctx.fillStyle = palette[toneIdx];
      ctx.fillRect(sx, sy, sw + 0.5, sh + 0.5);

      // Fine ploughed furrow lines inside each parcel when zoomed in enough to read.
      if (r >= 15) {
        const horiz = ((gu + gv) & 1) === 0;
        const step = Math.max(2.3, r * 0.115);
        ctx.strokeStyle = irrigated ? 'rgba(84, 102, 56, 0.24)' : 'rgba(112, 84, 48, 0.23)';
        ctx.lineWidth = Math.max(0.65, r * 0.020);
        ctx.beginPath();
        if (horiz) {
          for (let py = sy + step * 0.55; py < sy + sh - 0.8; py += step) {
            ctx.moveTo(sx + 0.8, py);
            ctx.lineTo(sx + sw - 0.8, py);
          }
        } else {
          for (let px = sx + step * 0.55; px < sx + sw - 0.8; px += step) {
            ctx.moveTo(px, sy + 0.8);
            ctx.lineTo(px, sy + sh - 0.8);
          }
        }
        ctx.stroke();
      }

      // Delicate olive-umber hedgerow divider between parcels.
      ctx.strokeStyle = irrigated ? 'rgba(78, 96, 56, 0.28)' : 'rgba(102, 82, 50, 0.26)';
      ctx.lineWidth = Math.max(0.7, r * 0.024);
      ctx.strokeRect(sx, sy, sw, sh);
    }
  }
  ctx.restore();

  // 3. Soft olive hedgerow accent along outer non-farm edges.
  if (r >= 13 && farmMask !== 63) {
    ctx.strokeStyle = irrigated ? 'rgba(78, 98, 56, 0.34)' : 'rgba(104, 86, 52, 0.30)';
    ctx.lineWidth = Math.max(1.0, r * 0.042);
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (let e = 0; e < 6; e++) {
      if ((farmMask & (1 << e)) !== 0) continue;
      const [v0, v1] = EDGE_VERTS[e];
      const s0 = 0.83;
      const mx = x + EDGE_DIR[e][0] * r * (0.82 + 0.06 * hash(col, row, 60 + e));
      const my = y + EDGE_DIR[e][1] * r * (0.82 + 0.06 * hash(col, row, 66 + e));
      ctx.moveTo(x + CORNER[v0][0] * r * s0, y + CORNER[v0][1] * r * s0);
      ctx.quadraticCurveTo(mx, my, x + CORNER[v1][0] * r * s0, y + CORNER[v1][1] * r * s0);
    }
    ctx.stroke();
  }

  ctx.restore();
}

/** Draw organic dendritic vellum-atlas blue-slate irrigation canals across adjacent Irrigated Farms & Coast.
 *  Runs beneath the feathered farmstead miniatures so canals flow gracefully past barns without crossing roofs,
 *  and stays clearly legible at zoomed-out strategic scale (`r >= 7`). */
export function drawIrrigationCanals(
  ctx: CanvasRenderingContext2D,
  view: PlayerView,
  cam: Camera,
  width: number,
  height: number,
  dpr: number,
): void {
  const r = HEX_SIZE * cam.zoom;
  if (r < 7) return;
  const W = view.width;
  const H = view.height;
  const zoomFade = r < 13 ? 0.72 + ((r - 7) / 6) * 0.28 : 1;

  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    if (!isIrrigated(t)) continue;

    const x = (centerX(i, W) - cam.x) * cam.zoom + width / 2;
    const y = (centerY(i, W) - cam.y) * cam.zoom + height / 2;
    if (x < -r * 2 || x > width + r * 2 || y < -r * 2 || y > height + r * 2) continue;

    const col = i % W;
    const row = (i - col) / W;
    const activeEdges: number[] = [];
    for (let e = 0; e < 6; e++) {
      if (shouldBridgeCanal(view, i, e)) activeEdges.push(e);
    }

    const alpha = (t.visible ? 0.94 : 0.64) * zoomFade;
    const angle = valleyAngle(col, row);
    // Offset canal junction gracefully beside the central farmstead miniature (not dead-center).
    const hubOff = r * 0.30;
    const hubAng = angle + (hash(col, row, 71) > 0.5 ? 1.35 : -1.35);
    const hubX = x + Math.cos(hubAng) * hubOff;
    const hubY = y + Math.sin(hubAng) * hubOff;
    const canalW = Math.max(1.4, r * 0.052);

    ctx.save();
    ctx.globalAlpha = alpha;

    const traceMain = () => {
      if (activeEdges.length === 0) {
        // Isolated irrigated farm: gentle curving canal across the outer field margin.
        const dx = Math.cos(angle) * r * 0.60;
        const dy = Math.sin(angle) * r * 0.60;
        ctx.moveTo(hubX - dx, hubY - dy);
        ctx.quadraticCurveTo(hubX - dy * 0.25, hubY + dx * 0.25, hubX + dx, hubY + dy);
        return;
      }
      for (const e of activeEdges) {
        const nb = neighborIndex(i, e, W, H);
        // Exact shared hex edge midpoint so neighboring canals join seamlessly with zero gap.
        const ex = x + EDGE_DIR[e][0] * r * 1.01;
        const ey = y + EDGE_DIR[e][1] * r * 1.01;
        // Gentle organic river-like bend keyed symmetrically on the edge pair.
        const bend = (nb >= 0 ? edgeOrder(i, nb) - 0.5 : 0) * r * 0.16;
        const nx = -EDGE_DIR[e][1];
        const ny = EDGE_DIR[e][0];
        const mx = (hubX + ex) * 0.5 + nx * bend;
        const my = (hubY + ey) * 0.5 + ny * bend;
        ctx.moveTo(hubX, hubY);
        ctx.quadraticCurveTo(mx, my, ex, ey);
      }
      if (activeEdges.length === 1) {
        // Taper a gentle feeder channel into the opposite field parcel.
        const opp = (activeEdges[0] + 3) % 6;
        const fx = x + EDGE_DIR[opp][0] * r * 0.56;
        const fy = y + EDGE_DIR[opp][1] * r * 0.56;
        ctx.moveTo(hubX, hubY);
        ctx.quadraticCurveTo(x + (hubX - x) * 0.3, y + (hubY - y) * 0.3, fx, fy);
      }
    };

    // 1. Soft olive-earth levee bank.
    ctx.strokeStyle = 'rgba(78, 86, 56, 0.34)';
    ctx.lineWidth = canalW + Math.max(1.2, r * 0.040);
    ctx.lineCap = 'round';
    ctx.lineJoin = 'round';
    ctx.beginPath();
    traceMain();
    ctx.stroke();

    // 2. Vellum-atlas cerulean-slate water channel (matched to Legatum's coastal water tone).
    ctx.strokeStyle = 'rgba(82, 134, 158, 0.84)';
    ctx.lineWidth = canalW;
    ctx.beginPath();
    traceMain();
    ctx.stroke();

    // 3. Delicate sunlit water glint.
    if (r >= 14) {
      ctx.strokeStyle = 'rgba(224, 240, 244, 0.46)';
      ctx.lineWidth = Math.max(0.5, canalW * 0.28);
      ctx.beginPath();
      traceMain();
      ctx.stroke();
    }

    // 4. Fine perpendicular field-feeder sluices along the valley grain.
    if (r >= 18) {
      const px = -Math.sin(angle) * r * 0.36;
      const py = Math.cos(angle) * r * 0.36;
      ctx.strokeStyle = 'rgba(82, 134, 158, 0.50)';
      ctx.lineWidth = Math.max(0.8, canalW * 0.44);
      ctx.beginPath();
      ctx.moveTo(hubX - px * 0.72, hubY - py * 0.72);
      ctx.lineTo(hubX + px * 0.72, hubY + py * 0.72);
      ctx.stroke();
    }

    ctx.restore();
  }

  ctx.restore();
}

/** Draw contiguous grazed-meadow pastures with organic outer-perimeter timber fencing. */
function drawPastureLandscape(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  col: number,
  row: number,
  upgraded: boolean,
  pastureMask: number,
  alpha: number,
): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  traceOrganicHex(ctx, x, y, r, col, row, pastureMask, 0.86, 1.022);
  ctx.fillStyle = upgraded ? 'rgba(184, 182, 110, 0.44)' : 'rgba(166, 182, 114, 0.38)';
  ctx.fill();

  // Subtle grazed-meadow contour strokes across shared grazing valleys.
  if (r >= 15) {
    ctx.save();
    ctx.clip();
    const angle = valleyAngle(col, row);
    ctx.translate(x, y);
    ctx.rotate(angle);
    ctx.strokeStyle = upgraded ? 'rgba(136, 144, 78, 0.19)' : 'rgba(116, 138, 78, 0.17)';
    ctx.lineWidth = Math.max(0.8, r * 0.024);
    const step = Math.max(4, r * 0.22);
    ctx.beginPath();
    for (let py = -r; py <= r; py += step) {
      ctx.moveTo(-r, py);
      ctx.quadraticCurveTo(0, py + step * 0.18, r, py);
    }
    ctx.stroke();
    ctx.restore();
  }

  // Organic weathered timber paddock fence ONLY along outer edges (not shared with another pasture).
  if (r >= 14 && pastureMask !== 63) {
    const fenceR = r * 0.82;
    ctx.strokeStyle = upgraded ? 'rgba(104, 76, 48, 0.52)' : 'rgba(112, 90, 60, 0.42)';
    ctx.lineWidth = Math.max(0.9, r * 0.030);
    ctx.lineCap = 'round';
    ctx.beginPath();
    const posts: [number, number][] = [];
    for (let e = 0; e < 6; e++) {
      if ((pastureMask & (1 << e)) !== 0) continue;
      const [v0, v1] = EDGE_VERTS[e];
      const x0 = x + CORNER[v0][0] * fenceR;
      const y0 = y + CORNER[v0][1] * fenceR;
      const x1 = x + CORNER[v1][0] * fenceR;
      const y1 = y + CORNER[v1][1] * fenceR;
      const wob = (hash(col, row, 100 + e) - 0.5) * r * 0.07;
      const mx = (x0 + x1) * 0.5 + EDGE_DIR[e][0] * wob;
      const my = (y0 + y1) * 0.5 + EDGE_DIR[e][1] * wob;
      ctx.moveTo(x0, y0);
      ctx.quadraticCurveTo(mx, my, x1, y1);
      posts.push([x0, y0], [mx, my]);
    }
    ctx.stroke();

    if (r >= 22) {
      ctx.fillStyle = upgraded ? 'rgba(78, 54, 32, 0.60)' : 'rgba(86, 66, 42, 0.48)';
      const pr = Math.max(1.0, r * 0.030);
      for (const [px, py] of posts) {
        ctx.beginPath();
        ctx.arc(px, py, pr, 0, Math.PI * 2);
        ctx.fill();
      }
    }
  }

  // Upgraded Ranch: warm trodden earth corral pad blending into the pasture.
  if (upgraded && r >= 15) {
    const grad = ctx.createRadialGradient(x, y + r * 0.05, r * 0.08, x, y + r * 0.05, r * 0.52);
    grad.addColorStop(0, 'rgba(176, 146, 100, 0.42)');
    grad.addColorStop(0.65, 'rgba(176, 146, 100, 0.18)');
    grad.addColorStop(1, 'rgba(176, 146, 100, 0)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.ellipse(x, y + r * 0.05, r * 0.52, r * 0.38, 0, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

/** Draw organic forest-clearing floor and timber-skid trail beneath a Lumber Mill. */
function drawLumberGlade(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  col: number,
  row: number,
  roadMask: number,
  alpha: number,
): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  const gladeR = r * 0.64;
  const grad = ctx.createRadialGradient(x, y + r * 0.04, gladeR * 0.16, x, y + r * 0.04, gladeR);
  grad.addColorStop(0, 'rgba(184, 152, 102, 0.64)');
  grad.addColorStop(0.58, 'rgba(162, 138, 94, 0.38)');
  grad.addColorStop(1, 'rgba(148, 128, 86, 0)');
  ctx.fillStyle = grad;
  ctx.beginPath();
  for (let k = 0; k < 12; k++) {
    const a = (k / 12) * Math.PI * 2;
    const rad = gladeR * (0.86 + 0.22 * hash(col, row, 120 + k));
    const px = x + Math.cos(a) * rad;
    const py = y + r * 0.04 + Math.sin(a) * rad * 0.84;
    if (k === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.closePath();
  ctx.fill();

  if (roadMask && r >= 15) {
    ctx.strokeStyle = 'rgba(128, 100, 66, 0.42)';
    ctx.lineWidth = Math.max(1.2, r * 0.058);
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (let e = 0; e < 6; e++) {
      if ((roadMask & (1 << e)) === 0) continue;
      const ex = x + EDGE_DIR[e][0] * r * 0.94;
      const ey = y + EDGE_DIR[e][1] * r * 0.94;
      const mx = (x + ex) * 0.5 + (hash(col, row, 140 + e) - 0.5) * r * 0.12;
      const my = (y + ey) * 0.5 + (hash(col, row, 150 + e) - 0.5) * r * 0.12;
      ctx.moveTo(x, y + r * 0.05);
      ctx.quadraticCurveTo(mx, my, ex, ey);
    }
    ctx.stroke();
  }
  ctx.restore();
}

/** Draw hillside-carved terraced excavation apron beneath Mines, Quarries, and extractive sites. */
function drawExcavationApron(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  col: number,
  row: number,
  kind: ImprovementKind,
  upgraded: boolean,
  extractiveMask: number,
  alpha: number,
): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  const isQuarry = kind === 'Quarry' || kind === 'QuartzMine';
  const isOil = kind === 'OilWell';
  const rx = r * (upgraded ? 0.76 : 0.66);
  const ry = r * (upgraded ? 0.56 : 0.48);
  const cy = y + r * 0.06;

  const grad = ctx.createRadialGradient(x, cy, rx * 0.15, x, cy, rx);
  if (isQuarry) {
    grad.addColorStop(0, 'rgba(202, 192, 166, 0.62)');
    grad.addColorStop(0.62, 'rgba(176, 166, 144, 0.34)');
    grad.addColorStop(1, 'rgba(176, 166, 144, 0)');
  } else if (isOil) {
    grad.addColorStop(0, 'rgba(96, 86, 74, 0.50)');
    grad.addColorStop(0.62, 'rgba(122, 108, 90, 0.24)');
    grad.addColorStop(1, 'rgba(122, 108, 90, 0)');
  } else {
    grad.addColorStop(0, 'rgba(148, 128, 98, 0.58)');
    grad.addColorStop(0.62, 'rgba(134, 118, 92, 0.30)');
    grad.addColorStop(1, 'rgba(134, 118, 92, 0)');
  }
  ctx.fillStyle = grad;
  ctx.beginPath();
  for (let k = 0; k < 12; k++) {
    const a = (k / 12) * Math.PI * 2;
    const wob = 0.88 + 0.20 * hash(col, row, 160 + k);
    const px = x + Math.cos(a) * rx * wob;
    const py = cy + Math.sin(a) * ry * wob;
    if (k === 0) ctx.moveTo(px, py);
    else ctx.lineTo(px, py);
  }
  ctx.closePath();
  ctx.fill();

  if (r >= 14 && !isOil) {
    const benches = upgraded ? 3 : 2;
    for (let b = 0; b < benches; b++) {
      const frac = 0.50 + b * 0.20;
      ctx.strokeStyle = isQuarry ? 'rgba(104, 94, 78, 0.42)' : 'rgba(82, 66, 48, 0.42)';
      ctx.lineWidth = Math.max(0.85, r * 0.032);
      ctx.beginPath();
      ctx.ellipse(x, cy, rx * frac, ry * frac, 0, Math.PI * 0.10, Math.PI * 0.90);
      ctx.stroke();

      ctx.strokeStyle = isQuarry ? 'rgba(238, 230, 210, 0.42)' : 'rgba(216, 198, 168, 0.32)';
      ctx.lineWidth = Math.max(0.65, r * 0.022);
      ctx.beginPath();
      ctx.ellipse(x, cy - Math.max(0.8, r * 0.024), rx * frac, ry * frac, 0, Math.PI * 0.14, Math.PI * 0.86);
      ctx.stroke();
    }
  }

  if (extractiveMask && r >= 14) {
    ctx.strokeStyle = 'rgba(112, 94, 70, 0.42)';
    ctx.lineWidth = Math.max(1.1, r * 0.052);
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (let e = 0; e < 6; e++) {
      if ((extractiveMask & (1 << e)) === 0) continue;
      const ex = x + EDGE_DIR[e][0] * r * 1.02;
      const ey = y + EDGE_DIR[e][1] * r * 1.02;
      const mx = (x + ex) * 0.5 + (hash(col, row, 180 + e) - 0.5) * r * 0.12;
      const my = (cy + ey) * 0.5 + (hash(col, row, 190 + e) - 0.5) * r * 0.12;
      ctx.moveTo(x, cy);
      ctx.quadraticCurveTo(mx, my, ex, ey);
    }
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * Draw the contiguous, landscape-integrated ground layer for all explored improvements.
 * Runs at both normal/close zoom (beneath the feathered painted sprites) and zoomed-out strategic view
 * (`r >= 7`) so players can admire how improvements have reshaped the landscape across the empire.
 */
export function drawImprovementLandscape(
  ctx: CanvasRenderingContext2D,
  view: PlayerView,
  cam: Camera,
  width: number,
  height: number,
  dpr: number,
): void {
  const r = HEX_SIZE * cam.zoom;
  if (r < 7) return;
  const W = view.width;
  const H = view.height;
  const zoomFade = r < 13 ? 0.72 + ((r - 7) / 6) * 0.28 : 1;

  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    const imp = t.improvement;
    if (!imp || !t.explored || imp.pillaged) continue;

    const wx = centerX(i, W);
    const wy = centerY(i, W);
    const x = (wx - cam.x) * cam.zoom + width / 2;
    const y = (wy - cam.y) * cam.zoom + height / 2;
    if (x < -r * 2 || x > width + r * 2 || y < -r * 2 || y > height + r * 2) continue;

    const col = i % W;
    const row = (i - col) / W;
    const alpha = (t.visible ? 0.94 : 0.64) * zoomFade;

    if (imp.kind === 'Farm') {
      let farmMask = 0;
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(i, e, W, H);
        if (nb >= 0 && isFarm(view.tiles[nb])) farmMask |= 1 << e;
      }
      drawFarmLandscape(ctx, x, y, wx, wy, r, cam.zoom, col, row, !!imp.upgraded, farmMask, alpha);
    } else if (imp.kind === 'Pasture') {
      let pastureMask = 0;
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(i, e, W, H);
        if (nb >= 0 && isPasture(view.tiles[nb])) pastureMask |= 1 << e;
      }
      drawPastureLandscape(ctx, x, y, r, col, row, !!imp.upgraded, pastureMask, alpha);
    } else if (imp.kind === 'LumberMill') {
      let roadMask = t.road ? (t.road & 63) : 0;
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(i, e, W, H);
        if (nb >= 0 && view.tiles[nb].road) roadMask |= 1 << e;
      }
      drawLumberGlade(ctx, x, y, r, col, row, roadMask, alpha);
    } else if (isExtractive(imp.kind)) {
      let extractiveMask = 0;
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(i, e, W, H);
        if (nb >= 0) {
          const nimp = view.tiles[nb].improvement;
          if (view.tiles[nb].explored && nimp && !nimp.pillaged && isExtractive(nimp.kind)) {
            extractiveMask |= 1 << e;
          }
        }
      }
      drawExcavationApron(ctx, x, y, r, col, row, imp.kind, !!imp.upgraded, extractiveMask, alpha);
    }
  }

  ctx.restore();
}
