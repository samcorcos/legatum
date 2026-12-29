// What stands upright over the pieces of the 3D table: one badge for each unit and one plate for each town. A piece is a
// painted miniature, so its badge alone has to say what it is, whose, how hurt and how seasoned.
import { unitClass, unitIconName } from '../data';
import { isColoniaFounder } from '../goalCities';
import { hexEq, hexToPixel, tileIndex } from '../hex';
import { rankLevel } from '../rankInsignia';
import type { BuildingKind, Faction, Hex, PlayerView, UnitKind, UnitView } from '../types';
import type { LookId } from '../brand/look';
import { CITY_TIERS } from './cityArt';
import type { TownLook } from './cityOrigin';
import type { Rect } from './compass';
import { AIR_BEHIND, AIR_BESIDE, BESIDE_AIR, HEX_SIZE, isFar, pieceOffset, sealRadius, townStack } from './grid';
import { ELEPHANT_ASIDE, elephantWithGear, isRigid, unitPiece } from './unitModel';
import { TOKEN_INK } from './sprites';
import { ATLAS, mapPlayerColor } from './style';
import { drawUnitStandard, standardBox, type UnitStandard } from './unitStandard';
import { worldToScreen, type Camera, type Point } from './view';

/** The tallest piece, the War Elephant: the helmet of the man in its howdah. */
const TALLEST = 50;
/** Its stone, and how far out its two men reach at each height. They go round with the piece and the table, so a badge clears them on every side. */
const TALLEST_BASE = 20, TALLEST_MEN = [[8.5, 50], [10.5, 45], [10.5, 33]] as const;
/** The body of an aircraft on its rod: `pieceSpot` knows one by this. Then how far out its cabin and fins, and its nose, tail and wingtips, reach at each height. */
const AIRCRAFT = 41, AIRCRAFT_REACH = [[9, 31.5], [19, 30.5], [20, 25]] as const;

/** A bridge lifts a piece this high at most (`BANK` + `OVER` in crates/render/src/board). Always counted, so that no badge jumps on the way over. */
const BRIDGE = 7.3;
/** How far the tallest landmarks lift a piece off the ground (`place` in their packs). Every other landmark and natural wonder lifts it less than 2. */
const LIFT: Partial<Record<BuildingKind, number>> = { MaribDam: 14.5, HighlandParkFordPlant: 12.2, SuezCanal: 4.4, GrandCanal: 3.3 };

/** The tile a piece is drawn on: `home` while it moves, else its own. */
const tileOf = (view: PlayerView, u: UnitView, home: number) => view.tiles[home >= 0 ? home : tileIndex(u.pos, view.width, view.height)];

/** How tall a unit's piece stands, in world units: its head, not the tip of its spear (the packs' `high`). On the water every unit is a ship.
 * `home` is the tile it is drawn on while it moves, which is not yet the one it is going to. */
export function pieceHeight(view: PlayerView, u: UnitView, faction: Faction | undefined, home = -1): number {
  const kind = u.kind as UnitKind;
  const tile = tileOf(view, u, home);
  if (tile?.terrain === 'Coast') return 17;
  // The man who serves it stands taller than the gun.
  if (kind === 'FieldCannon') return 40;
  if (kind === 'Knight' && faction === 'India') return TALLEST + (tile?.landmark ? LIFT[tile.landmark.building] ?? 2 : tile?.wonder ? 2 : 0);
  return unitClass(kind) === 'Air' || kind === 'CombatDrone' ? AIRCRAFT : isRigid(kind, faction) ? 27 : 46;
}
/** Where a shot leaves a unit's weapon, in world units: ahead of the piece's middle, to the right of it, and over the ground. The point of the shot
 *  starts there, or its feathers where `tail` says so. */
interface ShotStart { reach: number; side: number; high: number; tail: boolean }
const from = (reach: number, side: number, high: number, tail = false): ShotStart => ({ reach, side, high, tail });
/** Measured on the packs in `assets/tabletop/`, 0.35 of the way through their strike: the end of the barrel, of the tubes, or of the crossbow.
 *  tableMarks.test.ts holds these rows against the packs, and prints the place to put here when a model has changed. */
