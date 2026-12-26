// Constructed wonders use their publicly visible, chosen tile and the painted world wonder art.
import type { BuildingKind, Faction, Hex, PlayerView } from '../types';
import { buildingIconName, itemName } from '../data';
import { hexAt, hexToPixel, neighbors, tileIndex } from '../hex';
import { drawBehindTowns, type TownStamp } from './wonderArt';
import { buildingArtSlug, itemArtUrl } from '../unlockArt';
import { tintedIcon } from '../icons';
import { HEX_SIZE, isFar, tokenHalf } from './grid';
import { medallionSlots } from './resourceIcons';
import { improvementSize } from './improvementArt';
import { ATLAS } from './style';
import { cityDrawDrop, cityArtFootprint } from './cityArt';
import { CITY_WORLD } from './terrain';
import { landmarkWorldScale } from './worldScale';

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
const overlapArea = (a: Rect, b: Rect) =>
  Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x))
  * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

/** Where a wonder may stand on its tile, as offsets from the centred footprint in hex radii (the first is the centred one). */
// The last two step a little further aside: they clear a walled town's full ring beside the wonder's tile.
const SPOTS: readonly (readonly [number, number])[] = [[0, 0], [-0.7, 0], [-0.7, 0.55], [0.7, 0], [0.7, 0.55], [0, 0.8], [-0.75, 0], [0.75, 0]];

/**
 * An unpainted work's mark: a vellum seal beside where a unit's counter stands. The counter (a painted miniature) fills the
 * middle of the hex: its base about ±0.4 across, its figure up to about −0.75 and its era plaque down to about +0.85, with
 * the owner roundel at its upper left and the order badge at its upper right. So the seal sits just outside it, the way a
 * resource medallion does: right, left (under the roundel), above the head, beside the order badge, lower right, lower
 * left, beside the roundel. A counter behind a city banner rises (`bannerLift` in render.ts), so the places follow it up. The first place whose
 * ring keeps clear of the map's other furniture wins (`markSpot`); its label goes under, beside or over the seal, wherever
 * it is clear, else nowhere (the tile card names the work).
 */
export const markRadius = (hexPx: number) => Math.max(10, hexPx * 0.29);
/** The label's type size, never under 8 px. */
export const markLabelSize = (hexPx: number) => Math.max(8, Math.min(10, hexPx * 0.22));
const MARK_GAP = 2.5;
/** How many places the seal and its label may take. */
const MARK_SPOT_COUNT = 7, MARK_LABEL_PLACES = 3;
/** The owner roundel's centre (× token half-width, from the counter's centre) and its radius with its pen (sprites.ts). */
const ROUNDEL = { dx: -0.9, dy: -0.85, r: 8.6 };

function markCentre(c: { x: number; y: number }, hexPx: number, spot: number, lift = 0) {
  const t = tokenHalf(hexPx), r = markRadius(hexPx), y0 = c.y - lift * hexPx;
  // The miniature's base ring reaches 0.91 token half-widths across (and its 2.2 px ring).
  const side = Math.max(t * 0.91 + 2.2, hexPx * 0.45) + MARK_GAP + r;
  // Left of the counter: just low enough to clear the owner roundel.
  const rx = side + ROUNDEL.dx * t, reach = ROUNDEL.r + MARK_GAP + r;
  const leftY = ROUNDEL.dy * t + Math.sqrt(Math.max(0, reach * reach - rx * rx));
  const at = [
    [side, 0],
    [-side, Math.max(0, leftY)],
    [hexPx * 0.15, -(Math.max(t * 1.05, hexPx * 0.74) + MARK_GAP + r)],
    [Math.max(t * 1.37, hexPx * 0.45) + MARK_GAP + r, -0.85 * t],
    [side, hexPx * 0.5],
    [-side, hexPx * 0.5],
    [-(Math.max(-ROUNDEL.dx * t + ROUNDEL.r, hexPx * 0.45) + MARK_GAP + r), ROUNDEL.dy * t],
  ][spot] ?? [side, 0];
  return { x: c.x + at[0], y: y0 + at[1], r };
}

/**
 * The seal's ring and its label as rectangles, for a hex centre `c` on screen. `labelAt`: 0 under the seal, 1 beside it
 * (on its outer side), 2 over it; `labelW` is the label's width in px; `lift` how far a counter here rises (× hex radius).
 */
