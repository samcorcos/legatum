// Mirror of crates/core/src/rules/promotion.rs: experience and automatic promotions (Civ 6's
// experience model without promotion choices). Every number comes from the core through
// rules.generated.json; these client functions format core-derived previews.
import type { Faction, VeteranPerk } from './types';
import { RULES } from './data';

const P = RULES.promotion;
export const MAX_LEVEL: number = P.maxLevel;
const SPARTA_MAX_LEVEL: number = P.spartaMaxLevel;
export const STRENGTH_PERCENT: number = P.strengthPercent;
export const MAX_UNIT_NAME_CHARS: number = P.maxUnitNameChars ?? 32;
export const MAX_VETERAN_TIERS: number = P.maxVeteranTiers ?? 3;

const PERKS = (P.perks ?? {}) as Record<string, { name: string; summary: string }>;

export function perkName(perk: VeteranPerk): string {
  return PERKS[perk]?.name ?? perk;
}

export function perkSummary(perk: VeteranPerk): string {
  return PERKS[perk]?.summary ?? '';
}

/** Extra movement points granted immediately by a movement veteran perk (core `promotion::movement_bonus`). */
export function perkMovementBonus(perk: VeteranPerk): number {
  return perk === 'Vanguard' || perk === 'FieldBattery' || perk === 'Raider' ? 1 : 0;
}

/** Cumulative XP to reach levels 1..MAX_LEVEL. */
export const PROMOTION_XP: readonly number[] = P.xp;

export function thresholdsFor(faction?: Faction): readonly number[] {
  return faction === 'Sparta' ? [...PROMOTION_XP, P.ironGuardXp] : PROMOTION_XP;
}

/** `base * (100 + 10 * level) / 100 - base`, rounded down. */
export function strengthBonus(base: number, level: number): number {
  const percent = STRENGTH_PERCENT * Math.min(level, SPARTA_MAX_LEVEL);
  return Math.trunc((base * (100 + percent)) / 100) - base;
}

/** XP for attacking a city from `before` to `after` HP. */
export function cityAttackXp(before: number, after: number): number {
  if (before <= 0) return 0;
  return after <= 0 ? P.cityDefeatedXp : P.cityAttackXp;
}

const TITLES = (P.veteranTitles ?? {}) as Partial<Record<Faction, Record<string, readonly string[]>>>;

function ordinal(n: number): string {
  const tens = n % 100, ones = n % 10;
  const suffix = tens >= 11 && tens <= 13 ? 'th' : ones === 1 ? 'st' : ones === 2 ? 'nd' : ones === 3 ? 'rd' : 'th';
  return `${n}${suffix}`;
}

/** The regimental name a unit earns with its third veteran perk (core `promotion::default_veteran_name`). */
export function defaultVeteranName(faction: Faction | undefined, unitClass: string | null, id: number): string {
  const titles = (faction && unitClass ? TITLES[faction]?.[unitClass] : undefined) ?? ['Veteran Corps', 'Guard Regiment', 'Vanguard'];
  return `${ordinal(id + 1)} ${titles[id % titles.length]}`;
}
