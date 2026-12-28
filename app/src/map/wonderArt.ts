import type { PlayerView, Wonder } from '../types';
import { WONDER_INFO, wonderArt, wonderArtAlpha, wonderBadgeText } from '../wonders';
import { tintedIcon } from '../icons';
import { FONTS } from './sprites';
import { ATLAS } from './style';
import { centerX, centerY, HEX_SIZE, isFar } from './grid';
import { hexAt, neighbors, tileIndex } from '../hex';
import { clusterShift, YIELD_FILL } from './yieldIcons';
import { drawPlateStem, type PieceBox } from './tableMarks';
import { LEVEL_GROUND, worldToScreen, type Camera } from './view';

const images = new Map<Wonder, HTMLImageElement>();
const listeners = new Set<() => void>();

/** A late natural-wonder painting asks the map for a frame, even with animations off. */
export function onWonderArtLoad(cb: () => void): () => void {
  listeners.add(cb);
  return () => listeners.delete(cb);
}

/** How many paintings have come, for a picture that must be painted again with them. */
export const wonderArtEpoch = () => [...images.values()].filter((i) => i.complete).length;

export function wonderImage(wonder: Wonder): HTMLImageElement {
  let image = images.get(wonder);
  if (!image) {
    image = new Image();
    image.onload = image.onerror = () => { for (const cb of listeners) cb(); };
    image.src = wonderArt(wonder, 'b');
    images.set(wonder, image);
  }
  return image;
}

/** A compact engraved compass-like mark, distinct from the ruin diamond and resource dot. */
function drawFarWonder(ctx: CanvasRenderingContext2D, x: number, y: number): void {
  ctx.save();
  ctx.fillStyle = '#f3ead4';
  ctx.strokeStyle = '#564932';
  ctx.lineWidth = 1.3;
  ctx.beginPath(); ctx.arc(x, y, 7, 0, Math.PI * 2); ctx.fill(); ctx.stroke();
  ctx.beginPath();
  for (let k = 0; k < 8; k++) {
    const angle = Math.PI * k / 4;
    const radius = k % 2 === 0 ? 5 : 2.2;
    const px = x + Math.sin(angle) * radius, py = y - Math.cos(angle) * radius;
    if (k === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
  }
  ctx.closePath(); ctx.fillStyle = '#55776d'; ctx.fill();
  ctx.restore();
}

/** The painting's width in hex radii (about 1.4 hex widths): a little past its own hex. It sits under every mark, so it can never hide one. */
export const WONDER_ART_SPAN = 2.5;
/** How far down the painting its hex centre lies. */
export const WONDER_ART_MIDDLE = 0.58;

/**
 * The painted landmark, drawn right after the terrain and before every improvement, lens wash, yield
 * icon, resource medallion, border, unit and banner, so nothing it overhangs is ever hidden by it.
 * One in `solid` stands on the 3D board already. Under a lens it drops to a quiet wash of itself (the lens reads first), and a little under the Yields overlay.
 */
export function drawWonderArt(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, w: number, h: number, dpr: number, lens: string | undefined, yieldsOn = false, towns?: TownStamp, solid?: ReadonlySet<number>): void {
  const hexPx = HEX_SIZE * cam.zoom;
  if (isFar(hexPx)) return;
  const size = hexPx * WONDER_ART_SPAN;
  const shown: number[] = [];
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    if (!t.explored || !t.wonder || solid?.has(i)) continue;
    const { x, y } = at(i);
    if (x < -size || x > w + size || y < -size || y > h + size) continue;
    shown.push(i);
  }
  function at(i: number) {
    return worldToScreen(cam, w, h, centerX(i, view.width), centerY(i, view.width));
  }
  // A painting that reaches a neighbouring town is drawn on a scratch canvas and the town's shape cut out of it, so the
  // town stands in front of the wonder (the terrain cache drew the town before this layer).
  const reach = new Set(towns ? shown.flatMap((i) => neighbors(hexAt(i, view.width)).map((n) => tileIndex(n, view.width, view.height))) : []);
  const cityNear = view.cities.some((c) => reach.has(tileIndex(c.pos, view.width, view.height)));
  const target = cityNear ? scratch(ctx, w, h, dpr) : null;
  const g = target ?? ctx;
  g.save();
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  for (const i of shown) {
    const t = view.tiles[i], image = wonderImage(t.wonder!);
    if (!image.complete || !image.naturalWidth) continue;
    const { x, y } = at(i);
    g.globalAlpha = wonderArtAlpha(t.visible, lens, yieldsOn);
    g.drawImage(image, x - size / 2, y - size * WONDER_ART_MIDDLE, size, size);
  }
  if (target && towns) {
    g.globalAlpha = 1;
    g.globalCompositeOperation = 'destination-out';
    towns(target, (tile) => reach.has(tile));
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(target.canvas, 0, 0);
    ctx.restore();
  }
  g.restore();
}

