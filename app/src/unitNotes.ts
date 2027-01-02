// A unit's rules text in plain words (ui/UnitPanel.tsx).
import { siegeTier } from './combat';
import { ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT, builtInSiege, CLASS_BONUS_PERCENT, CLASS_NAME, CLASS_NOTE, isArmour, NO_CLASS_BONUS, RULES, unitClass, unitEraTier, wallLevelLabel } from './data';
import type { PlayerView, Terrain, UnitKind, UnitView } from './types';

const SIEGE_REACH = ['', 'I', 'II', 'III'];

/** What Siege does for this unit today: its owner's technology sets how high it reaches (core `data::siege_tier`); a
 * rival's is private. Industrial+ melee/ranged units and mechanised armour (Early Tank onward) have it built in (core `data::built_in_siege`). */
export function siegeNote(view: PlayerView, unit: Pick<UnitView, 'kind' | 'owner'>): string {
  if (builtInSiege(unit.kind as UnitKind)) return `Siege built in: full damage to Walls up to level ${wallLevelLabel(unitEraTier(unit.kind as UnitKind))}.`;
  const tier = unit.owner === view.me ? siegeTier(view.research.known) : 0;
  return `Siege: full damage to Walls up to level ${SIEGE_REACH[Math.max(1, tier)]}.`;
}

/** The unit's class and what it does in the triangle. From the Electronic Age on (`combat::TRIANGLE_END_ERA_TIER`),
 * the melee line loses its bonus against mounted/armour, while mounted/armour keeps +40% charging ranged units in every era.
 * Armour pays −25% attacking cities, Hills, or Forest. Null for a unit with no class. */
export function classRule(kind: UnitKind): { name: string; rule: string } | null {
  const cls = unitClass(kind);
  if (!cls) return null;
  if (isArmour(kind)) {
    return {
      name: CLASS_NAME[cls],
      rule: `Beats ranged: +${CLASS_BONUS_PERCENT}% strength charging ranged units; −${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.`,
    };
  }
  if (cls === 'Melee' && unitEraTier(kind) >= RULES.triangleEndsAtEraTier) {
    return { name: CLASS_NAME[cls], rule: NO_CLASS_BONUS };
  }
  return { name: CLASS_NAME[cls], rule: CLASS_NOTE[cls] };
}

/** A melee-line unit from the Electronic Age on: its bonus against mounted/armour has ended, and a card with no class line of
 * its own must say so. Mounted/armour keeps +40% charging ranged units in every era, and ranged units get no class bonus in any era. */
export function lostClassBonus(kind: UnitKind): boolean {
  const cls = unitClass(kind);
  return cls === 'Melee' && unitEraTier(kind) >= RULES.triangleEndsAtEraTier;
}

/** How far a unit sees. The figure already counts the Hills or Mountain it stands on, so the line says so. */
export const sightSentence = (sight: number, ground: Terrain | null | undefined): string => ground === 'Hills' ? `Sees ${sight} tiles, counting 1 for Hills.`
  : ground === 'Mountains' ? `Sees ${sight} tiles, counting 2 for the Mountain.` : `Sees ${sight} tiles. Hills add 1.`;
