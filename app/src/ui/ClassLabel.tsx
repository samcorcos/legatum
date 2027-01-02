import { ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT, CLASS_NAME, isArmour, NO_CLASS_BONUS, RULES, unitClass, unitEraTier } from '../data';
import type { UnitClass, UnitKind } from '../types';

/** The unit's class word ("Ranged"), or null for Scouts and civilians. */
export const classWord = (kind: UnitKind): string | null => {
  const cls = unitClass(kind);
  return cls ? CLASS_NAME[cls] : null;
};

/** The triangle in card words: what each class beats and is weak to. Bonus numbers live in How to Play. */
const LINE: Partial<Record<UnitClass, string>> = {
  Melee: 'Beats mounted units; weak to ranged units.',
  Ranged: 'Beats the melee line; weak to mounted units.',
  Mounted: 'Beats ranged units; weak to the melee line.',
};

/** The class and its matchup, one short line for a build card's tooltip: "Ranged. Beats the melee line; weak to mounted units." */
export function classSentence(kind: UnitKind): string | null {
  const cls = unitClass(kind);
  if (!cls || cls === 'Air') return null;
  const postTriangle = unitEraTier(kind) >= RULES.triangleEndsAtEraTier;
  if (cls === 'Melee' && postTriangle) return `${CLASS_NAME[cls]}. ${NO_CLASS_BONUS} Weak to ranged units.`;
  if (isArmour(kind)) {
    const weakness = postTriangle
      ? `−${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.`
      : `Weak to the melee line; −${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.`;
    return `${CLASS_NAME[cls]}. Beats ranged units; ${weakness}`;
  }
  return LINE[cls] ? `${CLASS_NAME[cls]}. ${LINE[cls]}` : null;
}

/** The class as a small tracked label on a unit's production card, so a list of units reads by role (Melee line, Ranged, Mounted). */
export function ClassLabel({ kind }: { kind: UnitKind }) {
  const cls = unitClass(kind);
  if (!cls) return null;
  return <span className="class-label" data-class={cls.toLowerCase()} data-testid="class-label">{CLASS_NAME[cls]}</span>;
}