export function markRects(c: { x: number; y: number }, hexPx: number, spot: number, labelAt = 0, labelW = 0, lift = 0) {
  const { x, y, r } = markCentre(c, hexPx, spot, lift);
  const lh = markLabelSize(hexPx) * 1.2, lw = labelW;
  const outward = x >= c.x ? 1 : -1;
  const label = labelAt === 1
    ? { x: outward > 0 ? x + r + 3 : x - r - 3 - lw, y: y - lh / 2, w: lw, h: lh }
    : { x: x - lw / 2, y: labelAt === 2 ? y - r - 1 - lh : y + r + 1, w: lw, h: lh };
  return { ring: { x: x - r, y: y - r, w: 2 * r, h: 2 * r }, label, cx: x, cy: y, r };
}

/** A label's width at the reference zoom, before a canvas can measure it (Georgia semibold capitals run about 0.7 em). */
const estimateLabelW = (text: string, hexPx: number) => text.length * markLabelSize(hexPx) * 0.7 + 3;

/**
 * The first seal spot whose ring keeps clear of `covers` (city banners and towns, resource medallions and their
 * improvement rings, improvements, other landmarks and their seals), else the least covered; and the first clear place
 * for its label (null: every place is covered, so the tile card names it).
 */
function markSpot(c: { x: number; y: number }, hexPx: number, covers: readonly Rect[], labelW: number, banners: readonly Rect[]): { spot: number; label: number | null; lift: number } {
  const pad = hexPx * 0.15;
  const grow = (r: Rect) => ({ x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad });
  const padded = covers.map(grow), hard = banners.map(grow);
  // A banner or a town hides the seal (they draw over it), so in a crowd any overlap with one outweighs all the rest:
  // the seal then sits over a neighbour's farm or medallion instead, and is drawn above them (`drawLandmarkSeals`).
  const hit = (rect: Rect) => padded.reduce((sum, r) => sum + overlapArea(rect, r), 0) + 1e6 * hard.reduce((sum, r) => sum + overlapArea(rect, r), 0);
  // As bannerLift (render.ts): a counter whose head a banner would cover rises to the banner's top, at most half a hex.
  const t = tokenHalf(hexPx);
  let raise = 0;
  for (const r of banners) {
    if (c.x + t <= r.x || c.x - t >= r.x + r.w || c.y >= r.y + r.h || c.y + t * 1.3 <= r.y) continue;
    raise = Math.max(raise, c.y - r.y);
  }
  const lift = Math.min(raise, hexPx * 0.5) / hexPx;
  let best = 0, least = Infinity;
  for (let i = 0; i < MARK_SPOT_COUNT; i++) {
    const n = hit(markRects(c, hexPx, i, 0, 0, lift).ring);
    if (n === 0) { best = i; break; }
    if (n < least) { best = i; least = n; }
  }
  for (let at = 0; at < MARK_LABEL_PLACES; at++) if (hit(markRects(c, hexPx, best, at, labelW, lift).label) === 0) return { spot: best, label: at, lift };
  return { spot: best, label: null, lift };
}

/** What an unpainted work's seal keeps clear of besides banners, in world units × LANDMARK_REF_ZOOM, and each seal's label. */
export interface MarkContext { covers: Rect[]; labels: ReadonlyMap<number, string> }
const markMemo = new WeakMap<PlayerView, MarkContext>();
export function referenceMarkContext(view: PlayerView): MarkContext {
  const hit = markMemo.get(view);
  if (hit) return hit;
  const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
  const labels = new Map<number, string>();
  const near = new Set<number>();
  for (const l of landmarksOf(view)) {
    const faction = view.players.find((p) => p.id === l.owner)?.faction;
    if (landmarkArtUrl(l.building, faction)) continue;
    labels.set(l.tile, shortLabel(itemName({ kind: 'Building', building: l.building }, faction)).toUpperCase());
    // A seal and its label reach up to about two hexes out.
    for (const n of [l.hex, ...neighbors(l.hex)]) for (const m of [n, ...neighbors(n)]) {
      const i = tileIndex(m, view.width, view.height);
      if (i >= 0) near.add(i);
    }
  }
  const cities = new Set(view.cities.map((c) => tileIndex(c.pos, view.width, view.height)));
  const covers: Rect[] = [];
  const imp = improvementSize(refPx) / 2;
  for (const i of near) {
    const t = view.tiles[i];
    if (!t?.explored) continue;
    const w = hexToPixel(hexAt(i, view.width), HEX_SIZE), x = w.x * LANDMARK_REF_ZOOM, y = w.y * LANDMARK_REF_ZOOM;
    // A resource's medallion may take its top or its side slot (`pickSlot`): both count, with room for its improvement ring.
    if (t.resource) {
      const slots = medallionSlots(refPx, cities.has(i));
      for (const s of [slots.top, slots.side, slots.stacked]) {
        const r = s.radius + 2;
        covers.push({ x: x + s.dx - r, y: y + s.dy - r, w: 2 * r, h: 2 * r });
      }
    }
    // An improvement's painting fills its hex (clipped to it).
    if (t.improvement) {
      const hw = Math.min(imp, refPx * 0.84), hh = Math.min(imp, refPx * 0.97);
      covers.push({ x: x - hw, y: y - hh, w: 2 * hw, h: 2 * hh });
    }
  }
  const ctx = { covers, labels };
  markMemo.set(view, ctx);
  return ctx;
}