/** Draws the towns on the tiles `near` accepts, opaque, onto a screen canvas with the CSS px transform set (`TerrainCache.stampTowns`). */
export type TownStamp = (g: CanvasRenderingContext2D, near: (tile: number) => boolean) => void;

/**
 * Runs `draw` (which sets its own transform) on a scratch canvas, cuts out the towns `near` accepts, and lays the result
 * on `ctx`: art drawn after the terrain cache (a landmark's painting) then stands behind the town beside it. Without a
 * canvas it draws straight onto `ctx`.
 */
export function drawBehindTowns(ctx: CanvasRenderingContext2D, w: number, h: number, dpr: number, towns: TownStamp, near: (tile: number) => boolean, draw: (g: CanvasRenderingContext2D) => void): void {
  const g = scratch(ctx, w, h, dpr);
  if (!g) { draw(ctx); return; }
  draw(g);
  g.save();
  g.setTransform(dpr, 0, 0, dpr, 0, 0);
  g.globalAlpha = 1;
  g.globalCompositeOperation = 'destination-out';
  towns(g, near);
  g.restore();
  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.drawImage(g.canvas, 0, 0);
  ctx.restore();
}

let scratchCanvas: HTMLCanvasElement | null = null;
/** A cleared canvas the size of the map's backing store, reused across frames. */
function scratch(ctx: CanvasRenderingContext2D, w: number, h: number, dpr: number): CanvasRenderingContext2D | null {
  if (typeof document === 'undefined') return null;
  const cw = ctx.canvas?.width || Math.round(w * dpr), ch = ctx.canvas?.height || Math.round(h * dpr);
  scratchCanvas ??= document.createElement('canvas');
  if (scratchCanvas.width !== cw || scratchCanvas.height !== ch) { scratchCanvas.width = cw; scratchCanvas.height = ch; }
  const g = scratchCanvas.getContext('2d');
  if (!g) return null;
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.globalCompositeOperation = 'source-over';
  g.globalAlpha = 1;
  g.clearRect(0, 0, cw, ch);
  return g;
}

export interface BadgeLayout { font: number; icon: number; width: number; height: number; /** Centre, relative to the hex centre (down is +). */ dy: number }

/** Where and how big the "+25% [yield]" badge is: a pill in the hex's upper half, scaled with the zoom. */
export function wonderBadgeLayout(hexPx: number, measure?: (text: string, font: number) => number): BadgeLayout {
  const font = Math.min(12, Math.max(10, hexPx * 0.29));
  // The text's real width when a canvas can measure it: the old estimate (0.6 em a character) ran "%" into the icon.
  const icon = Math.max(11, font * 1.05), text = measure ? measure(wonderBadgeText(), font) : font * 0.66 * wonderBadgeText().length;
  // Narrow enough to stay inside the hex at its height, so it never lands on a neighbour's yield icons.
  return { font, icon, width: font * 0.6 + text + font * 0.15 + icon, height: font * 1.5, dy: -hexPx * 0.38 };
}

type Cover = { x: number; y: number; w: number; h: number };

