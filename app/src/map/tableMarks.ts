// What stands upright over the pieces of the 3D table: one badge for each unit and one plate for each town. A piece is a
// painted miniature, so its badge alone has to say what it is, whose, how hurt and how seasoned.
import type { FxClash, FxShot } from './combatFx';
import { groundScale, gunTurn, isArtilleryKind, isGunKind, lowered, onStone, STONE } from './gunKind';
import sizes from '../../../crates/render/unitScale.json';
import { isBarbarian } from '../barbarians';
import { isWaterTerrain, unitIconName } from '../data';
import { isColoniaFounder } from '../goalCities';
import { hexToPixel, tileIndex } from '../hex';
import { rankLevel } from '../rankInsignia';
import type { BuildingKind, Faction, Hex, PlayerView, UnitKind, UnitView } from '../types';
import type { LookId } from '../brand/look';
import { CITY_TIERS } from './cityArt';
import type { TownLook } from './cityOrigin';
import type { Rect } from './compass';
import type { Boarding } from './unitPoses';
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
/** The most a cabin or fin, then a nose, tail or wing can reach from the rod at its height.
 * The stone stays 2.772 high. Keep the reach in model units until the pack's size is known. */
function aircraft(scale: number) {
  const high = (z: number) => onStone(z, scale);
  return { high: high(31.5), half: 20 * scale, reach: [[9 * scale, high(31.5)], [19 * scale, high(30.5)], [20 * scale, high(25)]] as const };
}
const AIRCRAFT: Partial<Record<UnitKind, ReturnType<typeof aircraft>>> = {
  Biplane: aircraft(sizes['unit-biplane']), Fighter: aircraft(sizes['unit-fighter']),
  JetFighter: aircraft(sizes['unit-jet-fighter']), StealthFighter: aircraft(sizes['unit-stealth-fighter']),
  Bomber: aircraft(sizes['unit-bomber']), JetBomber: aircraft(sizes['unit-jet-bomber']),
  StealthBomber: aircraft(sizes['unit-stealth-bomber']), CombatDrone: aircraft(sizes['unit-drones']),
};
const LARGEST_AIRCRAFT = Object.values(AIRCRAFT).reduce((a, b) => a.high >= b.high ? a : b);
const SHIP = { high: onStone(17, sizes['unit-ship']), half: 22.5 * sizes['unit-ship'] };
type Solid = number | typeof SHIP | ReturnType<typeof aircraft>;
/** `share` of the way from a figure's shape to the ship's, as it goes aboard. */
type PieceShape = Solid | { figure: Solid; share: number };

/** A bridge lifts a piece this high at most (`BANK` + `OVER` in crates/render/src/board). Always counted, so that no badge jumps on the way over. */
const BRIDGE = 7.3;
/** How far the tallest landmarks lift a piece off the ground (`place` in their packs). Every other landmark and natural wonder lifts it less than 2. */
const LIFT: Partial<Record<BuildingKind, number>> = { MaribDam: 14.5, HighlandParkFordPlant: 12.2, SuezCanal: 4.4, GrandCanal: 3.3 };

/** The tile a piece is drawn on: `home` while it moves, else its own. */
const tileOf = (view: PlayerView, u: UnitView, home: number) => view.tiles[home >= 0 ? home : tileIndex(u.pos, view.width, view.height)];

/** How tall a unit's piece stands, in world units: its head, not the tip of its spear (the packs' `high`). On the water every unit is a ship.
 * `home` is the tile it is drawn on while it moves, which is not yet the one it is going to. */
