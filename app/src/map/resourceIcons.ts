// Known map resources: a painted medallion at the top of the hex on every lens
// (beside the token where a city banner covers the top), under units, banners and routes. The painting says which resource; the rim says the category
// (bonus: a paper ring; strategic: an iron-red double rule). The view already hides strategic
// resources the viewer hasn't revealed, so this draws exactly what the tiles list.
import { afresh, type Hold } from './hold';
import type { LookId } from '../brand/look';
import { MAP_STYLES } from './style';
import { resourceArtSprite, resourceArtUrl } from '../icons';
import { isDormant } from '../improvements';
import { improvementDetail } from './improvementArt';
import { digRate, groundShare, isStrategic, runningLow } from '../resources';
import { hexCorner, tileIndex } from '../hex';
import type { DepositSize, Ground, PlayerView } from '../types';
import { CITY_UNIT_DROP, STACK_LIFT, centerX, centerY, HEX_SIZE, tokenHalf } from './grid';
import { worldToScreen, type Camera } from './view';

/** Medallions from a comfortable zoom; zoomed out, every known resource keeps a small dot in its category colour (green bonus, red strategic) rather than vanishing. */
export function resourceDetail(hexPixels: number): 'medallions' | 'dots' {
  return hexPixels >= 18 ? 'medallions' : 'dots';
}

/** Clearance between a medallion and the token or banner next to it, in screen pixels. */
export const GAP = 1.5;
/** The medallion may rise this far (× hex radius) above the centre: just past the top vertex, where the hex is narrow and no neighbour draws. */
const CEILING = 1.07;

/** `bare`: there is no room for a deposit's number under it. */
export interface Slot { dx: number; dy: number; radius: number; bare?: boolean }
/** Screen rect (CSS px), e.g. a city banner, that medallions keep clear of. */
export interface Cover { x: number; y: number; w: number; h: number }

/**
 * Where a tile's medallion may sit, relative to the hex centre in screen pixels (down is +).
 * `top` is the usual place: top-centre, above a unit token, rising just past the top vertex.
 * `side` is for when a city banner covers the top (the city's own tile, and its row neighbours
 * under a long name): left of the token, level with where a unit stands (dropped on a city tile).
 */
export function medallionSlots(hexPixels: number, city: boolean): { top: Slot; side: Slot; stacked: Slot } {
  const r = hexPixels, tw = tokenHalf(r);
  const full = Math.min(15, Math.max(5, r * 0.29));
  const radius = Math.max(3, Math.min(full, (r * CEILING - tw - GAP) / 2));
  const top = { dx: 0, dy: -Math.max(r * 0.62, tw + GAP + radius), radius };
  const sideR = Math.max(3, Math.min(radius, (r * 0.95 - tw - GAP) / 2));
  const side = { dx: -(tw + GAP + sideR), dy: city ? r * CITY_UNIT_DROP : 0, radius: sideR };
  // A two-unit stack draws its first token STACK_LIFT higher and just right of centre, so its owner
  // roundel (radius 7.5 at the token's top-left corner) sits under a centred medallion. The medallion
  // rises above that roundel into the notch between the two upper neighbours, whose tokens start
  // about 0.43 r to either side, so nothing else draws there.
  const lift = city ? 0 : tw * STACK_LIFT;
  const clear = Math.max(tw + lift, 0.85 * tw + lift + 7.5) + GAP;
  const stackedR = Math.max(3, Math.min(radius, (r * STACK_CEILING - clear) / 2));
  const stacked = city ? top : { dx: 0, dy: -Math.max(r * 0.62, clear + stackedR), radius: stackedR };
  return { top, side, stacked };
}

/** A stacked tile's medallion may rise this far (× hex radius), into the notch above the top vertex. */
const STACK_CEILING = 1.3;

/** Distance from the hex centre up to a medallion's top edge (screen px), for labels that must sit above it. */
export function medallionTop(hexPixels: number, city: boolean, stacked: boolean): number {
  const slots = medallionSlots(hexPixels, city);
  const s = stacked ? slots.stacked : slots.top;
  return -(s.dy - s.radius);
}

export { STACK_LIFT };

