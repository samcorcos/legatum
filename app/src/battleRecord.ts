// A unit's battle record and the story of its earned name (core `rules::battle_record`).
import type { BattleRecord, NameDeed } from './types';

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** "4 battles · 2 enemies destroyed · 1 city taken"; null for a unit that has not fought. */
export function recordLine(record: BattleRecord | null | undefined): string | null {
  const battles = record?.battles ?? 0, kills = record?.kills ?? 0, cities = record?.cities ?? 0;
  if (!battles && !cities) return null;
  return [
    plural(battles, 'battle', 'battles'),
    kills ? `${plural(kills, 'enemy', 'enemies')} destroyed` : null,
    cities ? `${plural(cities, 'city', 'cities')} taken` : null,
  ].filter(Boolean).join(' · ');
}

/** Why a unit carries its earned name, in one sentence. */
export function deedStory(deed: NameDeed, place: string): string {
  switch (deed) {
    case 'TookCity': return `Named for the taking of ${place}.`;
    case 'Destroyed': return `Named for the enemies it destroyed near ${place}.`;
    case 'HeldGround': return `Named for its stand at ${place}.`;
  }
}
