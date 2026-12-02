// Painted land improvements at normal zoom. The strategic tier remains the resource marker's
// solid improvement ring (`resourceIcons.ts`). Images are quiet, transparent ground scenes so
// terrain shows through their edges; the map clips the scene to its own hex.
import type { Rect } from './compass';
import type { LookId } from '../brand/look';
import type { ImprovementKind, PlayerView } from '../types';
import { centerX, centerY, CITY_UNIT_DROP, HEX_SIZE, STACK_LIFT, tokenHalf } from './grid';
import { tileIndex } from '../hex';
import type { Camera } from './render';

const ART_MIN = 22;

export function improvementDetail(hexPixels: number): 'art' | 'badge' {
  return hexPixels >= ART_MIN ? 'art' : 'badge';
}

/** A rules kind maps to its painted form; upgrades change the silhouette, not only the tint. */
export function improvementStem(kind: ImprovementKind, upgraded: boolean): string {
  switch (kind) {
    case 'Farm': return upgraded ? 'irrigated-farm' : 'farm';
    case 'Pasture': return upgraded ? 'ranch' : 'pasture';
    case 'Quarry': return upgraded ? 'deep-quarry' : 'quarry';
    case 'Mine': return upgraded ? 'deep-mine' : 'mine';
    case 'LumberMill': return upgraded ? 'rail-lumber-mill' : 'lumber-mill';
    case 'Aquaculture': return 'aquaculture';
    case 'SaltpetreWorks': return 'saltpetre-works';
    case 'OilWell': return 'oil-well';
    case 'QuartzMine': return 'quartz-mine';
  }
}

const files = import.meta.glob<string>('../assets/improvements/*.png', { eager: true, query: '?url', import: 'default' });
const urls = new Map(Object.entries(files).map(([path, url]) => [path.split('/').pop()!.replace('.png', ''), url]));
const images = new Map<string, HTMLImageElement>();
const listeners = new Set<() => void>();

export function onImprovementArtLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** True when a painted PNG exists for this improvement kind (both resource and bare-terrain tiles use it). */
export function hasPaintedImprovementArt(kind: ImprovementKind, upgraded = false): boolean {
  return urls.has(improvementStem(kind, upgraded));
}

export function missingImprovementArt(): string[] {
  return ['farm', 'irrigated-farm', 'pasture', 'ranch', 'quarry', 'deep-quarry', 'mine', 'deep-mine', 'saltpetre-works', 'oil-well', 'quartz-mine']
    .filter((stem) => !urls.has(stem) || !urls.has(`${stem}-64`));
}

function improvementImage(stem: string, deviceWidth: number): HTMLImageElement | null {
  const key = deviceWidth <= 80 ? `${stem}-64` : stem;
  const hit = images.get(key);
  if (hit) return hit.complete && hit.naturalWidth > 0 ? hit : null;
  const url = urls.get(key);
  if (!url || typeof Image === 'undefined') return null;
  const img = new Image();
  img.onload = img.onerror = () => { for (const cb of listeners) cb(); };
  img.src = url;
  images.set(key, img);
  return null;
}

/** The miniature is narrower than its hex, leaving a margin of terrain on both sides. */
export function improvementSize(hexPixels: number): number {
  return hexPixels * 1.7;
}

/** Opaque pixel span of painted improvement sprites as a fraction of drawn `size` (measured across assets/improvements/*.png). */
export const ART_SPAN_W = 0.92;
export const ART_SPAN_H = 0.7;

const SQRT3_2 = Math.sqrt(3) / 2;

/** Horizontal half-width of a pointy-top hex of radius `r` at vertical offset `dy` from its centre (slightly inset). */
function hexHalfWidthAt(dy: number, r: number): number {
  const a = Math.abs(dy);
  if (a >= r) return 0;
  const full = r * SQRT3_2 * 0.94;
  return a <= r * 0.5 ? full : full * ((r - a) / (r * 0.5));
}