const hits = (x: number, y: number, s: Slot, covers: readonly Cover[]) => covers.some((c) =>
  x + s.dx + s.radius + GAP > c.x && x + s.dx - s.radius - GAP < c.x + c.w && y + s.dy + s.radius + GAP > c.y && y + s.dy - s.radius - GAP < c.y + c.h);

/** The top slot unless a cover hits it, then the left side slot, then its right-side mirror (for east neighbours of sprawling cities). */
export function pickSlot(x: number, y: number, slots: { top: Slot; side: Slot }, covers: readonly Cover[]): Slot {
  if (!hits(x, y, slots.top, covers)) return slots.top;
  if (!hits(x, y, slots.side, covers)) return slots.side;
  const right: Slot = { ...slots.side, dx: -slots.side.dx };
  return !hits(x, y, right, covers) ? right : slots.top;
}

// These inks remain in use for the far-tier marks and improvement outlines. The normal marker is
// the full-colour painted medallion in assets/resources/.
const INK: Record<LookId, { edge: string; face: string; paper: string; red: string; shadow: string }> = {
  atlas: { edge: '#241d15', face: '#3a3025', paper: '#f1e6c9', red: '#b3392b', shadow: 'rgba(40,28,12,.4)' },

};
/** Category colours used by resource marks. */
const CATEGORY_COLOR = { Bonus: MAP_STYLES.atlas.resources.bonus, Strategic: MAP_STYLES.atlas.resources.strategic } as const;

/**
 * Far-tier marks (user, 2026-10-11, "Coal and iron look way too similar"): resources differ
 * by silhouette and value, not only their category ring. Bonus Copper is the orange diamond (a coin), Iron the red square (an ingot),
 * Niter the pale flat-topped hexagon (a salt crystal), Coal the near-black disc ringed in the same red, Oil the dark teal droplet,
 * Silicon the cool-blue crystal. None is a triangle: those are the combat chips' stronger and weaker
 * marks. Bonus resources stay the green disc.
 */
export const COAL_MARK = '#1d2433';
const FAR_MARK_FILL: Record<string, string> = { Copper: '#d0803b', Niter: '#efe7d2', Oil: '#12413f', Silicon: '#a5c4d3' };

function polygon(ctx: CanvasRenderingContext2D, pts: [number, number][]) {
  ctx.moveTo(pts[0][0], pts[0][1]);
  for (const [px, py] of pts.slice(1)) ctx.lineTo(px, py);
  ctx.closePath();
}

/** The far-tier mark of one resource: a small shape in the category colour. */
export function drawFarMark(ctx: CanvasRenderingContext2D, x: number, y: number, dot: number, res: string, look: LookId) {
  ctx.beginPath();
  if (res === 'Iron') {
    const h = dot * 0.92;
    ctx.rect(x - h, y - h, 2 * h, 2 * h);
    ctx.fillStyle = CATEGORY_COLOR.Strategic; ctx.fill();
    ctx.lineWidth = 1; ctx.strokeStyle = INK[look].paper; ctx.stroke();
  } else if (res === 'Coal') {
    ctx.arc(x, y, dot, 0, Math.PI * 2);
    ctx.fillStyle = COAL_MARK; ctx.fill();
    ctx.lineWidth = Math.max(1.4, dot * 0.45); ctx.strokeStyle = CATEGORY_COLOR.Strategic; ctx.stroke();
    ctx.beginPath(); ctx.arc(x, y, dot + ctx.lineWidth / 2 + 0.5, 0, Math.PI * 2);
    ctx.lineWidth = 1; ctx.strokeStyle = INK[look].paper; ctx.stroke();
  } else if (res === 'Copper') {
    const h = dot * 1.25;
    polygon(ctx, [[x, y - h], [x + h, y], [x, y + h], [x - h, y]]);
    ctx.fillStyle = FAR_MARK_FILL.Copper; ctx.fill();
    ctx.lineWidth = 1.2; ctx.strokeStyle = CATEGORY_COLOR.Bonus; ctx.stroke();
  } else if (res === 'Niter') {
    const h = dot * 1.25;
    polygon(ctx, [0, 1, 2, 3, 4, 5].map((k) => [x + h * Math.cos(k * Math.PI / 3), y + h * Math.sin(k * Math.PI / 3)] as [number, number]));
    ctx.fillStyle = FAR_MARK_FILL.Niter; ctx.fill();
    ctx.lineWidth = 1.4; ctx.strokeStyle = CATEGORY_COLOR.Strategic; ctx.stroke();
  } else if (res === 'Oil') {
    // A droplet: a round belly and a point above it.
    const d = dot * 1.05;
    ctx.moveTo(x, y - d * 1.45);
    ctx.quadraticCurveTo(x + d * 0.45, y - d * 0.55, x + d, y + d * 0.3);
    ctx.arc(x, y + d * 0.3, d, 0, Math.PI);
    ctx.quadraticCurveTo(x - d * 0.45, y - d * 0.55, x, y - d * 1.45);
    ctx.closePath();
    ctx.fillStyle = FAR_MARK_FILL.Oil; ctx.fill();
    ctx.lineWidth = 1.4; ctx.strokeStyle = CATEGORY_COLOR.Strategic; ctx.stroke();
  } else if (res === 'Silicon') {
    const h = dot * 1.25, t = dot * 0.48;
    polygon(ctx, [[x, y - h], [x + t, y - h * 0.58], [x + t, y + h * 0.62], [x, y + h], [x - t, y + h * 0.62], [x - t, y - h * 0.58]]);
    ctx.fillStyle = FAR_MARK_FILL.Silicon; ctx.fill();
    ctx.lineWidth = 1; ctx.strokeStyle = INK[look].paper; ctx.stroke();
  } else {
    ctx.arc(x, y, dot, 0, Math.PI * 2);
    ctx.fillStyle = CATEGORY_COLOR.Bonus; ctx.fill();
    ctx.lineWidth = 1; ctx.strokeStyle = INK[look].paper; ctx.stroke();
  }
}