/**
 * The badge's centre for a wonder hex centred at `x, cy` (screen px): the top of the hex; else a little higher (clear of
 * a town beside it); else the bottom (left to the tile's yields while the Yields overlay is on); else its middle; slid
 * sideways (at most a quarter of the radius `r`) off a cover it grazes. `hard` covers (banners, towns) keep a visible gap
 * and are never given way to while any slot clears them; `soft` covers (resting unit counters) are avoided when possible.
 * `overUnit` says the chosen slot still meets a counter, so the pill is drawn above the units. When every slot touches a
 * hard cover (zoomed out, the pill is wider than its hex), the least covered one: the bonus never vanishes.
 * On the 3D table its places are `table`'s and no others: the middle of the hex lies on the wonder itself. Where one of its `towns` stands in
 * the way of the place over the top, the badge may slide by half its width, still touching the line over that top; sent to the foot by a town, it gets a `pin`.
 */
export function wonderBadgeAt(x: number, cy: number, r: number, L: BadgeLayout, yieldsOn: boolean, hard: readonly Cover[], soft: readonly Cover[] = [], table?: TableSlots): { x: number; y: number; overUnit: boolean; pin?: boolean } | undefined {
  const kept = table?.kept;
  // A visible gap from every cover, so a pill under a banner never reads as one of its rows.
  const pad = Math.max(4, r * 0.12);
  const grow = (c: Cover, by = pad) => ({ x: c.x - by, y: c.y - by, w: c.w + by * 2, h: c.h + by * 2 });
  const towns = (table?.towns ?? []).map((c) => grow(c, 5)), H = [...hard.map((c) => grow(c)), ...towns], S = soft.map((c) => grow(c));
  const area = (a: Cover, b: Cover) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
  const inTheWay = !!table && towns.some((c) => area(c, { x: x - L.width / 2, y: cy + table.over - L.height / 2, w: L.width, h: L.height }) > 0);
  const pinned = kept ? kept.pin : inTheWay && !table!.manned;
  const at = table && { over: table.over, under: pinned ? table.pinned : table.under };
  const slots = at ? kept ? [at[kept.place]] : table!.manned ? [at.under, at.over] : [at.over, at.under] : (yieldsOn ? [L.dy, L.dy * 1.5, 0] : [L.dy, -L.dy, L.dy * 1.5, 0]);
  const options = slots.map((dy) => {
    const y = cy + dy, top = y - L.height / 2;
    // A pill grazing a town or banner beside it slides a little away, staying on its own hex.
    const bx = x + (kept ? kept.aside : clusterShift(x, top, L.width, L.height, r, H, inTheWay ? L.width / 2 : undefined));
    const box = { x: bx - L.width / 2, y: top, w: L.width, h: L.height };
    return { x: bx, y, hard: H.reduce((sum, c) => sum + area(c, box), 0), soft: S.reduce((sum, c) => sum + area(c, box), 0) };
  });
  const pick = options.find((o) => o.hard === 0 && (o.soft === 0 || table?.manned))
    ?? options.filter((o) => o.hard === 0).sort((a, b) => a.soft - b.soft)[0]
    ?? [...options].sort((a, b) => a.hard - b.hard)[0];
  return pick && { x: pick.x, y: pick.y, overUnit: pick.soft > 0, pin: (pinned && pick.y !== cy + table!.over) || undefined };
}

/** A tile's box on the screen of the 3D table, and the part of it a wonder's picture fills: the corners of the hex are plain ground. */
function hexBoxes(view: PlayerView, cam: Camera, w: number, h: number, tile: number): { rect: Cover; picture: Cover } {
  const rim = Array.from({ length: 6 }, (_, k) => worldToScreen(cam, w, h, centerX(tile, view.width) + HEX_SIZE * Math.sin(k * Math.PI / 3), centerY(tile, view.width) + HEX_SIZE * Math.cos(k * Math.PI / 3)));
  const x = Math.min(...rim.map((p) => p.x)), y = Math.min(...rim.map((p) => p.y)), rw = Math.max(...rim.map((p) => p.x)) - x, rh = Math.max(...rim.map((p) => p.y)) - y;
  return { rect: { x, y, w: rw, h: rh }, picture: { x: x + rw * 0.1, y: y + rh * 0.15, w: rw * 0.8, h: rh * 0.7 } };
}
const offScreen = (r: Cover, w: number, h: number) => r.x + r.w < -200 || r.x > w + 200 || r.y + r.h < -200 || r.y > h + 200;