export function pieceShape(view: PlayerView, u: UnitView, faction: Faction | undefined, home?: number): Solid;
export function pieceShape(view: PlayerView, u: UnitView, faction: Faction | undefined, home: number | undefined, boarding: Boarding | undefined): PieceShape;
export function pieceShape(view: PlayerView, u: UnitView, faction: Faction | undefined, home = -1, boarding?: Boarding): PieceShape {
  return boarding ? { figure: solidShape(view, u, faction, boarding.land), share: boarding.share } : solidShape(view, u, faction, home);
}
function solidShape(view: PlayerView, u: UnitView, faction: Faction | undefined, home: number): Solid {
  const kind = u.kind as UnitKind;
  const tile = tileOf(view, u, home);
  if (isWaterTerrain(tile?.terrain)) return SHIP;
  // The man who serves it stands taller than the gun.
  if (kind === 'FieldCannon') return 40;
  if (kind === 'Knight' && faction === 'India') return TALLEST + (tile?.landmark ? LIFT[tile.landmark.building] ?? 2 : tile?.wonder ? 2 : 0);
  const plane = AIRCRAFT[kind];
  if (plane) return plane;
  if (!isRigid(kind, faction)) return 46;
  return onStone(27, groundScale(kind, faction));
}
export function pieceHeight(view: PlayerView, u: UnitView, faction: Faction | undefined, home = -1): number {
  const shape = solidShape(view, u, faction, home);
  return typeof shape === 'number' ? shape : shape.high;
}
export type Missile = 'sling' | 'javelin';
export type HandStrike = 'cut' | 'thrust' | 'throw';
/** Where a unit strikes or fires, in world units: ahead of the piece's middle, to the right of it, and over the foot of that stone. The point of the shot
 *  starts there, or its feathers where `tail` says so. */
interface ShotStart { reach: number; side: number; high: number; tail: boolean; strike?: HandStrike; rear?: ShotStart; missile?: Missile }
const from = (reach: number, side: number, high: number, tail = false): ShotStart => ({ reach, side, high, tail });
const BAYONET = from(36.5, 0.3, 32), SABRE = from(26.6, 15.1, 28), GRENADE = from(5.2, 4.2, 42.6);
/** Measured on the packs in `assets/tabletop/`, 0.35 of the way through their strike: the end of the barrel, of the tubes, or of the crossbow.
 *  tableMarks.test.ts holds these rows against the packs, and prints the place to put here when a model has changed. */