const SHOT_START: Partial<Record<UnitKind, ShotStart>> = {
  Crossbowman: from(22, 7, 35), Arquebusier: from(26, 1, 34.5), FieldCannon: from(24, 0, 14.5), Howitzer: from(27, 0, 25.5), Artillery: from(25, 0, 23),
  MainBattleTank: from(26, 0, 11.5), AutonomousArmour: from(20, 0, 13),
  RocketArtillery: from(-6, 0, 21.5), HunterKiller: from(11, 0, 21.3),
};
/** The point of the arrow on the Chariot: its archer stands behind the horses, on the right. */
const CHARIOT_SHOT = from(-1, 2, 27);
/** The Keshig (the Mongols' Cataphract) shoots over his horse's head: it is the `tail` of his arrow that leaves his bow hand, or the feathers would hang in the mane. */
const KESHIG_SHOT = from(15, -3, 38.5, true);
/** `home` as in `pieceHeight`. A ship, and any other piece, shoots from in front of its middle. */
export function shotStart(view: PlayerView, u: UnitView, faction: Faction | undefined, home = -1): ShotStart {
  const kind = u.kind as UnitKind, own = kind === 'Archer' && faction === 'Egypt' ? CHARIOT_SHOT : kind === 'Cataphract' && faction === 'Mongols' ? KESHIG_SHOT : SHOT_START[kind];
  return own && tileOf(view, u, home)?.terrain !== 'Coast' ? own : from(14, 0, pieceHeight(view, u, faction, home) * 0.6);
}
/** Where on the ground that is for a piece that stands at `stand` and shoots from the hex `from` at `to`. It faces along that line wherever it
 *  stands in its hex, beside a partner or before a town, so its weapon is turned that way too and not from `stand` to the mark. */
export function weaponSpot(stand: Point, { from, to }: { from: Point; to: Point }, { reach, side }: Pick<ShotStart, 'reach' | 'side'>): Point {
  const far = Math.hypot(to.x - from.x, to.y - from.y) || 1, dx = (to.x - from.x) / far, dy = (to.y - from.y) / far;
  return { x: stand.x + dx * reach - dy * side, y: stand.y + dy * reach + dx * side };
}
/** Half the width of a piece's base, in world units. */
const PIECE_BASE = 12;
/** Which row of the two tables below each age has, Ancient first. */
const TOWN_ROW = [0, 0, 0, 0, 1, 1, 2, 3, 4] as const;
/** How far a solid town goes from the middle of its hex, by age, then size (smallest first), open and with Walls (`REACH` in crates/render/src/board/towns.rs). */
export const TOWN_REACH: readonly (readonly (readonly [number, number])[])[] = [
  [[22, 29], [28, 35], [38, 44], [47, 51]],
  [[22, 29], [28, 35], [38, 44], [49, 53]],
  [[22, 29], [28, 35], [40, 46], [51, 55]],
  [[22, 29], [28, 35], [41, 47], [54, 57]],
  [[22, 29], [28, 35], [42, 48], [57, 60]],
];
/** How high its tallest roof is, the same way. */
const TOWN_HIGH = [[7, 7, 9, 11], [10, 13, 18, 22], [10, 18, 30, 46], [10, 22, 40, 62], [10, 24, 44, 69]] as const;
/** How high the houses at its edge are, in every age, and the share of its reach within which its tallest buildings stand. From there the roofs fall off to the edge. */
const HOUSE = 7, CORE = 0.35;
const townRow = (age: number) => TOWN_ROW[Math.max(0, Math.min(TOWN_ROW.length - 1, age))]!;
/** How far this town goes from the middle of its hex. */
export const townReach = ({ age, size, walled }: TownLook) => TOWN_REACH[townRow(age)]![CITY_TIERS.indexOf(size)]![walled ? 1 : 0];
/** Half the width of the standing picture of a remembered town, and how high it is. */
const PICTURE = { half: 22, high: 34 };

/** The room under a badge for the end of its cloth, kept free on every unit, so that it never covers a head and the badge never jumps. */
const HEM_ROOM = 7;

/** In steps of half a pixel: each size is a picture of its own, and a zoom that painted a new one every frame left thousands for the browser to clear away in one long stop. */
export const badgeRadius = (hexPx: number) => Math.round(Math.max(8, Math.min(13, hexPx * 0.26)) * 2) / 2;