/** The zoom the footprint is chosen at (the opening zoom), so zooming and panning never move a wonder. */
export const LANDMARK_REF_ZOOM = 0.9;

/** The old painting box was 3 hex radii wide, which drew a wonder's houses two to three times the towns' (worldScale.json). */
const OLD_BOX = 3;
/** The painting's ground centre sits this far below its hex centre (× hex radius), clear of a banner above the hex. */
const GROUND_DROP = 0.1;

/** A wonder's box at the towns' world scale (`k` from worldScale.json): its painting's centre near its hex centre, nudged by `spot`. */
function boxAt(c: { x: number; y: number }, hexPx: number, spot: readonly [number, number], k: number) {
  const s = hexPx * OLD_BOX * k;
  // The nudge scales with the painting, so a nudged wonder still stands in its own hex.
  return { x: c.x - s / 2 + spot[0] * hexPx * k, y: c.y + GROUND_DROP * hexPx - s / 2 + spot[1] * hexPx * k, s };
}

/** The world-scale factor for a work's painting (its slug's measured scale). */
export function landmarkScaleOf(building: BuildingKind | undefined): number {
  return landmarkWorldScale(building ? buildingArtSlug(building) : null);
}

/** A city's painted town and its walls (`cityArtFootprint`: the full ground oval, roofs and walls), for a hex centre on screen. */
export function townCover(c: { x: number; y: number }, hexPx: number, scale = 1): Rect {
  const f = cityArtFootprint(CITY_WORLD * scale, cityDrawDrop()), z = hexPx / HEX_SIZE;
  return { x: c.x + f.x0 * z, y: c.y + f.y0 * z, w: (f.x1 - f.x0) * z, h: (f.y1 - f.y0) * z };
}

/** Which of SPOTS keeps the painting clearest of `covers` (banners and earlier landmarks, never moving units). */
function landmarkSpot(c: { x: number; y: number }, hexPx: number, covers: readonly Rect[], k: number) {
  // Whole-box overlap keeps clear of banners; the solid core counts twice more so the facade stays clear.
  const covered = (b: ReturnType<typeof boxAt>) => covers.reduce((sum, r) => sum + overlapArea({ x: b.x, y: b.y, w: b.s, h: b.s }, r) + 2 * overlapArea(landmarkCore(b), r), 0);
  let best = SPOTS[0], least = covered(boxAt(c, hexPx, best, k));
  for (const spot of SPOTS.slice(1)) { const n = covered(boxAt(c, hexPx, spot, k)); if (n < least) { best = spot; least = n; } }
  return best;
}

/** A world wonder's painting on its own tile, at the towns' world scale (`building` picks its measured scale). */
export function landmarkBox(c: { x: number; y: number }, hexPx: number, covers: readonly Rect[] = [], building?: BuildingKind): { x: number; y: number; s: number; mark?: { spot: number; label: number | null; lift: number } } {
  const k = landmarkScaleOf(building);
  return boxAt(c, hexPx, landmarkSpot(c, hexPx, covers, k), k);
}

export type LandmarkBox = ReturnType<typeof landmarkBox>;

/**
 * One deterministic footprint per tile for finished works, sites, and the construction animation. The spot is chosen at
 * LANDMARK_REF_ZOOM against `refCovers` (every banner on the map, in world units × LANDMARK_REF_ZOOM), then scaled to the
 * camera: banners keep a near-fixed pixel size, so choosing at the live zoom made a wonder hop a hex as the player zoomed.
 */