/** Zoomed out, a dormant resource's marker fades further than at normal zoom, where the land art is the cue. */
const FAR_DORMANT_FADE = 0.55;

/**
 * The improvement badge and its opposite, on a resource's own marker: a solid ink ring means improved
 * (drawn where the land art is too small to show: zoomed out), a dashed one dormant. The two read as a pair.
 */
function markImprovement(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number, dormant: boolean, improved: boolean, visible: boolean, look: LookId) {
  if (!dormant && !improved) return;
  ctx.globalAlpha = visible ? 0.9 : 0.6;
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  ctx.strokeStyle = INK[look].edge;
  ctx.lineWidth = improved ? 1.8 : 1;
  // Far tier: a longer dash with wider gaps, so a dashed (dormant) ring never reads as a solid (improved) one.
  ctx.setLineDash(dormant ? [3.5, 3.5] : []);
  ctx.stroke();
  ctx.setLineDash([]);
}

/** On the 3D table a far tile is small and flat on the screen: the slot comes in towards the middle of tile `i` until the whole medallion is on that tile, with a gap to the next one's. Where a tile is hardly larger than its medallion, from about the normal zoom out, the rim may lie over the edge, or the medallion would cover the work or unit in the middle. */
export function onOwnTile(cam: Camera, w: number, h: number, i: number, columns: number, slot: Slot): Slot { return withinEdges(tileEdges(cam, w, h, i, columns), slot); }
interface Edge { x: number; y: number; cross: number; far: number }
/** The sides of tile `i` on the screen, which way each runs and how far its line is from the tile's middle. None on the 2D map. */
function tileEdges(cam: Camera, w: number, h: number, i: number, columns: number): Edge[] {
  if (!cam.table) return [];
  const x = centerX(i, columns), y = centerY(i, columns), mid = worldToScreen(cam, w, h, x, y);
  const corners = [0, 1, 2, 3, 4, 5].map((k) => { const p = worldToScreen(cam, w, h, ...hexCorner(x, y, HEX_SIZE, k)); return { x: p.x - mid.x, y: p.y - mid.y }; });
  return corners.map((a, k) => {
    const b = corners[(k + 1) % 6]!, cross = a.x * b.y - a.y * b.x;
    return { x: b.x - a.x, y: b.y - a.y, cross, far: Math.abs(cross) / Math.hypot(b.x - a.x, b.y - a.y) };
  });
}
function withinEdges(edges: readonly Edge[], slot: Slot): Slot {
  let share = 1;
  for (const e of edges) {
    // `out / cross` of the way from the middle to this side's line.
    const out = slot.dx * e.y - slot.dy * e.x, most = Math.min(0.75, Math.max(0.6, 1 - 1.15 * slot.radius / e.far));
    if (out / e.cross > 0) share = Math.min(share, most * e.cross / out);
  }
  return share === 1 ? slot : { ...slot, dx: slot.dx * share, dy: slot.dy * share };
}