/** Where a piece posed at a world point shows, and where its badge goes: clear of its head, and of the whole piece from straight above. */
export function pieceSpot(cam: Camera, w: number, h: number, posed: Point, high: number): { foot: Point; front: Point; badge: Point } {
  const at = cam.table!.board.stand(cam, w, h, posed);
  const r = badgeRadius(HEX_SIZE * cam.zoom);
  const foot = worldToScreen(cam, w, h, at.x, at.y), head = worldToScreen(cam, w, h, at.x, at.y, high);
  if (high >= TALLEST) head.y = topOf(cam, w, h, at, Math.max(cam.table!.board.under(at.x, at.y, TALLEST_BASE), BRIDGE) + high - TALLEST, TALLEST_MEN);
  if (high === AIRCRAFT) head.y = topOf(cam, w, h, at, cam.table!.board.under(at.x, at.y, TALLEST_BASE), AIRCRAFT_REACH);
  const base = PIECE_BASE * cam.zoom * Math.sin(cam.table!.lean * Math.PI / 180);
  return { foot, front: { x: foot.x, y: foot.y + base }, badge: { x: head.x, y: Math.min(head.y - r - HEM_ROOM, foot.y - base - r) } };
}

/** The highest point on the screen that a piece can reach, whichever way it is turned: `reach` says how far out it comes at each height over `stone`. */
function topOf(cam: Camera, w: number, h: number, at: Point, stone: number, reach: readonly (readonly [number, number])[]): number {
  const board = cam.table!.board;
  let top = Infinity;
  for (const [out, high] of reach) for (let k = 0; k < 24; k++) {
    const a = k * Math.PI / 12;
    top = Math.min(top, board.at(cam, w, h, at.x + out * Math.cos(a), at.y + out * Math.sin(a), stone + high).y);
  }
  return top;
}

/** The most a piece reaches over its tile with its badge and the longest cloth: in the middle of the screen, or from above at its top edge. */
export function pieceRise(cam: Camera, w: number, h: number): number {
  const top = standardBox(badgeRadius(HEX_SIZE * cam.zoom), 6).top;
  return Math.max(...[h / 2, 0].map((y) => {
    const { foot, badge } = pieceSpot(cam, w, h, cam.table!.board.level(cam, w, h, w / 2, y), TALLEST);
    return foot.y - badge.y - top;
  }));
}

/**
 * The badge: a small standard in its owner's color with the unit's own icon, never one shared by its class, so that an upgrade shows.
 */
export function drawPieceBadge(ctx: CanvasRenderingContext2D, u: UnitView, at: Point, r: number, dpr: number, faction: Faction | undefined, marks: Pick<UnitStandard, 'doomed' | 'order' | 'left'> = {}): void {
  const barbarian = u.owner === 255;
  drawUnitStandard(ctx, {
    symbol: unitIconName(u.kind as UnitKind, faction),
    color: barbarian ? ATLAS.barb.ink : mapPlayerColor(u.owner), barbarian, military: u.military, rank: pieceRank(u, faction), hp: u.hp, ...marks,
  }, at, r, dpr);
}
export const pieceRank = (u: UnitView, faction: Faction | undefined) => u.military ? rankLevel(u.level ?? 0, faction) : null;
/** The mark on a unit's left: a padlock while a rule holds it, else the laurel of a veteran who can found your Colonia Victrix. */
export const leftMark = (view: Pick<PlayerView, 'actions'>, u: UnitView) => u.occupation_lock != null ? 'mark-lock' : isColoniaFounder(view, u.id) ? 'goal-colonia' : null;
/** Everything the badge covers, with the small cloths it has: for clicks and for what must keep clear of it. */
export function badgeRect(at: Point, r: number, u: UnitView, faction: Faction | undefined, order: boolean, onLeft: boolean): Rect {
  const { half, top, bottom, side } = standardBox(r, pieceRank(u, faction)), left = half + (onLeft ? side : 2), right = half + (order ? side : 2);
  return { x: at.x - left, y: at.y + top - 1, w: left + right, h: bottom - top + 2 };
}

/** Takes the flat pictures (built wonders, remembered towns) off every solid piece, which stands on the board under them. */
export function uncoverPieces(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, w: number, h: number, dpr: number, posed: ReadonlyMap<number, Point & { home?: number }>, factions: ReadonlyMap<number, Faction>): void {
  ctx.save();
  ctx.globalCompositeOperation = 'destination-out';
  for (const u of view.units) {
    const at = posed.get(u.id);
    if (!at) continue;
    const { foot, front, badge } = pieceSpot(cam, w, h, at, pieceHeight(view, u, factions.get(u.owner), at.home));
    // Out to a gun's trail or a spear's point.
    const rx = 1.7 * PIECE_BASE * cam.zoom, ry = 0.62 * (front.y - badge.y), y = (front.y + badge.y) / 2;
    if (foot.x < -rx || foot.x > w + rx || y < -ry || y > h + ry) continue;
    ctx.setTransform(dpr * rx, 0, 0, dpr * ry, dpr * foot.x, dpr * y);
    const soft = ctx.createRadialGradient(0, 0, 0, 0, 0, 1);
    soft.addColorStop(0, '#000');
    soft.addColorStop(0.75, '#000');
    soft.addColorStop(1, 'transparent');
    ctx.fillStyle = soft;
    ctx.beginPath();
    ctx.arc(0, 0, 1, 0, 2 * Math.PI);
    ctx.fill();
  }
  ctx.restore();
}