export function landmarkBoxes(sites: readonly { tile: number; hex: Hex; building?: BuildingKind }[], toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, refCovers: readonly Rect[], marks: MarkContext = { covers: [], labels: new Map() }): Map<number, LandmarkBox> {
  const boxes = new Map<number, LandmarkBox>();
  const covers = [...refCovers];
  const refPx = HEX_SIZE * LANDMARK_REF_ZOOM;
  const placed: { tile: number; ref: { x: number; y: number }; core: Rect }[] = [];
  for (const site of [...sites].sort((a, b) => a.tile - b.tile)) {
    if (boxes.has(site.tile)) continue;
    const world = hexToPixel(site.hex, HEX_SIZE);
    const ref = { x: world.x * LANDMARK_REF_ZOOM, y: world.y * LANDMARK_REF_ZOOM };
    const k = landmarkScaleOf(site.building);
    const spot = landmarkSpot(ref, refPx, covers, k);
    const core = landmarkCore(boxAt(ref, refPx, spot, k));
    covers.push(core);
    placed.push({ tile: site.tile, ref, core });
    boxes.set(site.tile, boxAt(toScreen(world), hexPx, spot, k));
  }
  // An unpainted work's seal and label, once every painting has its place: clear of the banners, the furniture around
  // it (`referenceMarkContext`), every other landmark's painting and the seals placed before it.
  const taken = [...refCovers, ...marks.covers];
  for (const p of placed) {
    const text = marks.labels.get(p.tile);
    if (text === undefined) continue;
    const others = placed.filter((o) => o.tile !== p.tile).map((o) => o.core);
    const labelW = estimateLabelW(text, refPx);
    const mark = markSpot(p.ref, refPx, [...taken, ...others], labelW, refCovers);
    const r = markRects(p.ref, refPx, mark.spot, mark.label ?? 0, labelW, mark.lift);
    taken.push(r.ring);
    if (mark.label !== null) taken.push(r.label);
    boxes.set(p.tile, { ...boxes.get(p.tile)!, mark });
  }
  return boxes;
}

/** The names of the wonders on the 3D table: what they keep clear of, the spot each last had (by tile; null for none), and whether the view is moving. */
export interface TableNames { covers: readonly Rect[]; spots: Map<number, number | null>; moves: boolean }

/** As far as this, in px, a name may lie over the edge of something before it gives up its spot. */
const NAME_GRAZE = 4;

/**
 * Where the name of a wonder goes on the 3D table, as the middle of its base line: at the lower edge of its hex, in the middle or
 * reaching out to one side, else just under it, else against its side, wherever nothing in `covers` (plates, pieces with their badges, other names) lies. `c` is the middle of the hex and
 * `hex` the box round it, both as they stand on the screen, so the name lies against its wonder however the table leans and turns. It
 * keeps the spot it had (`kept`) while that is free, and doesn't take another while the view moves. Null where it has no room: the
 * hover card names it.
 */
export function tableName(c: { x: number; y: number }, hex: Rect, width: number, size: number, covers: readonly Rect[], kept?: number | null, moves = false): { spot: number; x: number; y: number; rect: Rect } | null {
  const foot = hex.y + hex.h, low = c.y + (foot - c.y) * .8, base = c.y + size * .35;
  const spots = [[c.x, low], [c.x + width / 2, low], [c.x - width / 2, low], [c.x, foot + size], [hex.x + hex.w + width / 2, base], [hex.x - width / 2, base]].map(([x, y], spot) =>
    ({ spot, x: x!, y: y!, rect: { x: x! - width / 2 - 3, y: y! - size - 1, w: width + 6, h: size * 1.3 + 2 } }));
  const free = ({ x, y, w, h }: Rect, graze = 0) => covers.every((r) => !overlapArea({ x: x + graze, y: y + graze, w: w - 2 * graze, h: h - 2 * graze }, r));
  if (typeof kept === 'number' && free(spots[kept]!.rect, NAME_GRAZE)) return spots[kept]!;
  return moves && kept !== undefined ? null : spots.find((s) => free(s.rect)) ?? null;
}

