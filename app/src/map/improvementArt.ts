// Painted land improvements at normal zoom (a standing Farm has none: its fields are TerrainCache
// ground that runs across neighbouring farms). The strategic tier remains the resource marker's
// solid improvement ring (`resourceIcons.ts`). Images are quiet, transparent ground scenes so
// terrain shows through their edges; the map clips the scene to its own hex.
import { afresh, type Hold } from './hold';
import type { Rect } from './compass';
import type { LookId } from '../brand/look';
import type { ImprovementKind, PlayerView, Terrain } from '../types';
import { centerX, centerY, CITY_UNIT_DROP, HEX_SIZE, STACK_LIFT, tokenHalf } from './grid';
import { tileIndex } from '../hex';
import { worldToScreen, type Camera } from './view';
import { improvementWorldScale } from './worldScale';
import { improvementGroundTexture } from './groundTerrain';
import { millPiecesReady } from './millPieces';
import { minePiecesReady } from './minePieces';
import { quarryPiecesReady } from './quarryPieces';
import { pasturePiecesReady } from './pasturePieces';
import { saltpetrePiecesReady } from './saltpetrePieces';
import { oilPiecesReady } from './oilPieces';
import { quartzPiecesReady } from './quartzPieces';
import { isOrganic } from './terrainVariant';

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
    case 'LumberMill': return 'lumber-mill';
    case 'Aquaculture': return 'aquaculture';
    case 'FishingBoats': return upgraded ? 'aquaculture' : 'fishing-boats';
    case 'SaltpetreWorks': return 'saltpetre-works';
    case 'OilWell': return 'oil-well';
    case 'QuartzMine': return 'quartz-mine';
  }
}

const files = import.meta.glob<string>('../assets/improvements/*.png', { eager: true, query: '?url', import: 'default' });
const urls = new Map(Object.entries(files).map(([path, url]) => [path.split('/').pop()!.replace('.png', ''), url]));
const images = new Map<string, HTMLImageElement>();
const feathered = new Map<string, HTMLCanvasElement>();
const listeners = new Set<() => void>();

/** Gentle outer-rim feather (fraction of sprite half-width) so painted sprites stay crisp in the center
 *  while their outermost vignette rim blends softly into the baked TerrainCache improvement ground. */
function featherProfile(stem: string): [number, number] | null {
  switch (stem) {
    case 'farm':
    case 'irrigated-farm':
    case 'pasture':
    case 'ranch':
    case 'lumber-mill':
    case 'mine':
    case 'deep-mine':
    case 'quarry':
    case 'deep-quarry':
    case 'saltpetre-works':
    case 'quartz-mine':
    case 'oil-well':
      return [0.64, 0.94];
    default:
      return null;
  }
}

function getFeatheredSprite(key: string, stem: string, img: HTMLImageElement): HTMLImageElement | HTMLCanvasElement {
  const prof = featherProfile(stem);
  if (!prof || typeof document === 'undefined') return img;
  const cached = feathered.get(key);
  if (cached) return cached;
  const w = img.naturalWidth, h = img.naturalHeight;
  if (!w || !h) return img;
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const g = c.getContext('2d');
  if (!g) return img;
  g.drawImage(img, 0, 0);
  g.globalCompositeOperation = 'destination-in';
  const cx = w * 0.5, cy = h * 0.5;
  const rx = w * 0.5, ry = h * 0.46;
  g.save();
  g.translate(cx, cy);
  g.scale(rx, ry);
  const [r0, r1] = prof;
  const grad = g.createRadialGradient(0, 0, r0, 0, 0, r1);
  grad.addColorStop(0, 'rgba(0,0,0,1)');
  grad.addColorStop(0.65, 'rgba(0,0,0,0.68)');
  grad.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = grad;
  g.beginPath();
  g.arc(0, 0, r1, 0, Math.PI * 2);
  g.fill();
  g.restore();
  feathered.set(key, c);
  return c;
}

export function onImprovementArtLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/**
 * Farms read from their painted fields alone (the TerrainCache farm ground, which runs on across
 * neighbouring farm hexes), so a standing Farm draws no disc. A pillaged Farm loses its fields
 * and keeps the disc, so the scorch mark still has something to sit on; so does a Farm whose field
 * texture has not loaded.
 */