/** As far apart as two badges with a mark on each side need to be at their smallest, which they are beside a seal. */
const BADGES_APART = 32;
/** How far the alarm of a seal reaches from its middle, its rim and the outline of a selected badge with it. */
const ALARM = 15;
/** Zoomed out a city's own seal fills its hex, so the badges of units in it stand at the lower right of the seal, whose middle is `p`, and that of the aircraft shown over it at the lower left.
 *  Under siege (`alarm`) the aircraft's stands farther out, because the seal's alarm may hang there (`alarmBy`). */
export const bySeal = (p: Point, hexPx: number, air = false, alarm = false): Point => {
  const r = sealRadius(hexPx);
  return { x: p.x + (air && alarm ? -r * 0.85 - ALARM - BADGES_APART / 2 : r * 0.8 + 3 - (air ? BADGES_APART : 0)), y: p.y + r * 0.7 + 3 };
};

/** Where each unit's badge stands with everyone at rest, and that of the `plane` shown over its city: what a town's plate or name keeps clear of. `alarm` as in `bySeal`, for the `plane`. */
export function restingBadges(view: PlayerView, cam: Camera, w: number, h: number, factions: ReadonlyMap<number, Faction>, stacks: ReadonlyMap<string, { sorted: readonly UnitView[] }>, held: number | null = null, plane: UnitView | null = null, alarm = false): PieceBox[] {
  const hexPx = HEX_SIZE * cam.zoom, r = badgeRadius(hexPx);
  const towns = new Set(view.cities.map((c) => `${c.pos.q},${c.pos.r}`));
  const out: PieceBox[] = [];
  const box = (u: UnitView, key: string, slot: number | null) => {
    const at = hexToPixel(u.pos, HEX_SIZE);
    if (slot !== null) { const o = (towns.has(key) ? townStack : pieceOffset)(slot); at.x += o.x; at.y += o.y; }
    if (slot === null && u.kind === 'Knight' && elephantWithGear(view, unitPiece(view, u), tileIndex(u.pos, view.width, view.height))) { at.x += ELEPHANT_ASIDE.x; at.y += ELEPHANT_ASIDE.y; }
    const spot = pieceSpot(cam, w, h, at, pieceHeight(view, u, factions.get(u.owner)));
    if (towns.has(key) && isFar(hexPx)) { const p = hexToPixel(u.pos, HEX_SIZE); spot.badge = bySeal(worldToScreen(cam, w, h, p.x, p.y), hexPx, u === plane, alarm); }
    if (spot.foot.x < -100 || spot.foot.x > w + 100 || spot.foot.y < -100 || spot.foot.y > h + 200) return;
    // Your own units always keep the room for an order, so that no plate moves when you give one.
    const badge = badgeRect(spot.badge, r, u, factions.get(u.owner), u.owner === view.me, !!leftMark(view, u)), half = PIECE_BASE * cam.zoom, x = Math.min(badge.x, spot.foot.x - half);
    out.push({ pos: u.pos, held: u.id === held, badge, rect: { x, y: badge.y, w: Math.max(badge.x + badge.w, spot.foot.x + half) - x, h: spot.front.y - badge.y } });
  };
  const over = plane && `${plane.pos.q},${plane.pos.r}`, beside = over ? stacks.get(over)?.sorted.length ?? 0 : 0;
  for (const [key, { sorted }] of stacks) sorted.forEach((u, i) => box(u, key, sorted.length > 1 ? i : key === over ? BESIDE_AIR : null));
  if (plane && over) box(plane, over, beside > 1 ? AIR_BEHIND : beside ? AIR_BESIDE : null);
  return out;
}

/**
 * Where a plate may lie. The rule is right over its town, `push`ed along by a share of what still touches it, and in a crowd cut
 * down to a smaller `form`. Anywhere else is an exception, `lift` px off, and has a stem to its town.
 */