/** A medallion as drawn round the middle of its tile: how far its ring goes beyond the slot's radius, and the number under it, if it has one. */
interface Painted { x: number; y: number; ring: (radius: number) => number; number: number }
/** What it covers on the screen: the medallion with its ring, and the number, if any. */
function discOf({ x, y, ring }: Painted, p: Slot): Cover { const rim = p.radius + ring(p.radius); return { x: x + p.dx - rim, y: y + p.dy - rim, w: 2 * rim, h: 2 * rim }; }
const numberOf = ({ x, y, ring, number }: Painted, p: Slot): Cover | null =>
  number && !p.bare ? { x: x + p.dx - number / 2, y: y + p.dy + p.radius + ring(p.radius) - 2, w: number, h: NUMBER_HIGH } : null;
/** Two icons on each other are harder to read than one over the edge of a work, so an icon counts for more. */
type Weighed = Cover & { weight?: number; spare?: number };
const ICON_WEIGHT = 3;
/** The box round a work is larger than the work: this share of it may be covered at no cost (`spare`, in square px). */
const WORK_SPARE = 0.1;
const shared = (a: Cover, b: Cover) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
/** How much of it these things cover, counted no further than `most`. */
function hiddenBy(at: Painted, p: Slot, covers: readonly Weighed[], most = Infinity): number {
  const disc = discOf(at, p), number = numberOf(at, p);
  let sum = 0;
  for (const c of covers) {
    const spare = c.spare ?? 0;
    sum += (Math.max(0, shared(disc, c) - spare) + (number ? Math.max(0, shared(number, c) - spare) : 0)) * (c.weight ?? 1);
    if (sum >= most) break;
  }
  return sum;
}

/** What a deposit's medallion gives up where there is no room, in order: some of its size, and then its number. With the view leaned low, a Vast one is taller than its tile. */
const DEPOSIT_TRIES = [{ size: 1 }, { size: 0.85 }, { size: 0.7 }, { size: 1, bare: true }, { size: 0.85, bare: true }, { size: 0.7, bare: true }], ONE_TRY = [{ size: 1 }];
/** So little covered (square px) is as good as nothing. */
const TOUCH = 1;
/** The first of these places (in px) where nothing covers the medallion, or else the least covered. `fit` is how a slot is drawn. */
function roomiest(mark: Painted, usual: Slot, start: Slot, spots: readonly (readonly [number, number])[], covers: readonly Weighed[], fit: (slot: Slot) => Slot, most = Infinity): Slot {
  let best = start, least = most;
  for (const { size, ...rest } of mark.ring === ringWidth ? DEPOSIT_TRIES : ONE_TRY) for (const [dx, dy] of spots) {
    if (least <= TOUCH) return best;
    const at = { dx, dy, radius: usual.radius * size, ...rest }, much = hiddenBy(mark, fit(at), covers, least * 0.9);
    if (much < least * 0.9) { best = at; least = much; }
  }
  return best;
}

/** Where on its hex a medallion may go instead, times the hex's radius. */
const ASIDE = [[0.5, -0.2], [-0.5, -0.2], [0.45, 0.3], [-0.45, 0.3], [0, 0.45], [0, 0]] as const;
/** On the 3D table a medallion moves about its own hex to keep off what stands in front of it or beside it. */
function clearOfPieces(mark: Painted, r: number, p: Slot, covers: readonly Weighed[], fit: (slot: Slot) => Slot): Slot {
  const least = hiddenBy(mark, fit(p), covers);
  return least <= TOUCH ? p : roomiest(mark, p, p, [[p.dx, p.dy], ...ASIDE.map(([dx, dy]) => [dx * r, dy * r] as const)], covers, fit, least);
}

/** Where a land work stands on its hex on the 3D table, in map units: the middle of its ground from the hex's own, and how far it goes from there. */
export interface WorkSide { x: number; y: number; reach: number }
/** How high a land work is, in map units. */
const WORK_HIGH = 12;

