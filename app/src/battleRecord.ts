// A unit's battle record and the story of its earned name (core `rules::battle_record`).
import type { BattleRecord, NameDeed } from './types';

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export type TallyKind = 'battle' | 'kill' | 'city';

/** How each kind of tally mark reads aloud: "3 enemies destroyed". */
export const tallyLabel: Record<TallyKind, (n: number) => string> = {
  battle: (n) => plural(n, 'battle', 'battles'),
  kill: (n) => `${plural(n, 'enemy', 'enemies')} destroyed`,
  city: (n) => `${plural(n, 'city', 'cities')} taken`,
};

/** "4 battles · 2 enemies destroyed · 1 city taken"; null for a unit that has not fought. */
export function recordLine(record: BattleRecord | null | undefined): string | null {
  const battles = record?.battles ?? 0, kills = record?.kills ?? 0, cities = record?.cities ?? 0;
  if (!battles && !cities) return null;
  return [battles ? tallyLabel.battle(battles) : null, kills ? tallyLabel.kill(kills) : null, cities ? tallyLabel.city(cities) : null].filter(Boolean).join(' · ');
}

/** Why a unit carries its earned name, in one sentence. An aircraft never takes a city: it is named for its kills or its sorties. */
export function deedStory(deed: NameDeed, place: string, air = false): string {
  if (air) return deed === 'Destroyed' ? `Earned for the enemies it destroyed near ${place}.` : `Earned on its sorties over ${place}.`;
  switch (deed) {
    case 'TookCity': return `Named for the taking of ${place}.`;
    case 'Destroyed': return `Named for the enemies it destroyed near ${place}.`;
    case 'HeldGround': return `Named for its stand at ${place}.`;
  }
}