function rectsOverlap(a: Rect, b: Rect, gap: number): boolean {
  return a.x + a.w + gap > b.x && a.x - gap < b.x + b.w && a.y + a.h + gap > b.y && a.y - gap < b.y + b.h;
}

/** Opaque screen bounds of an improvement drawn at `(x, y)` with drawn square `size`. */
export function improvementBounds(x: number, y: number, size: number): Rect {
  const w = size * ART_SPAN_W, h = size * ART_SPAN_H;
  return { x: x - w / 2, y: y - h / 2, w, h };
}

/** Minimum fraction of full improvement size allowed when scaling into a banner-clear pocket (never shrinks to a speck). */
export const MIN_IMPROVEMENT_SCALE = 0.5;

/**
 * Choose a position and drawn size for an improvement inside its hex so its opaque bounds stay clear of
 * neighbouring city banners and painted town covers when a readable pocket (`>= MIN_IMPROVEMENT_SCALE * full`)
 * exists. When a banner spans so much of a ring-1 hex that no readable clear pocket fits, keeps a readable size
 * nudged away from the banner rather than shrinking to an unreadable speck.
 */
export function improvementLayout(x: number, y: number, r: number, covers: readonly Rect[]): { x: number; y: number; size: number } {
  const full = improvementSize(r);
  if (!covers.length) return { x, y, size: full };
  const gap = 2;
  const clear = (cx: number, cy: number, size: number) => {
    const box = improvementBounds(cx, cy, size);
    return !covers.some((c) => rectsOverlap(box, c, gap));
  };
  if (clear(x, y, full)) return { x, y, size: full };

  const hexTop = y - r * 0.92, hexBot = y + r * 0.94;
  const hexBox: Rect = { x: x - r, y: hexTop, w: r * 2, h: hexBot - hexTop };
  const near = covers.filter((c) => rectsOverlap(hexBox, c, gap));
  const minSize = full * MIN_IMPROVEMENT_SCALE;

  let best: { x: number; y: number; size: number } | null = null;
  const consider = (cx: number, cy: number, size: number) => {
    const s = Math.min(full, size);
    if (s < minSize || (best && s <= best.size)) return;
    if (clear(cx, cy, s)) best = { x: cx, y: cy, size: s };
  };

  // Candidate vertical bands between the hex edges and every nearby cover's top/bottom edges
  // (e.g. the full-width band between a city banner's bottom and its town's top).
  const ys0 = [hexTop, ...near.map((c) => Math.max(hexTop, c.y + c.h + gap))];
  const ys1 = [hexBot, ...near.map((c) => Math.min(hexBot, c.y - gap))];
  const bands: [number, number][] = [];
  for (const y0 of ys0) for (const y1 of ys1) {
    if (y1 - y0 > 4) bands.push([y0, y1]);
  }

  for (const [y0, y1] of bands) {
    const cy = (y0 + y1) / 2;
    const hw = Math.max(r * 0.35, hexHalfWidthAt(cy - y, r));
    const h = y1 - y0;
    let xSpans: [number, number][] = [[x - hw, x + hw]];
    for (const c of near) {
      if (y1 + gap <= c.y || y0 - gap >= c.y + c.h) continue;
      const next: [number, number][] = [];
      for (const [lx, rx] of xSpans) {
        if (rx + gap <= c.x || lx - gap >= c.x + c.w) { next.push([lx, rx]); continue; }
        const rightStart = Math.max(lx, c.x + c.w + gap);
        if (rx - rightStart > 4) next.push([rightStart, rx]);
        const leftEnd = Math.min(rx, c.x - gap);
        if (leftEnd - lx > 4) next.push([lx, leftEnd]);
      }
      xSpans = next;
      if (!xSpans.length) break;
    }
    for (const [lx, rx] of xSpans) {
      const w = rx - lx;
      if (w <= 4) continue;
      const cx = (lx + rx) / 2;
      const maxS = Math.min(full, (h - 0.5) / ART_SPAN_H, (w - 0.5) / ART_SPAN_W);
      consider(cx, cy, maxS);
    }
  }

  if (best) return best;

  // No clear pocket of readable size exists: keep a readable painting (`0.85 * full`) rather than a speck,
  // nudged gently toward the open outer/vertical side away from the blocking cover.
  const fallbackSize = full * 0.85;
  const fullBox = improvementBounds(x, y, full);
  const blocking = near.filter((c) => rectsOverlap(fullBox, c, gap));
  if (!blocking.length) return { x, y, size: fallbackSize };
  const b = blocking[0];
  const dx = x >= b.x + b.w / 2 ? r * 0.14 : -r * 0.14;
  const dy = y <= b.y + b.h / 2 ? -r * 0.12 : r * 0.12;
  return { x: x + dx, y: y + dy, size: fallbackSize };
}