/** Each built wonder that stands `solid` in view on the 3D table, for the towns' plates to leave in sight where they can. */
export const builtBoxes = (view: PlayerView, cam: Camera, w: number, h: number, solid: ReadonlySet<number>): Cover[] =>
  [...solid].map((tile) => hexBoxes(view, cam, w, h, tile)).filter((b) => !offScreen(b.rect, w, h)).map((b) => b.picture);

/** Each natural wonder in view on the 3D table, and its badge, for the towns' plates to keep clear of. */
export function wonderBoxes(view: PlayerView, cam: Camera, w: number, h: number): PieceBox[] {
  const { width, height } = wonderBadgeLayout(HEX_SIZE * cam.zoom);
  return view.tiles.flatMap((t, i) => {
    if (!t.explored || !t.wonder) return [];
    const { rect, picture } = hexBoxes(view, cam, w, h, i);
    if (offScreen(rect, w, h)) return [];
    const pos = hexAt(i, view.width), middle = worldToScreen(cam, w, h, centerX(i, view.width), centerY(i, view.width));
    const slots = tableBadgeSlots(view, cam, w, h, i, middle.y, height), label = { x: middle.x - width / 2, y: middle.y + (slots.manned ? slots.under : slots.over) - height / 2, w: width, h: height };
    return [{ pos, badge: picture, rect }, { pos, badge: label, rect: label }];
  });
}

/** As high as each wonder reaches over level ground on the 3D table with its trees, or a little more, in world units (its shape: `assets/tabletop/wonders/high.u16`). */
export const WONDER_HIGH: Record<Wonder, number> = {
  Uluru: 14, GrandCanyon: 5, VictoriaFalls: 18, MountFuji: 53, GiantsCauseway: 18, IguazuFalls: 18, HaLongBay: 32, GreatBarrierReef: 4,
};

/** Where the badge may stand on the 3D table, by how far its middle is from the hex's: clear over the wonder's top, or on the near edge of its hex, at its foot. While a piece stands there (`manned`) the foot comes first, whatever units are about. `kept` is the place it had, and how far to the side of its hex's middle. `towns`: what the towns about it cover. `pinned`: `under`, low enough for a pin to show. */
interface TableSlots { over: number; under: number; pinned: number; manned: boolean; kept?: BadgeSpot; towns?: readonly Cover[] }
/** Where a wonder's badge stands on the 3D table: which of its two places, how many px to the side, and whether with a pin. */
export interface BadgeSpot { place: 'over' | 'under'; aside: number; pin?: boolean }
/** How much of a badge's pin shows, in px. */
const PIN = 9;
function tableBadgeSlots(view: PlayerView, cam: Camera, w: number, h: number, tile: number, cy: number, height: number): TableSlots & { foot: { x: number; y: number } } {
  const corners = Array.from({ length: 6 }, (_, k) => worldToScreen(cam, w, h, centerX(tile, view.width) + HEX_SIZE * Math.sin(k * Math.PI / 3), centerY(tile, view.width) + HEX_SIZE * Math.cos(k * Math.PI / 3)).y);
  // From level ground: the ground at the middle of Mount Fuji's hex is its peak.
  const high = (rise: number) => cam.table!.board.at(cam, w, h, centerX(tile, view.width), centerY(tile, view.width), LEVEL_GROUND + rise), middle = high(0);
  const top = high(WONDER_HIGH[view.tiles[tile].wonder!]).y;
  const over = Math.min(...corners, top) - 2 - height / 2 - cy, under = Math.max(...corners) - cy;
  // `foot`: where the pin starts, under the wonder's middle and as near its foot as shows some of the pin over the badge.
  const deep = (cy + under - middle.y) / 2, foot = { x: middle.x, y: Math.max(middle.y - deep, Math.min(middle.y + deep, cy + under - height / 2 - PIN)) };
  // Seen low and from far the hex is too flat for the pin to show, and a badge with one stands a little lower.
  return { over, under, pinned: Math.max(under, foot.y + PIN + height / 2 - cy), foot, manned: view.units.some((u) => tileIndex(u.pos, view.width, view.height) === tile) };
}

