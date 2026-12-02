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

/** Focal box half-extents of a painted or procedural improvement inside its hex. */
export const IMPROVEMENT_CORE_HW = 0.42;
export const IMPROVEMENT_CORE_HH = 0.34;

/**
 * Nudge an improvement's art clear of neighbouring city banners and painted town covers (for example,
 * a ring-1 tile north-east or north-west of a city whose banner covers the lower half of the hex).
 * The caller still clips to the tile's own hex so the art never bleeds into a neighbour.
 */
export function improvementOffset(x: number, y: number, r: number, covers: readonly Rect[]): { dx: number; dy: number } {
  if (!covers.length) return { dx: 0, dy: 0 };
  const gap = 2, hw = r * IMPROVEMENT_CORE_HW, hh = r * IMPROVEMENT_CORE_HH;
  let dx = 0, dy = 0;
  for (const c of covers) {
    const left = x + dx - hw, right = x + dx + hw;
    const top = y + dy - hh, bottom = y + dy + hh;
    if (right + gap <= c.x || left - gap >= c.x + c.w || bottom + gap <= c.y || top - gap >= c.y + c.h) continue;
    if (c.y + c.h / 2 >= y) {
      dy += c.y - gap - bottom;
    } else {
      dy += c.y + c.h + gap - top;
    }
  }
  dy = Math.max(-r * 0.38, Math.min(r * 0.28, dy));
  for (const c of covers) {
    const left = x + dx - hw, right = x + dx + hw;
    const top = y + dy - hh, bottom = y + dy + hh;
    if (right + gap <= c.x || left - gap >= c.x + c.w || bottom + gap <= c.y || top - gap >= c.y + c.h) continue;
    dx += x < c.x + c.w / 2 ? c.x - gap - right : c.x + c.w + gap - left;
  }
  dx = Math.max(-r * 0.3, Math.min(r * 0.3, dx));
  return { dx, dy };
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
    const off = covers.length ? improvementOffset(x, y, r, covers) : { dx: 0, dy: 0 };
    const ax = x + off.dx, ay = y + off.dy;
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
      ctx.drawImage(img, ax - size / 2, ay - size / 2, size, size);
    } else {
      drawTerrainImprovement(ctx, imp.kind, !!imp.upgraded, ax, ay, r);
    }
    if (imp.pillaged) {
      // Charred tint + scorch mark so pillaged improvements read unmistakably on the map.
      ctx.fillStyle = 'rgba(42, 22, 16, 0.34)';
      ctx.fillRect(x - size / 2, y - size / 2, size, size);
      ctx.strokeStyle = 'rgba(180, 48, 32, 0.85)';
      ctx.lineWidth = Math.max(1.5, r * 0.055);
      ctx.lineCap = 'round';
      const s = r * 0.28;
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