/** Unit miniatures need a quiet patch of ground so their class and owner stay legible. */
export function counterFootprint(hexPixels: number, units: number, city: boolean): { x: number; y: number; w: number; h: number; r: number } {
  const tw = tokenHalf(hexPixels), pad = 1.38;
  const wide = units > 1;
  const halfW = tw * (wide ? 2.3 : 1) * pad, halfH = tw * (wide ? 1 + STACK_LIFT : 1) * pad;
  const drop = city ? hexPixels * CITY_UNIT_DROP : 0;
  return { x: -halfW, y: -halfH + drop, w: halfW * 2, h: halfH * 2, r: tw * 0.5 };
}

function clipHex(ctx: CanvasRenderingContext2D, x: number, y: number, r: number): void {
  ctx.beginPath();
  for (let k = 0; k < 6; k++) {
    const a = ((60 * k - 30) * Math.PI) / 180;
    ctx[k ? 'lineTo' : 'moveTo'](x + r * Math.cos(a), y + r * Math.sin(a));
  }
  ctx.closePath();
  ctx.clip();
}

/** Procedural fallback for terrain improvements that do not yet have painted PNG art (Lumber Mill, Aquaculture). */
function drawTerrainImprovement(
  ctx: CanvasRenderingContext2D,
  kind: ImprovementKind,
  upgraded: boolean,
  x: number,
  y: number,
  r: number,
): void {
  ctx.save();
  ctx.translate(x, y);
  if (kind === 'LumberMill') {
    // Small timber sawmill shed + stacked log pile nestled in a subtle forest clearing.
    const s = r * 0.24;
    ctx.fillStyle = 'rgba(128, 104, 68, 0.28)';
    ctx.beginPath();
    ctx.ellipse(0, s * 0.15, s * 1.25, s * 0.8, 0, 0, Math.PI * 2);
    ctx.fill();
    // Mill roof
    ctx.fillStyle = 'rgba(136, 92, 52, 0.76)';
    ctx.fillRect(-s * 0.72, -s * 0.42, s * 0.9, s * 0.58);
    ctx.strokeStyle = 'rgba(76, 50, 28, 0.72)';
    ctx.lineWidth = Math.max(1, r * 0.03);
    ctx.strokeRect(-s * 0.72, -s * 0.42, s * 0.9, s * 0.58);
    // Stacked logs beside the shed
    ctx.strokeStyle = 'rgba(110, 74, 40, 0.8)';
    ctx.lineWidth = Math.max(1.2, r * 0.045);
    ctx.lineCap = 'round';
    for (let k = 0; k < 3; k++) {
      const ly = -s * 0.1 + k * s * 0.22;
      ctx.beginPath();
      ctx.moveTo(s * 0.34, ly);
      ctx.lineTo(s * 0.88, ly);
      ctx.stroke();
    }
    if (upgraded) {
      // Subtle iron rail spur
      ctx.strokeStyle = 'rgba(64, 70, 78, 0.68)';
      ctx.lineWidth = Math.max(1, r * 0.028);
      ctx.beginPath();
      ctx.moveTo(-s * 0.9, s * 0.55);
      ctx.lineTo(s * 0.9, s * 0.55);
      ctx.stroke();
    }
  } else if (kind === 'Aquaculture') {
    // Small floating wooden-framed fish pens/nets on Coast water.
    const s = r * 0.22;
    ctx.strokeStyle = 'rgba(186, 154, 108, 0.76)';
    ctx.fillStyle = 'rgba(44, 118, 148, 0.32)';
    ctx.lineWidth = Math.max(1, r * 0.035);
    for (const [ox, oy] of [[-s * 0.55, -s * 0.22], [s * 0.45, s * 0.18]]) {
      ctx.fillRect(ox - s * 0.48, oy - s * 0.34, s * 0.96, s * 0.68);
      ctx.strokeRect(ox - s * 0.48, oy - s * 0.34, s * 0.96, s * 0.68);
    }
  }
  ctx.restore();
}

