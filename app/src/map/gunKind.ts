import sizes from '../../../crates/render/unitScale.json';
import type { Faction, UnitKind } from '../types';

// Guns, armour, vehicles and the two animal teams are rigid models. The 2D layer reads these too, so
// they stay apart from the lazily loaded map surface.
const artillery = {
  FieldCannon: true, Howitzer: true, Artillery: true, RocketArtillery: true,
} satisfies Partial<Record<UnitKind, true>>;
const armour = {
  EarlyTank: true, Tank: true, MainBattleTank: true, AutonomousArmour: true,
} satisfies Partial<Record<UnitKind, true>>;

const vehicles = {
  MechanisedInfantry: true, HunterKiller: true, CombatDrone: true,
} satisfies Partial<Record<UnitKind, true>>;

// These unit kinds normally use the animated field kits. Only the
// matching public faction uses a chariot or an elephant.
export const mountFactions = {
  Archer: 'Egypt', Knight: 'India',
} as const satisfies Partial<Record<UnitKind, Faction>>;
export type StaticMountBase = keyof typeof mountFactions;
export function isStaticMountBase(kind: UnitKind): kind is StaticMountBase {
  return Object.hasOwn(mountFactions, kind);
}

export type VehicleKind = keyof typeof vehicles;
export type ArmourKind = keyof typeof armour;
export type GunKind = keyof typeof artillery | ArmourKind | VehicleKind;

export function isArmourKind(kind: UnitKind): kind is ArmourKind {
  return Object.hasOwn(armour, kind);
}

export function isVehicleKind(kind: UnitKind): kind is VehicleKind {
  return Object.hasOwn(vehicles, kind);
}

export function isArtilleryKind(kind: UnitKind | undefined): kind is keyof typeof artillery {
  return kind !== undefined && Object.hasOwn(artillery, kind);
}

export function isGunKind(kind: UnitKind): kind is GunKind {
  return isArtilleryKind(kind) || isArmourKind(kind) || isVehicleKind(kind);
}

// Facing one another across a hex, the two long guns pass to the right of each other.
export function gunTurn(kind: UnitKind, faction: Faction | null | undefined): number {
  return kind === 'MainBattleTank' || kind === 'Tank' && faction === 'Germany' ? Math.PI / 36 : 0;
}

/** Same pack names as board/cast.rs. The renderer applies these after posing the model. */
const machineScale = {
  EarlyTank: sizes['unit-landship'], Tank: sizes['unit-tank'], MainBattleTank: sizes['unit-main-battle-tank'],
  MechanisedInfantry: sizes['unit-carrier'], AutonomousArmour: sizes['unit-autonomous-armour'],
  RocketArtillery: sizes['unit-rockets'], FieldCannon: sizes['unit-gun'], Howitzer: sizes['unit-howitzer'],
  Artillery: sizes['unit-artillery'], CombatDrone: sizes['unit-drones'], HunterKiller: sizes['unit-walker'],
} satisfies Record<GunKind, number>;

export function groundScale(kind: UnitKind, faction?: Faction): number {
  if (kind === 'Tank' && faction === 'Germany') return sizes['unit-panzer'];
  return isGunKind(kind) ? machineScale[kind] : 1;
}

/** The stone that every unit pack was made on (`rings::STONE` in crates/render/src/board). It isn't drawn, and whatever stands on the ground
 *  is that much lower than its pack says. A drone hangs in the air as high as on its rod. */
export const STONE = 2.772;
/** A boat lies deeper still (`afloat::DRAFT`). */
export const AFLOAT = STONE + 1.3 * sizes['unit-ship'];
export const lowered = (kind: UnitKind) => kind === 'CombatDrone' ? 0 : STONE;

/** The renderer sizes a piece from the top of its stone. */
export function onStone(high: number, scale: number): number {
  return high * scale - (scale - 1) * STONE;
}
