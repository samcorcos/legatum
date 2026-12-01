// Constructed wonders use their publicly visible, chosen tile and the painted world wonder art.
import type { BuildingKind, Faction, Hex, PlayerView } from '../types';
import { buildingIconName, itemName } from '../data';
import { hexAt, hexToPixel, neighbors, tileIndex } from '../hex';
import { drawBehindTowns, type TownStamp } from './wonderArt';
import { buildingArtSlug, itemArtUrl } from '../unlockArt';
import { tintedIcon } from '../icons';
import { HEX_SIZE, isFar } from './grid';
import { ATLAS } from './style';
import { cityDrawDrop, cityArtFootprint } from './cityArt';
import { CITY_WORLD } from './terrain';

export interface Landmark { city: number; owner: number; building: BuildingKind; tile: number; hex: Hex }

const memo = new WeakMap<PlayerView, Landmark[]>();

/** Every constructed wonder the view shows, each on its tile. */
export function landmarksOf(view: PlayerView): Landmark[] {
  const hit = memo.get(view);
  if (hit) return hit;
  const out: Landmark[] = view.tiles.flatMap((t, tile) => t.landmark
    ? [{ city: t.landmark.city, owner: t.owner ?? t.landmark.of, building: t.landmark.building, tile, hex: hexAt(tile, view.width) }]
    : []);
  memo.set(view, out);
  return out;
}

// The map's own grade of a landmark painting (muted to the towns' palette, ground washed into the hex). The research
// cards and production list use the ungraded copy in assets/unlocks (tools/art/card-grade.py, art audit 2026-11-22).
const mapGraded = import.meta.glob<string>('../assets/landmarks/*-256.png', { eager: true, query: '?url', import: 'default' });
const mapGradedBySlug = new Map(Object.entries(mapGraded).map(([path, url]) => [/\/([a-z0-9-]+)-256\.png$/.exec(path)![1], url]));
/** The landmark's map painting: the map-graded copy when there is one, else the unlock art. */
export function landmarkArtUrl(building: BuildingKind, faction: Faction | undefined): string | null {
  return mapGradedBySlug.get(buildingArtSlug(building, faction)) ?? mapGradedBySlug.get(buildingArtSlug(building))
    ?? itemArtUrl({ kind: 'Building', building }, faction, 256);
}

const art = new Map<string, HTMLImageElement | null>();
const listeners = new Set<() => void>();
/** Called when a landmark painting finishes decoding, so the map repaints (a painting that is still loading has no stand-in). */
export function onLandmarkArtLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}
export function landmarkImage(building: BuildingKind, faction: Faction | undefined): HTMLImageElement | null {
  const url = landmarkArtUrl(building, faction);
  if (!url || typeof Image === 'undefined') return null;
  let img = art.get(url);
  if (img === undefined) {
    img = new Image();
    img.onload = img.onerror = () => { for (const cb of listeners) cb(); };
    img.src = url;
    art.set(url, img);
  }
  return img && img.complete && img.naturalWidth > 0 ? img : null;
}

/** Map labels for long names whose first and last word would mislead ("Kennedy Center" is another place). */
const SHORT_LABEL: Record<string, string> = {
  'Library of Alexandria': 'Alexandria Library',
  'Highland Park Ford Plant': 'Highland Park',
  'Kennedy Space Center': 'Space Center',
};
/** A long work's name shortened so the label stays on its tile: its own short form, else its first and last word ("Yam Relay Station" -> "Yam Station"). */
export function shortLabel(name: string): string {
  const words = name.split(' ');
  return SHORT_LABEL[name] ?? (name.length > 14 && words.length > 2 ? `${words[0]} ${words[words.length - 1]}` : name);
}

/** The solid part of a painting (its building, away from the transparent margin and the faded ground edge). */
export function landmarkCore(b: { x: number; y: number; s: number }) {
  return { x: b.x + b.s * 0.08, y: b.y + b.s * 0.22, w: b.s * 0.84, h: b.s * 0.68 };
}

type Rect = { x: number; y: number; w: number; h: number };
/** Where a wonder may stand on its tile, as offsets from the centred footprint in hex radii (the first is the centred one). */
// The last two step a little further aside: they clear a walled town's full ring beside the wonder's tile.
const SPOTS: readonly (readonly [number, number])[] = [[0, 0], [-0.7, 0], [-0.7, 0.55], [0.7, 0], [0.7, 0.55], [0, 0.8], [-0.75, 0], [0.75, 0]];