/** What a land work covers on the screen. */
export function workBox(cam: Camera, w: number, h: number, i: number, columns: number, { x, y, reach }: WorkSide): Cover {
  const points = [0, 1, 2, 3, 4, 5, 6, 7].flatMap((k) => {
    const a = k * Math.PI / 4, at = [centerX(i, columns) + x + reach * Math.cos(a), centerY(i, columns) + y + reach * Math.sin(a)] as const;
    return [worldToScreen(cam, w, h, ...at), worldToScreen(cam, w, h, ...at, WORK_HIGH)];
  });
  const xs = points.map((p) => p.x), ys = points.map((p) => p.y), left = Math.min(...xs), top = Math.min(...ys);
  return { x: left, y: top, w: Math.max(...xs) - left, h: Math.max(...ys) - top };
}

/** Places on the tile by how far round they are from the side opposite a work, in twelfths of a turn, and how far out. */
const ROUND = [0.74, 0.5].flatMap((out) => [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6].map((turn) => [turn * Math.PI / 6, out] as const));
/** Beside a land work, never over it: on the far side of the tile, or as near to there as everything else leaves free. */
function besideWork(mark: Painted, r: number, slot: Slot, work: Cover, covers: readonly Weighed[], fit: (slot: Slot) => Slot): Slot {
  const away = Math.atan2(mark.y - work.y - work.h / 2, mark.x - work.x - work.w / 2);
  return roomiest(mark, { ...slot, radius: Math.min(slot.radius, 0.21 * r) }, slot, ROUND.map(([turn, out]) => [out * r * Math.cos(away + turn), out * r * Math.sin(away + turn)] as const), covers, fit);
}

/** A bigger medallion is a bigger deposit (Sam, 2026-12-31, #4768). */
const SIZE_SCALE: Record<DepositSize, number> = { Small: 0.8, Medium: 1, Large: 1.25, Vast: 1.55 };
/** From this hex radius (screen px) a deposit's number shows under its medallion. */
const NUMBER_FROM = 44, NUMBER_HIGH = 14;

/** The slot for a deposit of this size: it grows outward, away from what stands in the middle of the tile. */
export function deposited(slot: Slot, size: DepositSize): Slot {
  const radius = slot.radius * SIZE_SCALE[size], away = Math.hypot(slot.dx, slot.dy);
  const out = away ? (radius - slot.radius) / away : 0;
  return { ...slot, dx: slot.dx * (1 + out), dy: slot.dy * (1 + out), radius };
}

const overlaps = (a: Cover, b: Cover) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const ringWidth = (radius: number) => Math.max(2, radius * 0.22), noRing = () => 0;

const NUMBER_FONT = '700 11px "Libre Franklin", Inter, sans-serif';
/** How wide a deposit's number is with its card. */
function numberWide(ctx: CanvasRenderingContext2D, left: number) { ctx.font = NUMBER_FONT; return ctx.measureText(String(left)).width + 8; }

/** What is left, as a ring that shrinks clockwise from the top, red near the end. The number under it shows only where nothing on the map covers it. */
function drawGround(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number, ground: Ground, low: boolean, look: LookId, covered: ((at: Cover) => boolean) | null) {
  const width = ringWidth(radius), rim = radius + width / 2, ink = INK[look];
  ctx.lineWidth = width;
  ctx.beginPath(); ctx.arc(x, y, rim, 0, Math.PI * 2); ctx.strokeStyle = ink.paper; ctx.stroke();
  ctx.beginPath(); ctx.arc(x, y, rim, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * groundShare(ground)); ctx.strokeStyle = low ? ink.red : ink.edge; ctx.stroke();
  if (covered) drawNumber(ctx, x, y + radius + width, String(ground.left), low, look, covered);
}

function drawNumber(ctx: CanvasRenderingContext2D, x: number, top: number, text: string, low: boolean, look: LookId, covered: (at: Cover) => boolean) {
  const ink = INK[look];
  ctx.font = NUMBER_FONT; ctx.textAlign = 'center'; ctx.textBaseline = 'middle';
  const w = ctx.measureText(text).width + 8, h = NUMBER_HIGH;
  if (covered({ x: x - w / 2, y: top - 2, w, h })) return;
  ctx.fillStyle = low ? ink.red : ink.paper; ctx.fillRect(x - w / 2, top - 2, w, h);
  ctx.lineWidth = 1; ctx.strokeStyle = ink.edge; ctx.strokeRect(x - w / 2, top - 2, w, h);
  ctx.fillStyle = low ? ink.paper : ink.edge; ctx.fillText(text, x, top - 2 + h / 2 + 0.5);
}

