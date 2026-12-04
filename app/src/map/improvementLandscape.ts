// Landscape-integrated ground layer for map improvements (#875).
// Draws contiguous farmland patchwork, connected irrigation canals, pastoral meadows,
// forest-glade clearings, and hillside-cut excavation aprons beneath the painted sprites
// so improvements feel woven into the land at every zoom level.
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

/** Pointy-top hex vertices (corners 0..5, where edge e connects corner e to (e+5)%6). */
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

/** Build an organic, neighbor-aware polygon for a tile that expands slightly across matching
 *  neighbors (erasing hex seams) and tucks softly inside non-matching edges. */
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
  // 12 control points around the hex: 6 corners + 6 edge midpoints.
  const pts: [number, number][] = [];
  for (let e = 0; e < 6; e++) {
    const [v0] = EDGE_VERTS[e];
    const ePrev = (e + 5) % 6;
    const prevMatch = (matchMask & (1 << ePrev)) !== 0;
    const curMatch = (matchMask & (1 << e)) !== 0;
    const cornerScale = prevMatch && curMatch
      ? outerScale
      : prevMatch || curMatch
        ? (innerScale + outerScale) * 0.52
        : innerScale * (0.94 + 0.1 * hash(col, row, 10 + e));
    pts.push([x + CORNER[v0][0] * r * cornerScale, y + CORNER[v0][1] * r * cornerScale]);

    const midScale = curMatch
      ? outerScale
      : innerScale * (0.92 + 0.1 * hash(col, row, 20 + e));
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

/** Palette of muted vellum-atlas crop tones (golden wheat, barley, sage clover, tilled loam). */
const CROP_PARCELS = [
  'rgba(218, 194, 122, 0.44)', // warm wheat
  'rgba(196, 178, 112, 0.42)', // golden barley
  'rgba(164, 179, 122, 0.40)', // sage clover
  'rgba(182, 152, 104, 0.38)', // tilled loam
  'rgba(208, 188, 130, 0.42)', // pale oat
] as const;

const IRRIGATED_PARCELS = [
  'rgba(178, 194, 124, 0.48)', // lush irrigated grain
  'rgba(212, 196, 124, 0.46)', // rich golden harvest
  'rgba(154, 178, 122, 0.46)', // deep meadow-crop
  'rgba(188, 172, 114, 0.44)', // warm fertile soil
  'rgba(166, 186, 128, 0.46)', // irrigated terrace green
] as const;

/** Draw contiguous aerial farmland patchwork + furrow hatching + hedgerows + irrigation canals. */
function drawFarmLandscape(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  col: number,
  row: number,
  irrigated: boolean,
  farmMask: number,
  irrigMask: number,
  waterMask: number,
  alpha: number,
): void {
  // Regional grain angle (shared across 3x3 blocks so neighboring farms align like real valleys).
  const regX = Math.floor(col / 3);
  const regY = Math.floor(row / 3);
  const baseAngle = (hash(regX, regY, 1) - 0.5) * 0.55 + 0.24;

  ctx.save();
  ctx.globalAlpha = alpha;
  // Soft organic footprint: expands across shared farm edges to merge seamlessly.
  traceOrganicHex(ctx, x, y, r, col, row, farmMask, 0.87, 1.08);
  ctx.clip();

  // 1. Warm cultivated soil base wash.
  ctx.fillStyle = irrigated ? 'rgba(168, 178, 118, 0.36)' : 'rgba(194, 174, 120, 0.32)';
  ctx.fillRect(x - r * 1.15, y - r * 1.15, r * 2.3, r * 2.3);

  // 2. Patchwork of 4 rectangular-ish crop parcels aligned to the valley grain angle.
  const palette = irrigated ? IRRIGATED_PARCELS : CROP_PARCELS;
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(baseAngle);
  const splitX = (hash(col, row, 2) - 0.5) * r * 0.38;
  const splitY = (hash(col, row, 3) - 0.5) * r * 0.34;
  const span = r * 1.25;
  const quads: [number, number, number, number, number][] = [
    [-span, -span, splitX + span, splitY + span, 0],
    [splitX, -span, span - splitX, splitY + span, 1],
    [-span, splitY, splitX + span, span - splitY, 2],
    [splitX, splitY, span - splitX, span - splitY, 3],
  ];

  for (const [qx, qy, qw, qh, idx] of quads) {
    const toneIdx = Math.floor(hash(col, row, 40 + idx) * palette.length);
    ctx.fillStyle = palette[toneIdx];
    ctx.fillRect(qx, qy, qw, qh);

    // Fine furrow hatching lines inside each parcel when zoomed in enough to read.
    if (r >= 16) {
      const horiz = (idx + col + row) % 2 === 0;
      const step = Math.max(2.6, r * 0.13);
      ctx.strokeStyle = irrigated ? 'rgba(92, 108, 66, 0.22)' : 'rgba(118, 94, 58, 0.21)';
      ctx.lineWidth = Math.max(0.65, r * 0.022);
      ctx.beginPath();
      if (horiz) {
        for (let py = qy + step * 0.6; py < qy + qh - 1; py += step) {
          ctx.moveTo(qx + 1, py);
          ctx.lineTo(qx + qw - 1, py);
        }
      } else {
        for (let px = qx + step * 0.6; px < qx + qw - 1; px += step) {
          ctx.moveTo(px, qy + 1);
          ctx.lineTo(px, qy + qh - 1);
        }
      }
      ctx.stroke();
    }
  }

  // 3. Delicate olive-umber hedgerow dividers between parcels.
  ctx.strokeStyle = irrigated ? 'rgba(84, 98, 62, 0.36)' : 'rgba(104, 88, 58, 0.34)';
  ctx.lineWidth = Math.max(0.85, r * 0.036);
  ctx.lineCap = 'round';
  ctx.beginPath();
  ctx.moveTo(splitX, -span);
  ctx.lineTo(splitX, span);
  ctx.moveTo(-span, splitY);
  ctx.lineTo(span, splitY);
  ctx.stroke();
  ctx.restore();

  // 4. Connected blue-slate irrigation canals for Irrigated Farms.
  if (irrigated) {
    const canalMask = irrigMask | waterMask;
    const hubX = x + (hash(col, row, 71) - 0.5) * r * 0.18;
    const hubY = y + (hash(col, row, 72) - 0.5) * r * 0.18;
    const canalW = Math.max(1.3, r * 0.068);

    const drawCanalPath = (draw: () => void) => {
      // Soft earthen embankment shadow.
      ctx.strokeStyle = 'rgba(72, 64, 48, 0.30)';
      ctx.lineWidth = canalW + Math.max(1.0, r * 0.035);
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      ctx.beginPath();
      draw();
      ctx.stroke();

      // Vellum-atlas blue-slate water channel.
      ctx.strokeStyle = 'rgba(98, 144, 166, 0.78)';
      ctx.lineWidth = canalW;
      ctx.beginPath();
      draw();
      ctx.stroke();

      // Fine sunlit water sheen.
      if (r >= 18) {
        ctx.strokeStyle = 'rgba(222, 236, 240, 0.38)';
        ctx.lineWidth = Math.max(0.55, canalW * 0.32);
        ctx.beginPath();
        draw();
        ctx.stroke();
      }
    };

    drawCanalPath(() => {
      let connected = 0;
      for (let e = 0; e < 6; e++) {
        if ((canalMask & (1 << e)) === 0) continue;
        connected++;
        const ex = x + EDGE_DIR[e][0] * r * 1.08;
        const ey = y + EDGE_DIR[e][1] * r * 1.08;
        const mx = (hubX + ex) * 0.5 + (hash(col, row, 80 + e) - 0.5) * r * 0.14;
        const my = (hubY + ey) * 0.5 + (hash(col, row, 90 + e) - 0.5) * r * 0.14;
        ctx.moveTo(hubX, hubY);
        ctx.quadraticCurveTo(mx, my, ex, ey);
      }
      // If isolated (no adjacent irrigated farm or water), draw a neat curving valley ditch across the hex.
      if (connected === 0) {
        const dx = Math.cos(baseAngle) * r * 0.64;
        const dy = Math.sin(baseAngle) * r * 0.64;
        ctx.moveTo(hubX - dx, hubY - dy);
        ctx.quadraticCurveTo(hubX - dy * 0.22, hubY + dx * 0.22, hubX + dx, hubY + dy);
      } else if (connected === 1) {
        // Extend a tapering feeder branch into the opposite field parcel.
        const eOnly = [0, 1, 2, 3, 4, 5].find((e) => (canalMask & (1 << e)) !== 0)!;
        const opp = (eOnly + 3) % 6;
        const fx = x + EDGE_DIR[opp][0] * r * 0.58;
        const fy = y + EDGE_DIR[opp][1] * r * 0.58;
        ctx.moveTo(hubX, hubY);
        ctx.lineTo(fx, fy);
      }
    });

    // Subtle feeder ditches branching off the main canal into adjacent crop parcels.
    if (r >= 18) {
      const px = -Math.sin(baseAngle) * r * 0.42;
      const py = Math.cos(baseAngle) * r * 0.42;
      ctx.strokeStyle = 'rgba(98, 144, 166, 0.52)';
      ctx.lineWidth = Math.max(0.8, canalW * 0.52);
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(hubX - px * 0.85, hubY - py * 0.85);
      ctx.lineTo(hubX + px * 0.85, hubY + py * 0.85);
      ctx.stroke();
    }
  }

  ctx.restore();
}

/** Draw contiguous grazed-meadow pastures with outer-perimeter paddock fencing. */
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
  traceOrganicHex(ctx, x, y, r, col, row, pastureMask, 0.86, 1.07);
  ctx.fillStyle = upgraded ? 'rgba(182, 184, 112, 0.30)' : 'rgba(166, 182, 114, 0.24)';
  ctx.fill();

  // Subtle weathered paddock fence ONLY along outer edges (not shared with another pasture).
  if (r >= 15) {
    ctx.strokeStyle = upgraded ? 'rgba(104, 78, 50, 0.46)' : 'rgba(112, 92, 64, 0.36)';
    ctx.lineWidth = Math.max(0.85, r * 0.032);
    ctx.setLineDash([Math.max(2, r * 0.11), Math.max(1.5, r * 0.06)]);
    ctx.lineCap = 'round';
    const fenceR = r * 0.82;
    ctx.beginPath();
    for (let e = 0; e < 6; e++) {
      if ((pastureMask & (1 << e)) !== 0) continue;
      const [v0, v1] = EDGE_VERTS[e];
      ctx.moveTo(x + CORNER[v0][0] * fenceR, y + CORNER[v0][1] * fenceR);
      ctx.lineTo(x + CORNER[v1][0] * fenceR, y + CORNER[v1][1] * fenceR);
    }
    ctx.stroke();
    ctx.setLineDash([]);
  }

  // Upgraded Ranch: worn earth corral pad beneath the sprite.
  if (upgraded && r >= 16) {
    const grad = ctx.createRadialGradient(x, y + r * 0.06, r * 0.08, x, y + r * 0.06, r * 0.46);
    grad.addColorStop(0, 'rgba(168, 138, 96, 0.34)');
    grad.addColorStop(1, 'rgba(168, 138, 96, 0)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.ellipse(x, y + r * 0.06, r * 0.46, r * 0.34, 0, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

/** Draw forest clearing floor and subtle timber-skid trail beneath a Lumber Mill. */
function drawLumberGlade(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  r: number,
  roadMask: number,
  alpha: number,
): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  const gladeR = r * 0.62;
  const grad = ctx.createRadialGradient(x, y + r * 0.04, gladeR * 0.18, x, y + r * 0.04, gladeR);
  grad.addColorStop(0, 'rgba(186, 156, 108, 0.56)');
  grad.addColorStop(0.65, 'rgba(168, 144, 102, 0.32)');
  grad.addColorStop(1, 'rgba(168, 144, 102, 0)');
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.ellipse(x, y + r * 0.04, gladeR, gladeR * 0.82, 0, 0, Math.PI * 2);
  ctx.fill();

  // Subtle packed-earth skid trail linking to any adjacent road.
  if (roadMask && r >= 16) {
    ctx.strokeStyle = 'rgba(132, 106, 72, 0.36)';
    ctx.lineWidth = Math.max(1.1, r * 0.055);
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (let e = 0; e < 6; e++) {
      if ((roadMask & (1 << e)) === 0) continue;
      ctx.moveTo(x, y + r * 0.05);
      ctx.lineTo(x + EDGE_DIR[e][0] * r * 0.92, y + EDGE_DIR[e][1] * r * 0.92);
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
  kind: ImprovementKind,
  upgraded: boolean,
  extractiveMask: number,
  alpha: number,
): void {
  ctx.save();
  ctx.globalAlpha = alpha;
  const isQuarry = kind === 'Quarry' || kind === 'QuartzMine';
  const isOil = kind === 'OilWell';
  const rx = r * (upgraded ? 0.68 : 0.58);
  const ry = r * (upgraded ? 0.50 : 0.43);
  const cy = y + r * 0.08;

  // 1. Feathered earth/rock spoil apron blending into the hillside.
  const grad = ctx.createRadialGradient(x, cy, rx * 0.15, x, cy, rx);
  if (isQuarry) {
    grad.addColorStop(0, 'rgba(194, 184, 160, 0.52)');
    grad.addColorStop(0.68, 'rgba(174, 164, 142, 0.28)');
    grad.addColorStop(1, 'rgba(174, 164, 142, 0)');
  } else if (isOil) {
    grad.addColorStop(0, 'rgba(98, 88, 76, 0.44)');
    grad.addColorStop(0.68, 'rgba(122, 108, 90, 0.22)');
    grad.addColorStop(1, 'rgba(122, 108, 90, 0)');
  } else {
    grad.addColorStop(0, 'rgba(146, 128, 102, 0.48)');
    grad.addColorStop(0.68, 'rgba(136, 120, 96, 0.24)');
    grad.addColorStop(1, 'rgba(136, 120, 96, 0)');
  }
  ctx.fillStyle = grad;
  ctx.beginPath();
  ctx.ellipse(x, cy, rx, ry, 0, 0, Math.PI * 2);
  ctx.fill();

  // 2. Curved terraced bench contours (carved into the hillside slope).
  if (r >= 15 && !isOil) {
    const benches = upgraded ? 3 : 2;
    for (let b = 0; b < benches; b++) {
      const frac = 0.52 + b * 0.19;
      ctx.strokeStyle = isQuarry ? 'rgba(110, 100, 84, 0.34)' : 'rgba(86, 70, 52, 0.34)';
      ctx.lineWidth = Math.max(0.8, r * 0.03);
      ctx.beginPath();
      ctx.ellipse(x, cy, rx * frac, ry * frac, 0, Math.PI * 0.12, Math.PI * 0.88);
      ctx.stroke();

      // Sunlit upper lip on the terrace rim.
      ctx.strokeStyle = isQuarry ? 'rgba(232, 224, 204, 0.34)' : 'rgba(210, 194, 164, 0.26)';
      ctx.lineWidth = Math.max(0.6, r * 0.02);
      ctx.beginPath();
      ctx.ellipse(x, cy - Math.max(0.8, r * 0.022), rx * frac, ry * frac, 0, Math.PI * 0.16, Math.PI * 0.84);
      ctx.stroke();
    }
  }

  // 3. Subtle packed-earth haul track bridging adjacent Mines/Quarries into an industrial belt.
  if (extractiveMask && r >= 15) {
    ctx.strokeStyle = 'rgba(116, 98, 76, 0.34)';
    ctx.lineWidth = Math.max(1.0, r * 0.05);
    ctx.lineCap = 'round';
    ctx.beginPath();
    for (let e = 0; e < 6; e++) {
      if ((extractiveMask & (1 << e)) === 0) continue;
      ctx.moveTo(x, cy);
      ctx.lineTo(x + EDGE_DIR[e][0] * r * 1.04, y + EDGE_DIR[e][1] * r * 1.04);
    }
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * Draw the contiguous, landscape-integrated ground layer for all explored improvements.
 * Runs at both normal/close zoom (beneath the painted sprites) and zoomed-out strategic view
 * (`r >= 7`) so players can see how improvements have transformed the landscape across the map.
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
  // Smoothly dial down slightly at extreme far zoom so borders and strategic marks stay clean.
  const zoomFade = r < 14 ? 0.55 + ((r - 7) / 7) * 0.45 : 1;

  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    const imp = t.improvement;
    if (!imp || !t.explored || imp.pillaged) continue;

    const x = (centerX(i, W) - cam.x) * cam.zoom + width / 2;
    const y = (centerY(i, W) - cam.y) * cam.zoom + height / 2;
    if (x < -r * 2 || x > width + r * 2 || y < -r * 2 || y > height + r * 2) continue;

    const col = i % W;
    const row = (i - col) / W;
    const alpha = (t.visible ? 0.92 : 0.62) * zoomFade;

    if (imp.kind === 'Farm') {
      let farmMask = 0;
      let irrigMask = 0;
      let waterMask = 0;
      for (let e = 0; e < 6; e++) {
        const nb = neighborIndex(i, e, W, H);
        if (nb < 0) continue;
        const nt = view.tiles[nb];
        if (isFarm(nt)) farmMask |= 1 << e;
        if (isIrrigated(nt)) irrigMask |= 1 << e;
        if (nt.explored && isWater(nt.terrain)) waterMask |= 1 << e;
      }
      drawFarmLandscape(ctx, x, y, r, col, row, !!imp.upgraded, farmMask, irrigMask, waterMask, alpha);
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
      drawLumberGlade(ctx, x, y, r, roadMask, alpha);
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
      drawExcavationApron(ctx, x, y, r, imp.kind, !!imp.upgraded, extractiveMask, alpha);
    }
  }

  ctx.restore();
}