export interface PlateSide { side: 'above' | 'below' | 'beside'; push: number; lift: number; form: number }
const OVER = [0, 0.35, -0.35, 0.7, -0.7, 1, -1].map((push) => ({ side: 'above', push, lift: 0 }) as const);
const AWAY = [0, 22, 44, 66, 88, 110, 132].flatMap((lift) => [...[0, 0.7, -0.7, 1.4, -1.4].flatMap((push) => [...(lift ? [{ side: 'above', push, lift } as const] : []), { side: 'below', push, lift } as const]),
  { side: 'beside', push: 1, lift }, { side: 'beside', push: -1, lift }] as const);
/** How far off its town and garrison a plate may lie that need not show, how much a plate may hide before it goes without, and what it costs to lie on a badge, a panel or a plate. */
const FARTHEST = 50, HIDDEN = 1, COVERS = 2;
/** How much less another place must hide for a plate to change to it once the view rests. */
const CLEARLY = 0.3;
/** As far as this, in px, a plate at rest may lie over the edge of something, and up to half of it under a panel, unless its town asks for something. */
const GRAZE = 4;
/** As near as this, in px, to another town, a plate that stands off seems to name that one. */
const NAMES = 12;
/** The town a plate names on the screen, with the `tower` that rises over its houses, and the room the plate needs: whole with its bars first, then in each form it may shrink to. One that need not show (`must`) goes without a plate where there is no room near its town. One that must stays whole while it can, and shrinks or goes only for want of any other place. One that `asks` for something comes out from under a panel in full, and one under attack (`alarm`) makes way for no other plate. */
export interface PlateRoom { id: number; pos: Hex; town: Rect; tower?: Rect | null; forms: readonly { w: number; h: number }[]; must: boolean; asks?: boolean; alarm?: boolean }
/** What a plate keeps clear of: a unit's piece with its badge, or a natural wonder with its. The whole piece counts as much as a badge while the player has it in hand (`held`). */
export interface PieceBox { pos: Hex; rect: Rect; badge: Rect; held?: boolean }
const GAP = 3;
const shared = (a: Rect, b: Rect) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));
const part = (a: Rect, b: Rect) => shared(a, b) / (b.w * b.h);
const apart = (a: Rect, b: Rect) => Math.hypot(Math.max(b.x - a.x - a.w, a.x - b.x - b.w, 0), Math.max(b.y - a.y - a.h, a.y - b.y - b.h, 0));
/** Whose plates make way: the ones that need not show for all, and all for a city under attack. */
const weight = (r: PlateRoom) => r.alarm ? 2 : r.must ? 1 : 0;

/**
 * Puts each town's plate against its own town, over the top of its skyline, and out of the way: no plate covers a unit's badge, a natural wonder or another
 * plate while there is anywhere else to go, and none that stands off lies by another town, which it would seem to name. The first in `rooms` choose first, so give the plates that must show first, and of those the ones that matter most. `sides`
 * remembers the choice. While the view `moves`, a plate goes along with its town and changes neither its side nor its form, whatever it passes over;
 * once the view `rests`, it changes to one that is better by a clear margin, or that brings it closer or shows more of it; and then, the view
 * lying `still`, it stays there until something comes to lie under it. A
 * plate keeps out from under the `panels` too, unless its town is under one. Of the places just as near its town it takes one that hides
 * none of the `built` wonders, but it lies over one sooner than over anything else.
 */
