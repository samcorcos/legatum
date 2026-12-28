// What the phone's unit page says about a unit, as data: its stats as icon-and-number tiles, its class in words, and its
// rank with what the next level needs. No JSX, so it is tested on its own (unitFacts.test.ts).
import { CLASS_NAME, eraName, unitClass } from '../../data';
import { unitEra } from '../../map/unitEra';
import { movesSentence, type MoveBonus } from '../../moveWords';
import { STRENGTH_PERCENT, strengthBonus } from '../../promotion';
import { isTopRank } from '../../rankInsignia';
import { sightSentence } from '../../unitNotes';
import { SIEGE_TERRITORY, UPGRADE_TERRITORY } from '../shared';
import type { Faction, Terrain, UnitKind, UnitView } from '../../types';

export interface StatTile { key: string; icon: string; value: string; word: string; tip: string; bad?: boolean }

/** Strength, ranged strength with its range, moves, health and sight, where each applies. Each tile is an icon, a figure
 * and one word; its tip is the one-line rule (law 4: tap to explain). */
export function statTiles(unit: Pick<UnitView, 'hp' | 'max_moves' | 'military' | 'strength' | 'ranged' | 'range' | 'sight' | 'unsupplied' | 'unsupplied_steel'>,
  o: { moves: number; moveBonus?: MoveBonus; fullStrength: number; idleLoss: number; level: number; mine: boolean; ground?: Terrain | null; woundsIgnored?: boolean }): StatTile[] {
  const tiles: StatTile[] = [];
  const strength = o.fullStrength - o.idleLoss;
  const short = unit.unsupplied && unit.unsupplied_steel
    ? `${unit.unsupplied} and Steel`
    : unit.unsupplied ?? (unit.unsupplied_steel ? 'Steel' : null);
  if (unit.military && o.fullStrength > 0) tiles.push({ key: 'strength', icon: 'fortify', value: String(strength), word: 'strength', bad: o.idleLoss > 0,
    tip: `Strength ${strength} in attack and defence${o.level ? `: +${strengthBonus(unit.strength, o.level)} from level ${o.level}` : ''}.${o.idleLoss && short ? ` Short of ${short}: ${o.fullStrength} once supplied.` : ''}` });
  if (unit.ranged > 0) {
    const ranged = unit.ranged + strengthBonus(unit.ranged, o.level);
    tiles.push({ key: 'ranged', icon: 'unit-archer', value: String(ranged), word: `range ${unit.range}`,
      tip: `Ranged strength ${ranged}, ${unit.range === 1 ? 'at the next tile' : `up to ${unit.range} tiles away`}. The target can't hit back.` });
  }
  tiles.push({ key: 'moves', icon: 'mark-move', value: String(o.moves), word: 'moves',
    tip: movesSentence(o.moves, unit.max_moves, o.moveBonus ?? null) });
  tiles.push({ key: 'health', icon: 'mark-heal', value: String(unit.hp), word: 'health', bad: unit.hp < 35,
    tip: o.woundsIgnored ? `Health ${unit.hp} of 100. Its wounds cost it no strength.` : `Health ${unit.hp} of 100. Strength drops by 1 for every 10 health lost.` });
  if (o.mine && unit.sight != null) tiles.push({ key: 'sight', icon: 'effect-insight', value: String(unit.sight), word: 'sight',
    tip: sightSentence(unit.sight, o.ground) });
  return tiles;
}

/** The unit's kind of fighting and its era in words ("Ranged · Industrial era"); "Civilian" for a unit that does not fight. */
export function classWords(kind: UnitKind, military: boolean): string {
  if (!military) return 'Civilian';
  const cls = unitClass(kind);
  const era = `${eraName(unitEra(kind))} era`;
  return cls ? `${CLASS_NAME[cls]} · ${era}` : era;
}

/** The unit's rank and what the next level needs, or nulls when there is nothing to say: a unit that has not fought is
 * never shown "Not promoted" over an empty bar. Experience is the owner's; a rival's level is public. */
export function rankLine(unit: Pick<UnitView, 'level' | 'xp' | 'xp_next'>, faction?: Faction): { rank: string | null; next: string | null } {
  const level = unit.level ?? 0;
  const own = unit.xp != null;
  const top = isTopRank(faction, level);
  const rank = !level ? null : `${top ? (faction === 'Sparta' ? 'Spartan veteran' : 'Veteran') : `Level ${level}`} · +${level * STRENGTH_PERCENT}% strength`;
  const nextAt = unit.xp_next ?? null;
  const next = !own ? null : nextAt !== null ? `${Math.max(0, nextAt - unit.xp!)} more experience to level ${level + 1}` : level ? 'Highest level' : null;
  return { rank, next };
}

/** A reason joined on after a colon: its first letter small, its full stop dropped. */
export const lowerFirst = (why: string): string => `${why.charAt(0).toLowerCase()}${why.slice(1).replace(/\.$/, '')}`;

/** Why the unit can't upgrade to `to`, and why it can't take Siege, each as `improvementReason` words it. The same
 * shortage or place blocks both: one sentence for both, as on the desktop panel. */
export function blockedImprovements(to: string, upgradeWhy: string | null, siegeWhy: string | null): string[] {
  const upgradeNeeds = upgradeWhy?.startsWith('Upgrade needs ') ? upgradeWhy.slice('Upgrade needs '.length) : null;
  if (upgradeNeeds && siegeWhy === `Siege needs ${upgradeNeeds}`) return [`Siege and the upgrade to ${to} each need ${upgradeNeeds}`];
  if (upgradeWhy && upgradeWhy === siegeWhy) return [`Siege and the upgrade to ${to}: ${lowerFirst(upgradeWhy)}.`];
  if (upgradeWhy === UPGRADE_TERRITORY && siegeWhy === SIEGE_TERRITORY) return [`Siege and the upgrade to ${to}: only in your territory.`];
  const lines: string[] = [];
  if (upgradeWhy) lines.push(upgradeNeeds ? `The upgrade to ${to} needs ${upgradeNeeds}` : `Upgrades to ${to}: ${lowerFirst(upgradeWhy)}.`);
  if (siegeWhy) {
    const why = siegeWhy.replace(/^Siege: /, '');
    lines.push(why.startsWith('Siege ') ? `${why.replace(/\.$/, '')}.` : `Siege: ${lowerFirst(why)}.`);
  }
  return lines;
}