/** The box round a hex as it stands on the screen. */
function hexBox(p: { x: number; y: number }, toScreen: (p: { x: number; y: number }) => { x: number; y: number }): Rect {
  const at = [0, 1, 2, 3, 4, 5].map((i) => toScreen({ x: p.x + HEX_SIZE * Math.sin(i * Math.PI / 3), y: p.y + HEX_SIZE * Math.cos(i * Math.PI / 3) }));
  const x = Math.min(...at.map((c) => c.x)), y = Math.min(...at.map((c) => c.y));
  return { x, y, w: Math.max(...at.map((c) => c.x)) - x, h: Math.max(...at.map((c) => c.y)) - y };
}

/**
 * Draw the landmarks in view (screen space), below units and clear of banners. `skip` holds back
 * a landmark whose construction is still playing (momentFx.ts draws it rising instead).
 */
export function drawLandmarks(ctx: CanvasRenderingContext2D, view: PlayerView, toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, w: number, h: number, dpr: number, skip?: (l: Landmark) => boolean, boxes: ReadonlyMap<number, LandmarkBox> = new Map(), towns?: TownStamp, solid?: ReadonlySet<number>) {
  const list = landmarksOf(view);
  if (!list.length) return;
  const far = isFar(hexPx);
  // The paintings stand behind any town beside them (cut away from it); the labels are drawn after, uncut.
  if (towns && !far) {
    const near = new Set(list.flatMap((l) => neighbors(l.hex).map((n) => tileIndex(n, view.width, view.height))));
    if (view.cities.some((c) => near.has(tileIndex(c.pos, view.width, view.height)))) {
      drawBehindTowns(ctx, w, h, dpr, towns, (t) => near.has(t), (g) => paintLandmarks(g, view, list, toScreen, hexPx, w, h, dpr, skip, boxes, solid, false));
      paintLandmarks(ctx, view, list, toScreen, hexPx, w, h, dpr, skip, boxes, solid, true);
      return;
    }
  }
  paintLandmarks(ctx, view, list, toScreen, hexPx, w, h, dpr, skip, boxes, solid);
}

/**
 * The seals of built works still owed their painting, with their labels: drawn after the resource medallions (render.ts),
 * so a seal pushed onto a neighbour's farm or medallion in a crowd stays whole; still under units and banners.
 */
export function drawLandmarkSeals(ctx: CanvasRenderingContext2D, view: PlayerView, toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, w: number, h: number, dpr: number, skip?: (l: Landmark) => boolean, boxes: ReadonlyMap<number, LandmarkBox> = new Map(), solid?: ReadonlySet<number>, names?: TableNames) {
  const list = landmarksOf(view);
  if (!list.length || isFar(hexPx)) return;
  paintLandmarks(ctx, view, list, toScreen, hexPx, w, h, dpr, skip, boxes, solid, undefined, true, names);
}