export function placePlates(rooms: readonly PlateRoom[], units: readonly PieceBox[], sides: Map<number, PlateSide | null>, panels: readonly Rect[] = [], motion: 'moves' | 'rests' | 'still' = 'rests', built: readonly Rect[] = []): Map<number, Rect & { form: number }> {
  const placed = new Map<number, Rect & { form: number }>();
  const around = rooms.map(({ pos, town, tower }) => {
    // Its towers are one more piece that stands in the town.
    const garrison = [...units.filter((u) => hexEq(u.pos, pos)).map((u) => u.rect), ...(tower ? [tower] : [])];
    return { garrison, top: Math.min(town.y, ...garrison.map((r) => r.y)), bottom: Math.max(town.y + town.h, ...garrison.map((r) => r.y + r.h)) };
  });
  const put = (i: number, s: PlateSide): Rect & { form: number } => {
    const { town, forms } = rooms[i]!, { top, bottom } = around[i]!, form = Math.min(s.form, forms.length - 1), size = forms[form]!, gap = GAP + s.lift;
    if (s.side === 'beside') return { x: s.push > 0 ? town.x + town.w + gap : town.x - gap - size.w, y: town.y + town.h / 2 - size.h / 2, ...size, form };
    // Even pushed to one side it still touches its town.
    const push = Math.max(0, size.w / 2 - town.w / 4);
    return { x: town.x + town.w / 2 + s.push * push - size.w / 2, y: s.side === 'above' ? top - gap - size.h : bottom + gap, ...size, form };
  };
  // One that comes back into view chooses anew.
  for (const id of sides.keys()) if (!rooms.some((r) => r.id === id)) sides.delete(id);
  // They are where they were until one moves.
  rooms.forEach(({ id }, i) => { const side = sides.get(id); if (side) placed.set(id, put(i, side)); });
  // Twice, so the first plates placed also make way for the last.
  for (const i of [...rooms.keys(), ...rooms.keys()]) {
    const { id, pos, town, forms, must, asks } = rooms[i]!, { garrison, top, bottom } = around[i]!, { w, h } = forms[0]!, mine = weight(rooms[i]!), calm = must && forms.length > 1;
    const far = AWAY[AWAY.length - 1].lift + GAP, at = (s: PlateSide) => put(i, s);
    const reach = { x: town.x - far - w, y: top - far - h, w: town.w + 2 * (far + w), h: bottom - top + 2 * (far + h) };
    const near = units.filter((u) => shared(reach, u.rect) > 0);
    // One that must show does not make way for one that need not, which comes after it and goes elsewhere.
    const plates = rooms.flatMap((o) => { const p = o.id !== id && weight(o) >= mine ? placed.get(o.id) : undefined; return p && shared(reach, p) > 0 ? [p] : []; });
    const alarms = rooms.flatMap((o) => { const p = weight(o) > mine && mine ? placed.get(o.id) : undefined; return p ? [p] : []; });
    const towns = rooms.flatMap((o) => o.id === id ? [] : o.tower ? [o.town, o.tower] : [o.town]).filter((t) => shared(reach, t) > 0);
    const over = panels.some((p) => part(p, town) > 0.75) ? [] : panels.filter((p) => shared(reach, p) > 0);
    /** How much the plate hides with `room` round it, by the share of each piece and town under it. A badge, a panel or a plate under it counts for more than all the rest. Past `enough` it stops counting. */
    const cost = (side: PlateSide, room = 0, enough = Infinity) => {
      const r = at(side), size = r.w * r.h;
      const wide = { x: r.x - room, y: r.y - room, w: r.w + 2 * room, h: r.h + 2 * room };
      const away = apart(r, { ...town, y: top, h: bottom - top }), long = away / FARTHEST;
      if (long > 1 && !must || side.lift && towns.some((t) => apart(r, t) < Math.min(away, NAMES))) return Infinity;
      // A plate a little over something beside its town beats a clear one far off.
      let sum = 0.2 * long ** 2;
      for (const u of near) sum += part(wide, u.rect) + (shared(wide, u.held ? u.rect : u.badge) > 0 ? 2 + part(wide, u.badge) : 0);
      if (sum > enough) return sum;
      for (const p of plates) if (shared(wide, p) > 0) sum += 2 + 3 * shared(wide, p) / size;
      for (const p of over) if (shared(asks ? r : wide, p) > (room < 0 && !asks ? wide.w * wide.h / 2 : 0)) sum += 2 + 4 * shared(wide, p) / size;
      for (const t of towns) sum += part(wide, t);
      if (sum > enough) return sum;
      const stem = plateStem(town, r, garrison);
      // Behind another plate its stem would seem to lead there.
      if (stem) for (const p of plates) if (leaves(stem, p) !== null) sum += 1.5;
      if (stem) for (const u of near) if (!hexEq(u.pos, pos) && leaves(stem, u.badge) !== null) sum += 0.3;
      return sum;
    };
    const wonders = built.filter((r) => shared(reach, r) > 0), hidden = (side: PlateSide) => Math.max(0, ...wonders.map((r) => part(at(side), r)));
    // Right over the town first, then cut to its name, then its name off to one side, and last its mark and first letter.
    const all = forms.flatMap((_, form) => {
      const close = OVER.map((s) => ({ ...s, form })), away = AWAY.map((s) => ({ ...s, form }));
      return form === 0 && forms.length > 1 && !must ? [close] : [close, away];
    });
    // One that must show is cut down only when nothing else is left.
    const groups = must ? all.slice(0, 2) : all;
    const kept = sides.get(id), rank = kept && (!must || !kept.form) ? groups.findIndex((g) => g.some((s) => s.form === kept.form && s.side === kept.side && !s.lift === !kept.lift)) : groups.length;
    if (motion === 'moves' && (kept || kept === null && (!must || calm))) continue;
    let side: PlateSide | undefined;
    if (kept && motion === 'still' && cost(kept, -GRAZE) < 0.3 && hidden(kept) < 0.2) side = kept;
    // Back to a closer or a fuller plate as soon as one fits, so that a view shows the same plates whichever way it was reached.
    if (!side) for (const [i, group] of groups.entries()) {
      const holds = kept && i === rank && cost(kept) < 0.12;
      if (holds && hidden(kept) < 0.2) { side = kept; break; }
      side = wonders.length ? group.find((s) => hidden(s) < 0.1 && cost(s, 0, 0.04) < 0.04) : undefined;
      side ??= holds ? kept : group.find((s) => cost(s, 0, 0.04) < 0.04);
      // A little of a neighbour's piece or town under a plate is better than a plate cut short or sent away.
      side ??= group.find((s) => cost(s, 0, 0.25) < 0.25);
      if (side) break;
    }
    // One that went without comes back, while the view lies still, only to a clear place.
    if (!side && (must || kept !== null || motion === 'rests')) {
      const least = ([first, ...others]: PlateSide[]) => {
        let best = { s: first!, c: cost(first!) + 0.1 * hidden(first!) };
        for (const s of others) { const c = cost(s, 0, best.c) + 0.1 * hidden(s); if (c < best.c - 0.02) best = { s, c }; }
        return best;
      };
      let best = least(groups.flat());
      if (calm) for (let cut = 2; best.c >= COVERS && cut < all.length; cut += 2) { const less = least(all.slice(cut, cut + 2).flat()); if (less.c < best.c) best = less; }
      if (calm && motion !== 'moves' ? !alarms.some((p) => part(at(best.s), p) > 0) : must || best.c < HIDDEN) side = best.s;
    }
    if (kept && side && motion !== 'moves') {
      const bad = (s: PlateSide, room = 0) => cost(s, room) + hidden(s);
      const over = (s: PlateSide) => s.side === 'above' && !s.lift;
      const nearer = side.form < kept.form || side.form === kept.form && (!side.lift && !!kept.lift || over(side) && !over(kept));
      if (!nearer && bad(kept, -GRAZE) - bad(side) < CLEARLY) side = kept;
    }
    sides.set(id, side ?? null);
    if (side) placed.set(id, at(side));
    else placed.delete(id);
  }
  return placed;
}