const SHOT_START: Partial<Record<UnitKind, ShotStart>> = {
  Crossbowman: from(22, 7, 35), Arquebusier: from(26, 1, 34.5), Musketman: from(31, -0.3, 31.5), Rifleman: from(28.5, 0, 34.5),
  TrenchInfantry: BAYONET, Cavalry: SABRE, Infantry: GRENADE,
  FieldCannon: from(24, 0, 14.5), Howitzer: from(27, 0, 25.5), Artillery: from(25, 0, 23),
  // The Early Tank also has a gun on either side. Use the one in the centre of its cab.
  CombatDrone: from(14, 0, 24.6),
  EarlyTank: from(14.73, 0, 12), MechanisedInfantry: from(6.76, -0.78, 13.5),
  Tank: from(17.5, 0, 15.8), MainBattleTank: from(26.2, 0, 11.5), AutonomousArmour: from(18.3, 0, 12.8),
  RocketArtillery: from(-6, 0, 21.5), HunterKiller: from(11, 0, 21.3),
};
// The weapon bone at contact. The same unit kind can carry different weapons in different armies.
const thrust = (reach: number, side: number, high: number): ShotStart => ({ ...from(reach, side, high), strike: 'thrust' });
const blow = (reach: number, side: number, high: number): ShotStart => ({ ...from(reach, side, high), strike: 'cut' });
const HAND: Partial<Record<string, ShotStart>> = {
  'unit-scout': blow(24.5, 6.5, 37.4),
  'unit-spearman': thrust(32.1, 0.5, 27.6),
  'unit-barbarian-spearman': thrust(35.6, 0.8, 31),
  'unit-spartanhoplite': thrust(36.6, 1.2, 31.3),
  'unit-eaglewarrior': blow(34.3, 0.3, 33.2),
  'unit-phalangite': thrust(52, 0.2, 25.3),
  'unit-legionary': thrust(35.5, 0.6, 28.1),
  'unit-gaesatae': thrust(35.6, 2.2, 31.1),
  'unit-pikeman': thrust(54.1, 3.7, 24.8),
  'unit-reislaufer': thrust(50.2, 2.7, 25.8),
  'unit-tagmatic': thrust(36.9, 0, 29.2),
  'unit-horseman': thrust(26.3, 5.2, 31.6),
  'unit-cataphract': thrust(38.6, 5.6, 31.1),
  'unit-knight': thrust(32.6, 3.9, 31.1),
  'unit-warelephant': thrust(3.6, 11, 38.5),
  'unit-cavalry': { ...SABRE, strike: 'cut' },
  'unit-trenchinfantry': { ...BAYONET, strike: 'thrust' },
  'unit-infantry': { ...GRENADE, strike: 'throw' },
};
/** The feathers of the arrow on the Chariot: its archer stands behind the horses, on the right, so `tail` keeps the shafts clear of the cart. */
const CHARIOT_SHOT = from(-1, 2, 27, true);
/** The Keshig (the Mongols' Cataphract) shoots over his horse's head: it is the `tail` of his arrow that leaves his bow hand, or the feathers would hang in the mane. */
const KESHIG_SHOT = from(15, -3, 38.5, true);
/** Germany's Panzer has a longer barrel than the common Tank. */
const PANZER_SHOT = from(24.4, 0, 14.4);
// Row 23 is the last pose with the stone in the cradle or the javelin in hand.
// The sling has no shaft to align. Keep both ends of the Peltast's 34-unit shaft.
const SLING: ShotStart = { ...from(10.75, 18.52, 42.53), missile: 'sling' };
const JAVELIN: ShotStart = { ...from(29.62, 3.63, 44.75), rear: from(-3.88, 3.62, 38.93), missile: 'javelin' };
// Only the near view projects both ends of a held shaft. The point rests at the hand or rail.
const AIM: Partial<Record<string, ShotStart>> = {
  // Rail at row 22, when the bolt clears the stock.
  'unit-crossbowman': { ...from(21.3, 7.2, 36.3), rear: from(15.6, 7.15, 36.1) },
  // Bow hands during the volley, aligned with the arrow at full draw.
  'unit-archer': { ...from(15.1, 0.4, 34.8), rear: from(-0.5, 1.82, 34.3) },
  'unit-compositearcher': { ...from(13.2, 1, 24.7), rear: from(-0.8, 2.1, 24.1) },
};
/** `home` as in `pieceHeight`. A ship, and any other piece, shoots from in front of its middle. */
export function shotStart(view: PlayerView, u: UnitView, faction: Faction | undefined, home = -1, near = false): ShotStart {
  const kind = u.kind as UnitKind, own = kind === 'Archer' && faction === 'Egypt' ? CHARIOT_SHOT
    : kind === 'Cataphract' && faction === 'Mongols' ? KESHIG_SHOT
    : kind === 'Tank' && faction === 'Germany' ? PANZER_SHOT
    : kind === 'Archer' && faction === 'Inca' && !isBarbarian(u.owner) ? SLING
    : kind === 'CompositeArcher' && faction === 'Athens' && !isBarbarian(u.owner) ? JAVELIN
    : near && !isBarbarian(u.owner) ? AIM[unitIconName(kind, faction)] ?? SHOT_START[kind]
    : SHOT_START[kind];
  if (isWaterTerrain(tileOf(view, u, home)?.terrain)) return from(14 * sizes['unit-ship'], 0, onStone(17 * 0.6, sizes['unit-ship']));
  const scale = groundScale(kind, faction), turn = gunTurn(kind, faction);
  if (own && turn) return from(own.reach * scale * Math.cos(turn), own.reach * scale * Math.sin(turn), onStone(own.high, scale));
  if (own && scale === 1) return own;
  return own ? from(own.reach * scale, own.side * scale, onStone(own.high, scale), own.tail)
    : from(14 * scale, 0, pieceHeight(view, u, faction, home) * 0.6);
}
// Only a clash can put a weapon at the defender. An unseen faction’s Keshig shoots as a plain Cataphract.
export function clashStart(view: PlayerView, u: UnitView, faction: Faction | undefined, home = -1): ShotStart {
  const hand = HAND[u.kind === 'Spearman' && isBarbarian(u.owner) ? 'unit-barbarian-spearman' : unitIconName(u.kind, faction)];
  return hand && !isWaterTerrain(tileOf(view, u, home)?.terrain) ? hand : shotStart(view, u, faction, home);
}
/** Where on the ground that is for a piece that stands at `stand` and shoots from the hex `from` at `to`. It faces along that line wherever it
 *  stands in its hex, beside a partner or before a town, so its weapon is turned that way too and not from `stand` to the mark. */