export function fieldsOnly(kind: ImprovementKind, pillaged: boolean, upgraded = false, terrain?: Terrain | null): boolean {
  // Until (or unless) the art has loaded the terrain cannot paint it, so the disc stays.
  if (pillaged) return false;
  if (kind === 'Farm') return !!improvementGroundTexture(upgraded ? 'irrigated-farm' : 'farm');
  // A Lumber Mill is drawn into the forest itself (sawmill and log stacks among the trees, `millPieces.ts`).
  // The forest pass that draws it runs only on the organic terrain (not with `?terrain=current`, nor before the trees load).
  if (kind === 'LumberMill') return terrain === 'Forest' && millPiecesReady() && isOrganic();
  // A Mine or Deep Mine on Hills is drawn into its hills (a small working and spoil heaps, `minePieces.ts`);
  // off-Hills mines keep their disc.
  if (kind === 'Mine') return terrain === 'Hills' && minePiecesReady() && isOrganic();
  // A Quarry or Deep Quarry is drawn into its land as loose pieces (cut face, stone blocks and working, `quarryPieces.ts`).
  if (kind === 'Quarry') return quarryPiecesReady() && isOrganic();
  // A Pasture or Ranch is drawn into its meadow as loose pieces (fenced pen, low details and shelter, `pasturePieces.ts`).
  if (kind === 'Pasture') return pasturePiecesReady(upgraded) && isOrganic();
  // A Saltpetre Works is drawn into its land as loose pieces (nitre bed, boiling house and vats/casks, `saltpetrePieces.ts`).
  if (kind === 'SaltpetreWorks') return saltpetrePiecesReady() && isOrganic();
  // An Oil Well is drawn into its land as loose pieces (derrick, storage tank/shack and details, `oilPieces.ts`).
  if (kind === 'OilWell') return oilPiecesReady() && isOrganic();
  // A Quartz Mine is drawn into its land as loose pieces (silica stockpile/conveyor, shed/silo and details, `quartzPieces.ts`).
  if (kind === 'QuartzMine') return quartzPiecesReady() && isOrganic();
  return false;
}

/** True when a painted PNG exists for this improvement kind (both resource and bare-terrain tiles use it). */
export function hasPaintedImprovementArt(kind: ImprovementKind, upgraded = false): boolean {
  return urls.has(improvementStem(kind, upgraded));
}

export function missingImprovementArt(): string[] {
  return ['farm', 'irrigated-farm', 'pasture', 'ranch', 'quarry', 'deep-quarry', 'mine', 'deep-mine', 'lumber-mill', 'aquaculture', 'fishing-boats', 'saltpetre-works', 'oil-well', 'quartz-mine']
    .filter((stem) => !urls.has(stem) || !urls.has(`${stem}-128`) || !urls.has(`${stem}-64`));
}