/**
 * Where an unpainted work's mark sits in its own hex, in hex radii from the centre, and how its label lines up. A unit's
 * counter fills the middle of the hex (about ±0.55 across, −0.6 to +0.6 down, its badge at the upper left and its
 * strength tag at the bottom), so the mark takes a side strip or the right of a tip;
 * a city banner over the hex pushes it to the next spot. The label sits under the mark, kept inside the hex.
 */
const MARK_SPOTS: readonly { at: readonly [number, number]; align: CanvasTextAlign; below: boolean }[] = [
  { at: [0.66, 0.08], align: 'right', below: true },
  { at: [-0.66, 0.08], align: 'left', below: true },
  { at: [0.28, -0.8], align: 'center', below: false },
  { at: [0.28, 0.82], align: 'center', below: true },
];
export const MARK_RADIUS = 0.2;
const MARK_LABEL_W = 1.6, MARK_LABEL_H = 0.34;

/** The mark's ring and its label as rectangles, for a hex centre `c` on screen. */
const LABEL_FALLBACKS: readonly { align: CanvasTextAlign; below: boolean }[] = [{ align: 'center', below: true }, { align: 'center', below: false }];

export function markRects(c: { x: number; y: number }, hexPx: number, spot: number, labelAt = -1) {
  const m = labelAt < 0 ? MARK_SPOTS[spot] : { ...MARK_SPOTS[spot], ...LABEL_FALLBACKS[labelAt] };
  const r = hexPx * MARK_RADIUS, x = c.x + m.at[0] * hexPx, y = c.y + m.at[1] * hexPx;
  const lw = hexPx * MARK_LABEL_W, lh = hexPx * MARK_LABEL_H;
  const lx = m.align === 'right' ? x + r - lw : m.align === 'left' ? x - r : x - lw / 2;
  const ly = m.below ? y + r : y - r - lh;
  return { ring: { x: x - r, y: y - r, w: 2 * r, h: 2 * r }, label: { x: lx, y: ly, w: lw, h: lh }, cx: x, cy: y, r, align: m.align, below: m.below };
}

/**
 * The first mark spot whose ring keeps clear of `covers` (city banners and towns, with a margin for a banner's drawn rows),
 * else the least covered; and where its label is clear (null: every place is covered, so the tile card names it).
 */
function markSpot(c: { x: number; y: number }, hexPx: number, covers: readonly Rect[]): { spot: number; label: number | null } {
  const overlap = (a: Rect, r: Rect) =>
    Math.max(0, Math.min(a.x + a.w, r.x + r.w) - Math.max(a.x, r.x)) * Math.max(0, Math.min(a.y + a.h, r.y + r.h) - Math.max(a.y, r.y));
  const pad = hexPx * 0.15;
  const padded = covers.map((r) => ({ x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad }));
  const hit = (rect: Rect) => padded.reduce((sum, r) => sum + overlap(rect, r), 0);
  let best = 0, least = Infinity;
  for (let i = 0; i < MARK_SPOTS.length; i++) {
    const n = hit(markRects(c, hexPx, i).ring);
    if (n === 0) { best = i; least = 0; break; }
    if (n < least) { best = i; least = n; }
  }
  // The label's own place first, then centred under or over the ring; none when all three are covered.
  for (const at of [-1, ...LABEL_FALLBACKS.keys()]) if (hit(markRects(c, hexPx, best, at).label) === 0) return { spot: best, label: at };
  return { spot: best, label: null };
}
/** The zoom the footprint is chosen at (the opening zoom), so zooming and panning never move a wonder. */
export const LANDMARK_REF_ZOOM = 0.9;

function boxAt(c: { x: number; y: number }, hexPx: number, spot: readonly [number, number]) {
  const s = hexPx * 3;
  return { x: c.x - s / 2 + spot[0] * hexPx, y: c.y - s * 0.36 + spot[1] * hexPx, s };
}

/** A city's painted town and its walls (`cityArtFootprint`: the full ground oval, roofs and walls), for a hex centre on screen. */
export function townCover(c: { x: number; y: number }, hexPx: number): Rect {
  const f = cityArtFootprint(CITY_WORLD, cityDrawDrop()), z = hexPx / HEX_SIZE;
  return { x: c.x + f.x0 * z, y: c.y + f.y0 * z, w: (f.x1 - f.x0) * z, h: (f.y1 - f.y0) * z };
}

