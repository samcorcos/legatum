import { isBarbarian } from '../barbarians';
import { FACTIONS } from '../data';
import { unmetSeats } from '../empires';
import { tileIndex } from '../hex';
import { siegePropFor, type SiegeProp } from '../siegeProps';
import { colorsOf } from '../theme';
import type { Faction, PlayerView, UnitKind, UnitView } from '../types';
import { isGunKind, isStaticMountBase, mountFactions, type GunKind, type StaticMountBase } from './gunKind';
import { mapFactionColor } from './style';

// How each unit stands on the 3D table. Everything here comes from the seat's own view.

export type UnitColor = [number, number, number, number];
/** Matches legatum_render::board::packets::Unit. `faction` is null for barbarians (`raider`), and for an empire this seat has not met. `gear` is
 * the siege gear the 2D map draws beside it. */
export interface UnitPiece { id: number; kind: UnitKind; faction: Faction | null; color: UnitColor; gear?: SiegeProp; raider?: true; hp?: number }

/** The neutral owner's blood red. */
export const RAIDER_COLOR: UnitColor = [0x9a, 0x33, 0x22, 255];
/** An empire not met yet: grey and of no people, as its 2D token. */
const UNMET_COLOR: UnitColor = [0x88, 0x88, 0x88, 255];

/** Each met seat's people and map colour from this view alone. The global theme can already belong to the next player. */
function owners(view: PlayerView): Map<number, { faction: Faction; color: UnitColor }> {
  const known = view.players.filter(p => FACTIONS.includes(p.faction)), unmet = unmetSeats(view);
  const seats = colorsOf(known);
  return new Map(known.flatMap((p, i) => {
    const rgb = parseInt(mapFactionColor(seats[i]).slice(1), 16);
    return unmet.has(p.id) ? [] : [[p.id, { faction: p.faction, color: [rgb >> 16, (rgb >> 8) & 255, rgb & 255, 255] }]];
  }));
}

/** A rigid model with wheels, tracks or a team, rather than a figure that walks. */
export function isRigid(kind: UnitKind, faction: Faction | undefined): kind is GunKind | StaticMountBase {
  return isGunKind(kind) || (isStaticMountBase(kind) && mountFactions[kind] === faction);
}

const known = new WeakMap<PlayerView, ReturnType<typeof owners>>();
function ownersOf(view: PlayerView): ReturnType<typeof owners> {
  let of = known.get(view);
  if (!of) known.set(view, of = owners(view));
  return of;
}
/** An empire's colour on the map, grey for one not met yet. */
export function ownerColor(view: PlayerView, owner: number): [number, number, number] {
  const [r, g, b] = ownersOf(view).get(owner)?.color ?? UNMET_COLOR;
  return [r, g, b];
}

export function unitPiece(view: PlayerView, unit: UnitView): UnitPiece {
  const { id, kind, owner } = unit, met = ownersOf(view).get(owner), gear = siegePropFor(view, unit);
  const hp = typeof unit.hp === 'number' && Number.isFinite(unit.hp) ? Math.max(0, Math.min(100, Math.round(unit.hp))) : 100;
  return { id, kind, faction: met?.faction ?? null, color: met?.color ?? (isBarbarian(owner) ? RAIDER_COLOR : UNMET_COLOR), ...(gear && { gear }), ...(isBarbarian(owner) && { raider: true as const }), ...(hp < 100 && { hp }) };
}

/**
 * Whether this piece, drawn on `tile`, is a War Elephant with siege gear beside it on open ground: so long that both make a little room (`unitPoses.ts`).
 * Only what is drawn counts: an empire not met yet shows a plain Knight, and on the water every unit is a ship without gear. In a town or on a wonder
 * both keep any other rider's places.
 */
export function elephantWithGear(view: PlayerView, piece: UnitPiece, tile: number): boolean {
  if (piece.kind !== 'Knight' || piece.faction !== 'India' || piece.raider || !piece.gear) return false;
  const on = view.tiles[tile];
  return !!on?.terrain && on.terrain !== 'Coast' && on.terrain !== 'Ocean' && !on.wonder && !on.landmark
    && !view.cities.some(c => tileIndex(c.pos, view.width, view.height) === tile);
}
/** How far that elephant stands from the place of any other piece when it has its hex to itself, in world units: that leaves room for the gear. */
export const ELEPHANT_ASIDE = { x: -6, y: -4 };
