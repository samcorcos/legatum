// A unit's rules text in plain words, shared by the desktop unit card (ui/UnitPanel.tsx) and the phone's unit page
// (mobile/pages/UnitPage.tsx), so they say the same thing.
import { siegeTier } from './combat';
import { builtInSiege, CLASS_NAME, CLASS_NOTE, NO_CLASS_BONUS, RULES, unitClass, unitEraTier, wallLevelLabel } from './data';
import type { PlayerView, UnitKind, UnitView } from './types';

const SIEGE_REACH = ['', 'I', 'II', 'III'];

/** What Siege does for this unit today: its owner's technology sets how high it reaches (core `data::siege_tier`); a
 * rival's is private. An Industrial or later unit has it built in (core `data::built_in_siege`). */
export function siegeNote(view: PlayerView, unit: Pick<UnitView, 'kind' | 'owner'>): string {
  if (builtInSiege(unit.kind as UnitKind)) return `Siege built in: full damage to Walls up to level ${wallLevelLabel(unitEraTier(unit.kind as UnitKind))}.`;
  const tier = unit.owner === view.me ? siegeTier(view.research.known) : 0;
  return `Siege: full damage to Walls up to level ${SIEGE_REACH[Math.max(1, tier)]}.`;
}

/** The unit's class and what it does in the triangle. The triangle ends at the World War era (core
 * `combat::TRIANGLE_END_ERA_TIER`): from then a unit has no class bonus, and the rule says only that. Null for a unit with no class. */
export function classRule(kind: UnitKind): { name: string; rule: string } | null {
  const cls = unitClass(kind);
  if (!cls) return null;
  if (unitEraTier(kind) >= RULES.triangleEndsAtEraTier) return { name: CLASS_NAME[cls], rule: NO_CLASS_BONUS };
  return { name: CLASS_NAME[cls], rule: CLASS_NOTE[cls] };
}

/** A melee-line or mounted unit from the World War era on: its class bonus has ended, and a card with no class line of
 * its own must say so. A ranged unit gets no class bonus in any era, so it never needs the line. */
export function lostClassBonus(kind: UnitKind): boolean {
  const cls = unitClass(kind);
  return (cls === 'Melee' || cls === 'Mounted') && unitEraTier(kind) >= RULES.triangleEndsAtEraTier;
}

/** A rival's unit in one line for the phone tray: its class word, what it is, and the World War rule where it applies. */
export function rivalUnitLine(kind: UnitKind, blurb: string): string {
  const cls = unitClass(kind);
  return [cls && `${CLASS_NAME[cls]}.`, blurb, lostClassBonus(kind) && NO_CLASS_BONUS].filter(Boolean).join(' ');
}

/** How far a unit sees. The figure already counts the Hills it stands on, so the line says so. */
export const sightSentence = (sight: number, onHills: boolean): string => onHills ? `Sees ${sight} tiles, counting 1 for Hills.` : `Sees ${sight} tiles. Hills add 1.`;