/** Which of SPOTS keeps the painting clearest of `covers` (banners and earlier landmarks, never moving units). */
function landmarkSpot(c: { x: number; y: number }, hexPx: number, covers: readonly Rect[]) {
  const overlap = (a: Rect, r: Rect) =>
    Math.max(0, Math.min(a.x + a.w, r.x + r.w) - Math.max(a.x, r.x)) * Math.max(0, Math.min(a.y + a.h, r.y + r.h) - Math.max(a.y, r.y));
  // Whole-box overlap keeps clear of banners; the solid core counts twice more so the facade stays clear.
  const covered = (b: ReturnType<typeof boxAt>) => covers.reduce((sum, r) => sum + overlap({ x: b.x, y: b.y, w: b.s, h: b.s }, r) + 2 * overlap(landmarkCore(b), r), 0);
  let best = SPOTS[0], least = covered(boxAt(c, hexPx, best));
  for (const spot of SPOTS.slice(1)) { const n = covered(boxAt(c, hexPx, spot)); if (n < least) { best = spot; least = n; } }
  return best;
}

/** Each world wonder fills at least the city's painted footprint on its own wonder tile. */
export function landmarkBox(c: { x: number; y: number }, hexPx: number, covers: readonly Rect[] = []): { x: number; y: number; s: number; mark?: { spot: number; label: number | null } } {
  return boxAt(c, hexPx, landmarkSpot(c, hexPx, covers));
}

export type LandmarkBox = ReturnType<typeof landmarkBox>;

/**
 * One deterministic footprint per tile for finished works, sites, and the construction animation. The spot is chosen at
 * LANDMARK_REF_ZOOM against `refCovers` (every banner on the map, in world units × LANDMARK_REF_ZOOM), then scaled to the
 * camera: banners keep a near-fixed pixel size, so choosing at the live zoom made a wonder hop a hex as the player zoomed.
 */
export function landmarkBoxes(sites: readonly { tile: number; hex: Hex }[], toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, refCovers: readonly Rect[]): Map<number, LandmarkBox> {
  const boxes = new Map<number, LandmarkBox>();
  const covers = [...refCovers];
  const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
  for (const site of [...sites].sort((a, b) => a.tile - b.tile)) {
    if (boxes.has(site.tile)) continue;
    const world = hexToPixel(site.hex, HEX_SIZE);
    const ref = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    const spot = landmarkSpot(ref, refPx, covers);
    covers.push(landmarkCore(boxAt(ref, refPx, spot)));
    // An unpainted work's mark picks its own spot against the banners alone, at the same reference zoom.
    boxes.set(site.tile, { ...boxAt(toScreen(world), hexPx, spot), mark: markSpot(ref, refPx, refCovers) });
  }
  return boxes;
}

/**
 * Draw the landmarks in view (screen space), below units and clear of banners. `skip` holds back
 * a landmark whose construction is still playing (momentFx.ts draws it rising instead).
 */
export function drawLandmarks(ctx: CanvasRenderingContext2D, view: PlayerView, toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, w: number, h: number, dpr: number, skip?: (l: Landmark) => boolean, boxes: ReadonlyMap<number, LandmarkBox> = new Map(), towns?: TownStamp) {
  const list = landmarksOf(view);
  if (!list.length) return;
  const far = isFar(hexPx);
  // The paintings stand behind any town beside them (cut away from it); the labels are drawn after, uncut.
  if (towns && !far) {
    const near = new Set(list.flatMap((l) => neighbors(l.hex).map((n) => tileIndex(n, view.width, view.height))));
    if (view.cities.some((c) => near.has(tileIndex(c.pos, view.width, view.height)))) {
      drawBehindTowns(ctx, w, h, dpr, towns, (t) => near.has(t), (g) => paintLandmarks(g, view, list, toScreen, hexPx, w, h, dpr, skip, boxes, false));
      paintLandmarks(ctx, view, list, toScreen, hexPx, w, h, dpr, skip, boxes, true);
      return;
    }
  }
  paintLandmarks(ctx, view, list, toScreen, hexPx, w, h, dpr, skip, boxes);
}