/** Draw every known resource before units, banners and routes. */
export function drawResourceIcons(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, width: number, height: number, dpr: number, look: LookId, covers: readonly Cover[] = [], towns: readonly (Cover & { tile: number })[] = [], works?: ReadonlyMap<number, WorkSide>, pieces: readonly Cover[] = [], hold: Hold = afresh, medallions?: Cover[]) {
  const r = HEX_SIZE * cam.zoom;
  const detail = resourceDetail(r);
  const art = improvementDetail(r) === 'art';
  const W = view.width;
  const cities = new Set(view.cities.map((c) => tileIndex(c.pos, W, view.height)));
  const counts = new Map<number, number>();
  for (const u of view.units) { const k = tileIndex(u.pos, W, view.height); counts.set(k, (counts.get(k) ?? 0) + 1); }
  const open = medallionSlots(r, false), town = medallionSlots(r, true);
  const dot = Math.max(2.5, r * 0.15), drawn: Weighed[] = [], close: Weighed[] = [], boxes = new Map<number, Weighed>(), fixed = towns.length ? [...covers, ...towns] : covers;
  const myFaction = view.players.find((p) => p.id === view.me)?.faction;
  /** What is near enough to this tile on the screen to come under its medallion, in one list used again for each tile. */
  const around = (i: number, x: number, y: number) => {
    const far = 1.7 * r, at = { x: x - far, y: y - far, w: 2 * far, h: 2 * far };
    close.length = 0;
    for (const c of covers) if (overlaps(at, c)) close.push(c);
    for (const c of towns) if (c.tile !== i && overlaps(at, c)) close.push(c);
    for (const c of pieces) if (overlaps(at, c)) close.push(c);
    for (const c of drawn) if (overlaps(at, c)) close.push(c);
    // Works up to three tiles away. Beyond the map's side this may look at a few tiles from its other side, which are not near on the screen.
    if (works) for (let row = -3; row <= 3; row++) for (let col = -3; col <= 3; col++) {
      const tile = i + row * W + col, side = works.get(tile);
      if (!side) continue;
      let box = boxes.get(tile);
      if (!box) { const at = workBox(cam, width, height, tile, W, side); boxes.set(tile, box = { ...at, spare: WORK_SPARE * at.w * at.h }); }
      if (overlaps(at, box)) close.push(box);
    }
    return close;
  };
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    const empty = !t.resource && !!t.emptied;
    const res = t.resource ?? t.emptied;
    if (!res || !t.explored || (empty && detail === 'dots')) continue;
    const strategic = isStrategic(res);
    const { x, y: cy } = worldToScreen(cam, width, height, centerX(i, W), centerY(i, W));
    if (x < -r || x > width + r || cy < -r * 1.5 || cy > height + r) continue;
    ctx.globalAlpha = t.visible ? 1 : 0.75;
    const dormant = isDormant(t, view.me, myFaction, view.research?.known);
    const pillaged = !!t.improvement?.pillaged;
    const ringed = !!t.improvement && !pillaged && !art;
    if (detail === 'dots') {
      if (dormant || pillaged) ctx.globalAlpha *= FAR_DORMANT_FADE;
      const d = dot;
      drawFarMark(ctx, x, cy - r * 0.62, d, res, look);
      markImprovement(ctx, x, cy - r * 0.62, d + 1.5, dormant || pillaged, ringed, t.visible, look);
      continue;
    }
    const slots = cities.has(i) ? town : open;
    // A neighbouring town's art counts as a cover (its own tile keeps its town slots).
    const near = towns.some((c) => c.tile === i) ? [...covers, ...towns.filter((c) => c.tile !== i)] : fixed;
    // A unit or a town stands over the middle of its tile, right under the medallion.
    const numbered = !!t.ground && r >= NUMBER_FROM && !counts.has(i) && !cities.has(i);
    const mark: Painted = { x, y: cy, ring: t.ground ? ringWidth : noRing, number: works && numbered ? numberWide(ctx, t.ground!.left) : 0 };
    // Held as chosen, then fitted to the tile as it stands now: it goes on shrinking while the view moves. The tile's edge has the last word.
    const edges = tileEdges(cam, width, height, i, W), fit = (p: Slot) => withinEdges(edges, t.ground ? deposited(p, t.ground.size) : p);
    const p = fit(hold(i, r, () => {
      const p = pickSlot(x, cy, (counts.get(i) ?? 0) > 1 ? { top: slots.stacked, side: slots.side } : slots, near);
      if (!works && !pieces.length) return p;
      const side = t.improvement && works?.get(i), all = around(i, x, cy);
      return side ? besideWork(mark, r, p, boxes.get(i)!, all, fit) : clearOfPieces(mark, r, p, all, fit);
    }, (p, by) => ({ ...p, dx: p.dx * by, dy: p.dy * by, radius: p.radius * by })));
    if (works) for (const c of [discOf(mark, p), numberOf(mark, p)]) if (c) drawn.push({ ...c, weight: ICON_WEIGHT });
    medallions?.push({ x: x + p.dx - p.radius, y: cy + p.dy - p.radius, w: 2 * p.radius, h: 2 * p.radius });
    const s = resourceArtSprite(res, 2 * p.radius * dpr);
    if (!s) {
      // No painted medallion (still loading, or none made for this resource): its far-tier mark stands in, so the deposit is never invisible.
      if (resourceArtUrl(res, 64)) continue; // The map is redrawn when the image loads.
      if (dormant || pillaged) ctx.globalAlpha *= FAR_DORMANT_FADE;
      drawFarMark(ctx, x + p.dx, cy + p.dy, p.radius * 0.85, res, look);
      markImprovement(ctx, x + p.dx, cy + p.dy, p.radius + 2, dormant || pillaged, ringed, t.visible, look);
      continue;
    }
    const size = s.width / dpr;
    // Dormant: your own unimproved resource yields nothing yet, so its medallion is faded and ringed with a dashed pen.
    if (empty) ctx.globalAlpha *= 0.4;
    else if (dormant || pillaged) ctx.globalAlpha *= art ? 0.62 : FAR_DORMANT_FADE;
    ctx.drawImage(s, x + p.dx - size / 2, cy + p.dy - size / 2, size, size);
    if (empty) {
      const rr = p.radius * 0.8;
      ctx.globalAlpha = t.visible ? 0.9 : 0.6;
      ctx.beginPath(); ctx.moveTo(x + p.dx - rr, cy + p.dy + rr); ctx.lineTo(x + p.dx + rr, cy + p.dy - rr);
      ctx.strokeStyle = INK[look].edge; ctx.lineWidth = Math.max(1.5, p.radius * 0.14); ctx.lineCap = 'round'; ctx.stroke();
      continue;
    }
    // Keep the map's strategic-resource cue visible over the painted brass frame.
    if (strategic) {
      ctx.beginPath();
      ctx.arc(x + p.dx, cy + p.dy, Math.max(1, p.radius - 0.65), 0, Math.PI * 2);
      ctx.strokeStyle = INK[look].red;
      ctx.lineWidth = Math.max(0.8, 0.8 * dpr);
      ctx.stroke();
    }
    if (pillaged) {
      const rr = p.radius * 0.72;
      ctx.beginPath();
      ctx.moveTo(x + p.dx - rr, cy + p.dy - rr);
      ctx.lineTo(x + p.dx + rr, cy + p.dy + rr);
      ctx.strokeStyle = INK[look].red;
      ctx.lineWidth = Math.max(1.5, 1.4 * dpr);
      ctx.lineCap = 'round';
      ctx.stroke();
    }
    if (t.ground) {
      ctx.globalAlpha = t.visible ? 1 : 0.75;
      drawGround(ctx, x + p.dx, cy + p.dy, p.radius, t.ground, runningLow(t.ground, digRate(view, res, t.owner)), look, numbered && !p.bare ? (at) => [near, pieces].some((list) => list.some((c) => overlaps(at, c))) : null);
    }
    markImprovement(ctx, x + p.dx, cy + p.dy, p.radius + 2 + (t.ground ? ringWidth(p.radius) : 0), dormant || pillaged, ringed, t.visible, look);
  }
  ctx.restore();
}