/** Draw after terrain, before resource medallions, unit miniatures and city banners. */
export function drawImprovements(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, width: number, height: number, dpr: number, _look: LookId, covers: readonly Rect[] = []): void {
  const r = HEX_SIZE * cam.zoom;
  if (improvementDetail(r) !== 'art') return;
  const W = view.width;
  const units = new Map<number, number>();
  for (const u of view.units) { const k = tileIndex(u.pos, W, view.height); units.set(k, (units.get(k) ?? 0) + 1); }
  const cities = new Set(view.cities.map((c) => tileIndex(c.pos, W, view.height)));
  const size = improvementSize(r);
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i], imp = t.improvement;
    if (!imp || !t.explored) continue;
    const x = (centerX(i, W) - cam.x) * cam.zoom + width / 2;
    const y = (centerY(i, W) - cam.y) * cam.zoom + height / 2;
    if (x < -r * 2 || x > width + r * 2 || y < -r * 2 || y > height + r * 2) continue;
    const stem = improvementStem(imp.kind, !!imp.upgraded);
    const hasPainted = urls.has(stem);
    const img = hasPainted ? improvementImage(stem, size * dpr) : null;
    if (hasPainted && !img) continue;
    const layout = covers.length ? improvementLayout(x, y, r, covers) : { x, y, size };
    const ax = layout.x, ay = layout.y, drawSize = layout.size;
    ctx.save();
    ctx.globalAlpha = (t.visible ? 0.92 : 0.64) * (imp.pillaged ? 0.52 : 1);
    clipHex(ctx, x, y, r * 0.97);
    const n = units.get(i) ?? 0;
    if (n) {
      const f = counterFootprint(r, n, cities.has(i));
      ctx.beginPath();
      ctx.rect(x - size, y - size, size * 2, size * 2);
      if (typeof ctx.roundRect === 'function') ctx.roundRect(x + f.x, y + f.y, f.w, f.h, f.r);
      else ctx.rect(x + f.x, y + f.y, f.w, f.h);
      ctx.clip('evenodd');
    }
    if (img) {
      ctx.drawImage(img, ax - drawSize / 2, ay - drawSize / 2, drawSize, drawSize);
    } else {
      drawTerrainImprovement(ctx, imp.kind, !!imp.upgraded, ax, ay, drawSize / 1.7);
    }
    if (imp.pillaged) {
      // Charred tint + scorch mark so pillaged improvements read unmistakably on the map.
      ctx.fillStyle = 'rgba(42, 22, 16, 0.34)';
      ctx.fillRect(x - size / 2, y - size / 2, size, size);
      ctx.strokeStyle = 'rgba(180, 48, 32, 0.85)';
      ctx.lineWidth = Math.max(1.5, r * 0.055);
      ctx.lineCap = 'round';
      const s = (drawSize / 1.7) * 0.28;
      ctx.beginPath();
      ctx.moveTo(ax - s, ay - s);
      ctx.lineTo(ax + s, ay + s);
      ctx.moveTo(ax + s, ay - s);
      ctx.lineTo(ax - s, ay + s);
      ctx.stroke();
    }
    ctx.restore();
  }
  ctx.restore();
}