function improvementImage(stem: string, deviceWidth: number): HTMLImageElement | HTMLCanvasElement | null {
  const key = deviceWidth <= 80 ? `${stem}-64` : deviceWidth <= 128 ? `${stem}-128` : stem;
  const hit = images.get(key);
  if (hit) return hit.complete && hit.naturalWidth > 0 ? getFeatheredSprite(key, stem, hit) : null;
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
export const ART_SPAN_H = 0.8;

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
 * exists. Returns `null` when a banner spans so much of a ring-1 hex that no readable clear pocket fits
 * (e.g. NE/NW tiles under an own-city banner at normal zoom 0.9–1.25): we omit the painting rather than
 * drawing it hidden under the banner, while the tile's yield cluster and hover card still show the improvement.
 */
export function improvementLayout(x: number, y: number, r: number, covers: readonly Rect[], full = improvementSize(r)): { x: number; y: number; size: number } | null {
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
  // A painting already drawn small for the world scale is not shrunk further (never a speck).
  const minSize = Math.min(full, improvementSize(r) * MIN_IMPROVEMENT_SCALE);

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

  return best;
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

let unitScratch: HTMLCanvasElement | null = null;

/** Draw an improvement with a softly feathered elliptical pocket under a resting unit counter (no hard box cutout). */
function drawFeatheredUnderUnit(
  ctx: CanvasRenderingContext2D,
  img: HTMLImageElement | HTMLCanvasElement,
  ax: number,
  ay: number,
  drawSize: number,
  tileX: number,
  tileY: number,
  f: { x: number; y: number; w: number; h: number },
  dpr: number,
): void {
  const px = Math.max(2, Math.ceil(drawSize * dpr));
  unitScratch ??= document.createElement('canvas');
  if (unitScratch.width !== px || unitScratch.height !== px) {
    unitScratch.width = px;
    unitScratch.height = px;
  }
  const g = unitScratch.getContext('2d');
  if (!g) {
    ctx.drawImage(img, ax - drawSize / 2, ay - drawSize / 2, drawSize, drawSize);
    return;
  }
  g.save();
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.globalCompositeOperation = 'source-over';
  g.globalAlpha = 1;
  g.clearRect(0, 0, px, px);
  g.scale(dpr, dpr);
  g.drawImage(img, 0, 0, drawSize, drawSize);
  // Elliptical radial gradient centred on the unit counter's footprint in improvement-local coords.
  const cx = tileX + f.x + f.w / 2 - (ax - drawSize / 2);
  const cy = tileY + f.y + f.h / 2 - (ay - drawSize / 2);
  const rx = Math.max(1, f.w * 0.56);
  const ry = Math.max(1, f.h * 0.56);
  g.globalCompositeOperation = 'destination-out';
  g.translate(cx, cy);
  g.scale(rx, ry);
  const grad = g.createRadialGradient(0, 0, 0.45, 0, 0, 1.15);
  grad.addColorStop(0, 'rgba(0,0,0,1)');
  grad.addColorStop(0.7, 'rgba(0,0,0,0.85)');
  grad.addColorStop(1, 'rgba(0,0,0,0)');
  g.fillStyle = grad;
  g.beginPath();
  g.arc(0, 0, 1.15, 0, Math.PI * 2);
  g.fill();
  g.restore();
  ctx.drawImage(unitScratch, ax - drawSize / 2, ay - drawSize / 2, drawSize, drawSize);
}

/** Draw after terrain, before resource medallions, unit miniatures and city banners. Returns bounds of banner-displaced paintings so yield clusters stay off them. */
export function drawImprovements(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, width: number, height: number, dpr: number, _look: LookId, covers: readonly Rect[] = [], solid?: ReadonlySet<number>, hold: Hold = afresh): Rect[] {
  const r = HEX_SIZE * cam.zoom;
  if (improvementDetail(r) !== 'art') return [];
  const W = view.width;
  const units = new Map<number, number>();
  for (const u of view.units) { const k = tileIndex(u.pos, W, view.height); units.set(k, (units.get(k) ?? 0) + 1); }
  const cities = new Set(view.cities.map((c) => tileIndex(c.pos, W, view.height)));
  const size = improvementSize(r);
  const displaced: Rect[] = [];
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i], imp = t.improvement;
    if (!imp || !t.explored || solid?.has(i) || fieldsOnly(imp.kind, !!imp.pillaged, !!imp.upgraded, t.terrain)) continue;
    const { x, y } = worldToScreen(cam, width, height, centerX(i, W), centerY(i, W));
    if (x < -r * 2 || x > width + r * 2 || y < -r * 2 || y > height + r * 2) continue;
    const stem = improvementStem(imp.kind, !!imp.upgraded);
    // Drawn at the towns' world scale (worldScale.json), so its sheds and fields match the houses beside it.
    const full = size * improvementWorldScale(stem);
    const img = improvementImage(stem, full * dpr);
    if (!img) continue;
    const layout = hold(i, r, () => {
      const at = covers.length ? improvementLayout(x, y, r, covers, full) : { x, y, size: full };
      return at && { dx: at.x - x, dy: at.y - y, size: at.size };
    }, (at, by) => at && { dx: at.dx * by, dy: at.dy * by, size: at.size * by });
    if (!layout) continue;
    const ax = x + layout.dx, ay = y + layout.dy, drawSize = layout.size;
    if (drawSize < full && ay < y - r * 0.15) displaced.push(improvementBounds(ax, ay, drawSize));
    ctx.save();
    ctx.globalAlpha = (t.visible ? 0.92 : 0.64) * (imp.pillaged ? 0.52 : 1);
    clipHex(ctx, x, y, r * 0.97);
    const n = units.get(i) ?? 0;
    if (n && typeof document !== 'undefined') {
      const f = counterFootprint(r, n, cities.has(i));
      drawFeatheredUnderUnit(ctx, img, ax, ay, drawSize, x, y, f, dpr);
    } else {
      ctx.drawImage(img, ax - drawSize / 2, ay - drawSize / 2, drawSize, drawSize);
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
  return displaced;
}