/** Where a plate was last put, from the middle of its town, and how far short of there it was drawn when it set out, `since` when. */
export interface PlateSlide { side: string; x: number; y: number; dx: number; dy: number; since: number }
const SLIDE_MS = 150;

/** How far from its place `at` a plate is drawn `now`: one that has changed sides slides over. Without a clock it is there at once. */
export function slidePlate(slides: Map<number, PlateSlide>, id: number, { side, push, lift, form }: PlateSide, town: Rect, at: Rect, now: number | null): Point | null {
  const key = [side, push, lift, form].join(), x = at.x + at.w / 2 - town.x - town.w / 2, y = at.y - town.y, last = slides.get(id);
  const left = last && now !== null ? Math.max(0, 1 - (now - last.since) / SLIDE_MS) ** 2 : 0, off = { x: left * (last?.dx ?? 0), y: left * (last?.dy ?? 0) };
  if (last && now !== null && last.side !== key) {
    off.x += last.x - x;
    off.y += last.y - y;
    slides.set(id, { side: key, x, y, dx: off.x, dy: off.y, since: now });
  } else slides.set(id, { side: key, x, y, dx: last?.dx ?? 0, dy: last?.dy ?? 0, since: last?.since ?? -Infinity });
  return off.x || off.y ? off : null;
}

/** How much of a line lies before it leaves a box for good, from 0 to 1. Null if it never meets it. */
function leaves({ from, to }: { from: Point; to: Point }, r: Rect): number | null {
  let [a, b] = [0, 1];
  for (const [at, go, low, size] of [[from.x, to.x - from.x, r.x, r.w], [from.y, to.y - from.y, r.y, r.h]]) {
    if (go === 0) { if (at < low || at > low + size) return null; continue; }
    const [p, q] = [(low - at) / go, (low + size - at) / go];
    [a, b] = [Math.max(a, Math.min(p, q)), Math.min(b, Math.max(p, q))];
  }
  return a <= b ? b : null;
}