/** The landmarks' paintings and labels (`labels`: true only the labels, false only the paintings, unset both). */
function paintLandmarks(ctx: CanvasRenderingContext2D, view: PlayerView, list: Landmark[], toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, w: number, h: number, dpr: number, skip: ((l: Landmark) => boolean) | undefined, boxes: ReadonlyMap<number, LandmarkBox>, labels?: boolean) {
  const far = isFar(hexPx);
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  // Hexes with a unit on them: an unpainted work's label would sit under its counter, so it is left to the tile card.
  const occupied = new Set(view.units.map((u) => tileIndex(u.pos, view.width, view.height)));
  for (const l of list) {
    if (skip?.(l)) continue;
    const c = toScreen(hexToPixel(l.hex, HEX_SIZE));
    if (c.x < -hexPx * 2 || c.x > w + hexPx * 2 || c.y < -hexPx * 2 || c.y > h + hexPx * 2) continue;
    const seen = view.tiles[l.tile]?.visible ?? false;
    ctx.globalAlpha = seen ? 1 : 0.75;
    if (far) drawBadge(ctx, l, c.x, c.y, hexPx, dpr);
    else {
      const faction = view.players.find((p) => p.id === l.owner)?.faction;
      const img = landmarkImage(l.building, faction);
      const b = boxes.get(l.tile) ?? landmarkBox(c, hexPx);
      // A work not yet painted stands as its far-tier badge, sized to the painting's footprint (placeholder until its
      // painting lands); a painting still decoding waits (onLandmarkArtLoad repaints) rather than flashing a stand-in.
      const unpainted = !landmarkArtUrl(l.building, faction);
      if (!img && !unpainted) continue;
      // An unpainted work: a small ink-and-gilt mark beside the unit counter's place, clear of any city banner
      // (`markSpot`); its label only while no unit stands on the hex, kept inside the hex.
      const mark = unpainted && !img ? markRects(c, hexPx, b.mark?.spot ?? 0, b.mark?.label ?? -1) : null;
      if (labels !== true) {
        if (img) ctx.drawImage(img, b.x, b.y, b.s, b.s);
        else if (mark) drawMark(ctx, l, mark.cx, mark.cy, mark.r, dpr);
      }
      if (labels === false) continue;
      const label = shortLabel(itemName({ kind: 'Building', building: l.building }, view.players.find(p => p.id === l.owner)?.faction)).toUpperCase();
      if (mark) {
        if (occupied.has(l.tile) || b.mark?.label === null) continue;
        const size = Math.max(7, Math.min(10, hexPx * .19));
        ctx.font = `600 ${size}px Georgia, serif`; ctx.textAlign = mark.align; ctx.textBaseline = 'alphabetic';
        const tx = mark.align === 'right' ? mark.cx + mark.r : mark.align === 'left' ? mark.cx - mark.r : mark.cx;
        const ty = mark.below ? mark.cy + mark.r + size * 1.1 : mark.cy - mark.r - size * .35;
        ctx.lineWidth = 2.5; ctx.strokeStyle = ATLAS.tone.vellum; ctx.lineJoin = 'round'; ctx.strokeText(label, tx, ty);
        ctx.fillStyle = ATLAS.tone.ink; ctx.fillText(label, tx, ty);
        continue;
      }
      const size = Math.max(9, Math.min(13, hexPx * .24));
      ctx.font = `600 ${size}px Georgia, serif`; ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
      const x = b.x + b.s / 2, y = b.y + b.s * .98;
      const half = Math.min(b.s * .4, ctx.measureText(label).width * .55);
      ctx.strokeStyle = ATLAS.tone.gold; ctx.lineWidth = .8;
      ctx.beginPath(); ctx.moveTo(x - half, y - size * 1.3); ctx.lineTo(x + half, y - size * 1.3); ctx.stroke();
      ctx.fillStyle = ATLAS.tone.ink; ctx.fillText(label, x, y);
    }
  }
  ctx.restore();
}

/** A built work still owed its painting: its icon in ink inside a solid gilt ring, with no fill (the vellum map shows through). */
function drawMark(ctx: CanvasRenderingContext2D, l: Landmark, x: number, y: number, r: number, dpr: number) {
  ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.lineWidth = Math.max(1.4, r * 0.14); ctx.strokeStyle = ATLAS.tone.gold; ctx.stroke();
  const g = r * 1.35;
  const icon = tintedIcon(buildingIconName(l.building), ATLAS.tone.ink, Math.ceil(g * dpr));
  if (icon) ctx.drawImage(icon, x - g / 2, y - g / 2, g, g);
}

/** Far tier: a parchment disc with a gilt ring and the work's own icon, bolder than the detailed art it replaces. */
function drawBadge(ctx: CanvasRenderingContext2D, l: Landmark, x: number, y: number, hexPx: number, dpr: number) {
  const r = Math.max(7, hexPx * 0.5);
  ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fillStyle = ATLAS.tone.vellum; ctx.fill();
  ctx.lineWidth = Math.max(1.6, r * 0.22); ctx.strokeStyle = ATLAS.tone.gold; ctx.stroke();
  ctx.lineWidth = 1; ctx.strokeStyle = ATLAS.tone.ink;
  ctx.beginPath(); ctx.arc(x, y, r + ctx.lineWidth, 0, Math.PI * 2); ctx.stroke();
  const g = r * 1.3;
  const icon = tintedIcon(buildingIconName(l.building), ATLAS.tone.ink, Math.ceil(g * dpr));
  if (icon) ctx.drawImage(icon, x - g / 2, y - g / 2, g, g);
}
