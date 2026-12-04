import { attacksInMelee, CLASS_NAME, RULES, unitClass, unitEraTier, unitStatsFor } from '../data';
import type { Faction, UnitKind } from '../types';
import { unitMatchup } from './unlockCardModel';

/** The unit's class word ("Ranged"), or null for Scouts and civilians. */
export const classWord = (kind: UnitKind): string | null => {
  const cls = unitClass(kind);
  return cls ? CLASS_NAME[cls] : null;
};

/** The class and what it beats, one sentence for a production tooltip: "Ranged. Shoots the melee line from range ...". */
export function classSentence(kind: UnitKind, faction?: Faction): string | null {
  const cls = unitClass(kind);
  if (!cls) return null;
  // A mounted unit that also shoots (the Keshig): its arrows fight as ranged.
  const bow = !!faction && unitStatsFor(faction, kind).ranged > 0 && attacksInMelee(kind);
  const matchup = unitMatchup(cls, bow, unitEraTier(kind) >= RULES.triangleEndsAtEraTier);
  return matchup ? `${CLASS_NAME[cls]}. ${matchup.line}` : null;
}

/** The class as a small tracked label under a unit's name, so a list of units reads by role (Melee line, Ranged, Mounted). */
export function ClassLabel({ kind }: { kind: UnitKind }) {
  const cls = unitClass(kind);
  if (!cls) return null;
  return <span className="class-label" data-class={cls.toLowerCase()} data-testid="class-label">{CLASS_NAME[cls]}</span>;
}