/** The line from a town to a plate that stands off from it, or null. It starts at the town's walls, so it crosses no house, and past any piece of the town's `garrison` and its towers. */
export function plateStem(town: Rect, plate: Rect, garrison: readonly Rect[]): { from: Point; to: Point } | null {
  const from = { x: town.x + town.w / 2, y: town.y + town.h / 2 };
  const to = { x: Math.max(plate.x, Math.min(plate.x + plate.w, from.x)), y: Math.max(plate.y, Math.min(plate.y + plate.h, from.y)) };
  const long = Math.hypot(to.x - from.x, to.y - from.y), walls = 1 / Math.hypot((to.x - from.x) / (town.w / 2), (to.y - from.y) / (town.h / 2));
  const past = Math.max(0, ...garrison.map((r) => leaves({ from, to }, r) ?? 0)), start = Math.max(walls, past && past + GAP / long);
  // A plate right against the town or the piece needs no line. (One over the town's middle has no length at all.)
  if (!(long * (1 - start) > 2 * GAP)) return null;
  return { from: { x: from.x + (to.x - from.x) * start, y: from.y + (to.y - from.y) * start }, to };
}

/** A thin line from a place to its plate or badge, where that had to stand off. */
export function drawPlateStem(ctx: CanvasRenderingContext2D, { from, to }: NonNullable<ReturnType<typeof plateStem>>, look: LookId): void {
  for (const [color, wide, dot] of [[TOKEN_INK[look].paper, 3.5, 3.5], [TOKEN_INK[look].ink, 1.5, 2.25]] as const) {
    ctx.strokeStyle = ctx.fillStyle = color;
    ctx.lineWidth = wide;
    ctx.beginPath(); ctx.moveTo(from.x, from.y); ctx.lineTo(to.x, to.y); ctx.stroke();
    ctx.beginPath(); ctx.arc(from.x, from.y, dot, 0, Math.PI * 2); ctx.fill();
  }
}

/** What a town's houses cover for a wonder's label beside it: a town never goes past its own hex towards a wonder, and its houses there thin out before the edge. The corners of its box are bare ground, as the town is round. */
export function townCore(cam: Camera, w: number, h: number, pos: Hex, look: TownLook | null): Rect {
  const { x, y, w: wide, h: high } = townBox(cam, w, h, pos, look, 0.8 * HEX_SIZE);
  return { x: x + wide * 0.1, y, w: wide * 0.8, h: high };
}

/** The screen box of a town's houses, or of the standing picture of one that is remembered (null). It goes no further than `most` from its middle. What stands higher in the middle is its `townTower`. */
export function townBox(cam: Camera, w: number, h: number, pos: Hex, look: TownLook | null, most = Infinity): Rect {
  const reach = Math.min(most, look ? townReach(look) : PICTURE.half), high = look ? HOUSE : PICTURE.high;
  const p = hexToPixel(pos, HEX_SIZE), foot = worldToScreen(cam, w, h, p.x, p.y), roof = worldToScreen(cam, w, h, p.x, p.y, high);
  const half = reach * cam.zoom, deep = half * Math.sin(cam.table!.lean * Math.PI / 180);
  // The far wall is drawn smaller the lower the view, which the plate's own gap takes up.
  return { x: foot.x - half, y: roof.y - deep, w: 2 * half, h: foot.y + deep - roof.y + deep };
}

/** What of a town's tallest buildings shows over the `town` box of its houses, or null where the houses at its far edge reach as high on the screen: in every low town, and from straight above. */
export function townTower(cam: Camera, w: number, h: number, pos: Hex, look: TownLook | null, town: Rect): Rect | null {
  if (!look) return null;
  const p = hexToPixel(pos, HEX_SIZE), top = worldToScreen(cam, w, h, p.x, p.y, TOWN_HIGH[townRow(look.age)]![CITY_TIERS.indexOf(look.size)]);
  const half = CORE * townReach(look) * cam.zoom, y = top.y - half * Math.sin(cam.table!.lean * Math.PI / 180);
  return y < town.y ? { x: top.x - half, y, w: 2 * half, h: town.y - y } : null;
}