/**
 * The bonus on the tile itself, unless it is `folded` into the tile's yield icons (Yields on, room for it, no unit on the
 * cluster: `foldedBonuses`): "+25% [Science icon]" in a parchment pill (zoomed out, the mark gains a
 * pip in the yield's colour). It draws above the lens tint and the yield icons, under units and banners,
 * and steps to the bottom slot when a banner or a town covers the top (never with the Yields overlay on, where the tile's
 * own yields sit at the bottom), then to the middle. `spots` holds the badges' places on the 3D table: while the view `moves`,
 * each stays at its own, whatever comes over it. `towns`: what each town covers there.
 */
export function drawWonderBadges(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, w: number, h: number, dpr: number, yieldsOn: boolean, covers: readonly Cover[], units: readonly Cover[] = [], folded: ReadonlySet<number> = new Set(), spots?: Map<number, BadgeSpot>, moves = false, towns: readonly Cover[] = []): () => void {
  const hexPx = HEX_SIZE * cam.zoom;
  const far = isFar(hexPx);
  const later: (() => void)[] = [];
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  const L = wonderBadgeLayout(hexPx, (text, font) => { ctx.font = `700 ${font}px ${FONTS.atlas.sans}`; return ctx.measureText(text).width; });
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    if (!t.explored || !t.wonder) continue;
    // Folded into the tile's yield icons (yieldIcons.ts foldedBonuses): no pill.
    if (!far && folded.has(i)) continue;
    const { x, y: cy } = worldToScreen(cam, w, h, centerX(i, view.width), centerY(i, view.width));
    if (x < -90 || x > w + 90 || cy < -90 || cy > h + 90) continue;
    const kind = WONDER_INFO[t.wonder].yield;
    const alpha = t.visible ? 1 : 0.78;
    ctx.globalAlpha = alpha;
    if (far) {
      drawFarWonder(ctx, x, cy);
      ctx.beginPath(); ctx.arc(x + 7, cy - 7, 3.6, 0, Math.PI * 2);
      ctx.fillStyle = YIELD_FILL[kind]; ctx.fill();
      ctx.lineWidth = 1.2; ctx.strokeStyle = ATLAS.tone.vellum; ctx.stroke();
      continue;
    }
    const slots = cam.table ? tableBadgeSlots(view, cam, w, h, i, cy, L.height) : undefined;
    const at = wonderBadgeAt(x, cy, hexPx, L, yieldsOn, covers, units, slots && { ...slots, towns, kept: moves ? spots?.get(i) : undefined });
    if (!at) continue;
    if (slots) spots?.set(i, { place: at.y === cy + slots.over ? 'over' : 'under', aside: at.x - x, pin: at.pin });
    // Sent to the foot by a town, it lies half in the next hex: a short pin says which is its own.
    if (slots && at.pin) drawPlateStem(ctx, { from: slots.foot, to: at }, 'atlas');
    // A pill a resting counter would cover is drawn after the units (still under the banners), so it stays readable.
    if (at.overUnit) later.push(() => drawPill(ctx, at.x, at.y, L, kind, alpha, dpr));
    else drawPill(ctx, at.x, at.y, L, kind, alpha, dpr);
  }
  ctx.restore();
  return () => { for (const f of later) f(); };
}

function drawPill(ctx: CanvasRenderingContext2D, x: number, y: number, L: BadgeLayout, kind: keyof typeof YIELD_FILL, alpha: number, dpr: number) {
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.globalAlpha = alpha;
  ctx.textAlign = 'left'; ctx.textBaseline = 'middle';
  const left = x - L.width / 2, top = y - L.height / 2;
  ctx.beginPath(); ctx.roundRect(left, top, L.width, L.height, L.height / 2);
  ctx.fillStyle = 'rgba(247, 241, 227, 0.95)'; ctx.fill();
  ctx.lineWidth = ATLAS.pen.thin; ctx.strokeStyle = '#564932'; ctx.stroke();
  ctx.font = `700 ${L.font}px ${FONTS.atlas.sans}`;
  ctx.fillStyle = '#2b2419';
  ctx.fillText(wonderBadgeText(), left + L.font * 0.3, y + L.font * 0.04);
  const icon = tintedIcon(`yield-${kind}`, YIELD_FILL[kind], Math.round(L.icon * dpr));
  if (icon) ctx.drawImage(icon, left + L.width - L.icon - L.font * 0.3, y - L.icon / 2, L.icon, L.icon);
  ctx.restore();
}