export function weaponSpot(stand: Point, { from, to }: { from: Point; to: Point }, { reach, side, strike }: Pick<ShotStart, 'reach' | 'side' | 'strike'>, defender = to): Point {
  const far = Math.hypot(to.x - from.x, to.y - from.y) || 1, dx = (to.x - from.x) / far, dy = (to.y - from.y) / far;
  const x = stand.x + dx * reach - dy * side, y = stand.y + dy * reach + dx * side;
  if (strike === 'cut' || strike === 'thrust') {
    // A long weapon can pass through the defender. Show the hit on the side it entered.
    const ax = defender.x - x, ay = defender.y - y, gap = Math.hypot(ax, ay);
    if (ax * dx + ay * dy < 0) return { x: defender.x - dx * PIECE_BASE, y: defender.y - dy * PIECE_BASE };
    // A short weapon meets the closest part of the rim.
    if (gap > PIECE_BASE) return { x: defender.x - ax * PIECE_BASE / gap, y: defender.y - ay * PIECE_BASE / gap };
  }
  return { x, y };
}
/** A point `rise` over the ground at `tip`. A long barrel may reach onto a slope, so a gun's muzzle and hull are both measured from where its wheels stand, at `foot` (`rings::FEET`). */
export function overWheels(cam: Camera, w: number, h: number, foot: Point, tip: Point, rise: number, kind?: UnitKind): Point {
  if (!cam.table || !kind || !isGunKind(kind)) return worldToScreen(cam, w, h, tip.x, tip.y, rise);
  const radius = isArtilleryKind(kind) && kind !== 'RocketArtillery' ? 18 : kind === 'CombatDrone' ? 13 : 20, { board } = cam.table;
  return board.at(cam, w, h, tip.x, tip.y, board.under(foot.x, foot.y, 0.45 * radius) + rise);
}
/** Where on the 3D map a unit posed at `posed` strikes or fires. What is drawn there and the room that the labels leave for it (`fightSpace.ts`) both come from here. */
export function weaponOnScreen(cam: Camera, w: number, h: number, view: PlayerView, u: UnitView, faction: Faction | undefined, blow: FxClash | FxShot, posed: Point & { home?: number }, near: boolean, defender?: Point) {
  const at = cam.table!.board.stand(cam, w, h, posed), start = 'attacker' in blow ? clashStart(view, u, faction, posed.home) : shotStart(view, u, faction, posed.home, near);
  const groundGun = isGunKind(u.kind) && !isWaterTerrain(tileOf(view, u, posed.home ?? -1)?.terrain);
  return { at, start, groundGun, position: overWheels(cam, w, h, at, weaponSpot(at, blow, start, defender), start.high - (groundGun ? lowered(u.kind) : STONE), groundGun ? u.kind : undefined) };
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
export function pieceSpot(cam: Camera, w: number, h: number, posed: Point, shape: PieceShape): { foot: Point; front: Point; badge: Point; half: number } {
  if (typeof shape !== 'number' && 'figure' in shape) {
    const a = pieceSpot(cam, w, h, posed, shape.figure), b = pieceSpot(cam, w, h, posed, SHIP), mix = (from: number, to: number) => from + (to - from) * shape.share;
    return { ...a, half: mix(a.half, b.half), badge: { x: mix(a.badge.x, b.badge.x), y: mix(a.badge.y, b.badge.y) } };
  }
  const high = typeof shape === 'number' ? shape : shape.high;
  const at = cam.table!.board.stand(cam, w, h, posed);
  const r = badgeRadius(HEX_SIZE * cam.zoom);
  const foot = worldToScreen(cam, w, h, at.x, at.y), head = worldToScreen(cam, w, h, at.x, at.y, high);
  if (typeof shape !== 'number' && 'reach' in shape) head.y = topOf(cam, w, h, at, cam.table!.board.under(at.x, at.y, TALLEST_BASE), shape.reach);
  else if (high >= TALLEST) head.y = topOf(cam, w, h, at, Math.max(cam.table!.board.under(at.x, at.y, TALLEST_BASE), BRIDGE) + high - TALLEST, TALLEST_MEN);
  const base = PIECE_BASE * cam.zoom * Math.sin(cam.table!.lean * Math.PI / 180);
  const half = typeof shape === 'number' ? PIECE_BASE : shape.half;
  return { foot, half, front: { x: foot.x, y: foot.y + base }, badge: { x: head.x, y: Math.min(head.y - r - HEM_ROOM, foot.y - base - r) } };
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
    const at = cam.table!.board.level(cam, w, h, w / 2, y);
    const { foot, badge } = pieceSpot(cam, w, h, at, TALLEST);
    return foot.y - Math.min(badge.y, pieceSpot(cam, w, h, at, LARGEST_AIRCRAFT).badge.y) - top;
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
export function uncoverPieces(ctx: CanvasRenderingContext2D, view: PlayerView, cam: Camera, w: number, h: number, dpr: number, posed: ReadonlyMap<number, Point & { home?: number; boarding?: Boarding }>, factions: ReadonlyMap<number, Faction>): void {
  ctx.save();
  ctx.globalCompositeOperation = 'destination-out';
  for (const u of view.units) {
    const at = posed.get(u.id);
    if (!at) continue;
    const { foot, front, badge } = pieceSpot(cam, w, h, at, pieceShape(view, u, factions.get(u.owner), at.home, at.boarding));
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

/** Where each unit's badge stands with everyone at rest, and that of the `plane` shown over its city: what nearby labels avoid. `alarm` as in `bySeal`, for the `plane`. */
export function restingBadges(view: PlayerView, cam: Camera, w: number, h: number, factions: ReadonlyMap<number, Faction>, stacks: ReadonlyMap<string, { sorted: readonly UnitView[] }>, plane: UnitView | null = null, alarm = false): PieceBox[] {
  const hexPx = HEX_SIZE * cam.zoom, r = badgeRadius(hexPx);
  const towns = new Set(view.cities.map((c) => `${c.pos.q},${c.pos.r}`));
  const out: PieceBox[] = [];
  const box = (u: UnitView, key: string, slot: number | null) => {
    const at = hexToPixel(u.pos, HEX_SIZE);
    if (slot !== null) { const o = (towns.has(key) ? townStack : pieceOffset)(slot); at.x += o.x; at.y += o.y; }
    if (slot === null && u.kind === 'Knight' && elephantWithGear(view, unitPiece(view, u), tileIndex(u.pos, view.width, view.height))) { at.x += ELEPHANT_ASIDE.x; at.y += ELEPHANT_ASIDE.y; }
    const spot = pieceSpot(cam, w, h, at, pieceShape(view, u, factions.get(u.owner)));
    if (towns.has(key) && isFar(hexPx)) { const p = hexToPixel(u.pos, HEX_SIZE); spot.badge = bySeal(worldToScreen(cam, w, h, p.x, p.y), hexPx, u === plane, alarm); }
    if (spot.foot.x < -100 || spot.foot.x > w + 100 || spot.foot.y < -100 || spot.foot.y > h + 200) return;
    // Your own units always keep the room for an order, so that giving one does not change the overlap.
    const badge = badgeRect(spot.badge, r, u, factions.get(u.owner), u.owner === view.me, !!leftMark(view, u));
    out.push({ pos: u.pos, id: u.id, badge, rect: pieceRect(spot, badge, cam.zoom) });
  };
  const over = plane && `${plane.pos.q},${plane.pos.r}`, beside = over ? stacks.get(over)?.sorted.length ?? 0 : 0;
  for (const [key, { sorted }] of stacks) sorted.forEach((u, i) => box(u, key, sorted.length > 1 ? i : key === over ? BESIDE_AIR : null));
  if (plane && over) box(plane, over, beside > 1 ? AIR_BEHIND : beside ? AIR_BESIDE : null);
  return out;
}

interface PieceBox { pos: Hex; rect: Rect; badge: Rect; id: number }

/** The full silhouette from the top of the standard to the front of the base. */
export function pieceRect({ foot, front, half: reach }: ReturnType<typeof pieceSpot>, badge: Rect, zoom: number): Rect {
  const half = reach * zoom, x = Math.min(badge.x, foot.x - half);
  return { x, y: badge.y, w: Math.max(badge.x + badge.w, foot.x + half) - x, h: front.y - badge.y };
}

/** Only the skyline sets the anchor. A garrison or a passing unit can change opacity, never position. */
export function townPlate(town: Rect, tower: Rect | null, size: Pick<Rect, 'w' | 'h'>, alarm = false): Rect {
  const gap = alarm ? 12 : 3;
  return { x: town.x + (town.w - size.w) / 2, y: (tower ?? town).y - gap - size.h, w: size.w, h: size.h };
}

/** A thin line from a place to its plate or badge, where that had to stand off. */
export function drawPlateStem(ctx: CanvasRenderingContext2D, { from, to }: { from: Point; to: Point }, look: LookId): void {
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