/** The landmarks' paintings and labels (one in `solid` stands on the 3D table; `names`, on the table only, is where its names go; `labels`: true only the labels, false only the paintings, unset both). */
function paintLandmarks(ctx: CanvasRenderingContext2D, view: PlayerView, list: Landmark[], toScreen: (p: { x: number; y: number }) => { x: number; y: number }, hexPx: number, w: number, h: number, dpr: number, skip: ((l: Landmark) => boolean) | undefined, boxes: ReadonlyMap<number, LandmarkBox>, solid?: ReadonlySet<number>, labels?: boolean, seals = false, names?: TableNames) {
  const far = isFar(hexPx), taken = [...names?.covers ?? []];
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  // Hexes with a unit on them: an unpainted work's label would sit under its counter, so it is left to the tile card.
  const occupied = new Set(view.units.map((u) => tileIndex(u.pos, view.width, view.height)));
  for (const l of list) {
    if (skip?.(l)) continue;
    const c = toScreen(hexToPixel(l.hex, HEX_SIZE));
    if (c.x < -hexPx * 2 || c.x > w + hexPx * 2 || c.y < -hexPx * 2 || c.y > h + hexPx * 2) { names?.spots.delete(l.tile); continue; }
    const seen = view.tiles[l.tile]?.visible ?? false;
    ctx.globalAlpha = seen ? 1 : 0.75;
    if (far) { if (!seals) drawBadge(ctx, l, c.x, c.y, hexPx, dpr); }
    else {
      const faction = view.players.find((p) => p.id === l.owner)?.faction;
      const stands = solid?.has(l.tile);
      const img = stands ? null : landmarkImage(l.building, faction);
      const b = boxes.get(l.tile) ?? landmarkBox(c, hexPx, [], l.building);
      // A work not yet painted stands as its far-tier badge, sized to the painting's footprint (placeholder until its
      // painting lands); a painting still decoding waits (onLandmarkArtLoad repaints) rather than flashing a stand-in.
      const unpainted = !stands && !landmarkArtUrl(l.building, faction);
      if (!img && !unpainted && !stands) continue;
      // An unpainted work: its seal beside the unit counter's place (`markSpot`); its label only while no unit stands on
      // the hex, at a comfortable zoom, and where the reference layout found it clear.
      const mark = unpainted && !img ? markRects(c, hexPx, b.mark?.spot ?? 0, 0, 0, b.mark?.lift ?? 0) : null;
      // Paintings belong to the early pass; seals and every label to the late one (`drawLandmarkSeals`), above resource
      // medallions and farms, so a neighbour's medallion never cuts a wonder's name.
      if (!seals) {
        if (!mark && img && labels !== true) ctx.drawImage(img, b.x, b.y, b.s, b.s);
        continue;
      }
      if (mark && labels !== true) drawMark(ctx, l, mark.cx, mark.cy, mark.r, dpr);
      if (labels === false) continue;
      const label = shortLabel(itemName({ kind: 'Building', building: l.building }, view.players.find(p => p.id === l.owner)?.faction)).toUpperCase();
      if (mark) {
        const at = b.mark?.label;
        if (occupied.has(l.tile) || at === null || at === undefined || hexPx < HEX_SIZE * LANDMARK_REF_ZOOM * 0.85) continue;
        const size = markLabelSize(hexPx);
        ctx.font = `600 ${size}px Georgia, serif`; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
        const box = markRects(c, hexPx, b.mark!.spot, at, ctx.measureText(label).width, b.mark!.lift).label;
        const tx = box.x + box.w / 2, ty = box.y + box.h / 2;
        ctx.lineWidth = 2.5; ctx.strokeStyle = ATLAS.tone.vellum; ctx.lineJoin = 'round'; ctx.strokeText(label, tx, ty);
        ctx.fillStyle = ATLAS.tone.ink; ctx.fillText(label, tx, ty);
        continue;
      }
      // The name fits across its own hex: a long one steps down in size (never under 8 px) rather than run into the next hex.
      let size = Math.max(9, Math.min(13, hexPx * .24));
      ctx.font = `600 ${size}px Georgia, serif`;
      const fit = hexPx * Math.sqrt(3) * .9, wide = ctx.measureText(label).width;
      if (wide > fit) { size = Math.max(8, size * fit / wide); ctx.font = `600 ${size}px Georgia, serif`; }
      ctx.textAlign = 'center'; ctx.textBaseline = 'alphabetic';
      // Over the painting's base, never below its own hex's lower edge, with the seal labels' vellum halo.
      let x = b.x + b.s / 2, y = Math.min(b.y + b.s * .9, c.y + hexPx * .8);
      if (names) {
        const spot = tableName(c, hexBox(hexToPixel(l.hex, HEX_SIZE), toScreen), ctx.measureText(label).width, size, taken, names.spots.get(l.tile), names.moves);
        names.spots.set(l.tile, spot?.spot ?? null);
        if (!spot) continue;
        ({ x, y } = spot);
        taken.push(spot.rect);
      }
      ctx.lineWidth = 2.5; ctx.strokeStyle = ATLAS.tone.vellum; ctx.lineJoin = 'round'; ctx.strokeText(label, x, y);
      ctx.fillStyle = ATLAS.tone.ink; ctx.fillText(label, x, y);
    }
  }
  ctx.restore();
}

/** A built work still owed its painting: a seal like the far-tier badge (vellum disc, gilt ring, ink rim), its icon at 16 px or more. */
function drawMark(ctx: CanvasRenderingContext2D, l: Landmark, x: number, y: number, r: number, dpr: number) {
  ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2);
  ctx.fillStyle = ATLAS.tone.vellum; ctx.fill();
  ctx.lineWidth = Math.max(1.6, r * 0.16); ctx.strokeStyle = ATLAS.tone.gold; ctx.stroke();
  ctx.lineWidth = 1; ctx.strokeStyle = ATLAS.tone.ink;
  ctx.beginPath(); ctx.arc(x, y, r + Math.max(1.6, r * 0.16) / 2 + 0.5, 0, Math.PI * 2); ctx.stroke();
  const g = Math.max(16, r * 1.5);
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
