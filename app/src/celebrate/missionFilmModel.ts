// Historical film moments when a player newly begins a mission that has its own film (#5330).
// Missions without a film, reduced motion, Map animations off, or failed loads return straight to the map (deliberate
// exception to first-unit intros: the player has just read the mission card and VpTakeover celebrates completion).
// "Seen" is kept per game scope (local campaign or online gameId via `filmScope.ts`), seat and mission slot so stopping
// and beginning again, moving a mission, reloading, or observing never replays it. Pure model; no JSX.
import type { Event, Faction, PlayerView } from '../types';
import { filmUrl } from './filmManifest';
import type { Moment } from './moments';

export interface MissionFilmCopy {
  kicker: string;
  title: string;
  line: string;
}

export interface MissionFilmCard extends MissionFilmCopy {
  /** Logical manifest film ID, e.g. `missions/mongols-2-2`. */
  id: string;
  /** Stable slot key, e.g. `mongols-2-2`. */
  key: string;
  faction: Faction;
  chapter: number;
  route: number;
}

/** Captions state literally what each film shows (no glorifying, no lecturing, no match-fiction claims). */
export const MISSION_FILMS: Readonly<Record<string, MissionFilmCopy>> = {
  'mongols-2-2': {
    kicker: 'Otrar, 1218',
    title: 'The khan’s merchants were murdered',
    line: 'The shah then executed the khan’s envoy. In the war that followed, Mongol armies massacred people in Merv and Nishapur.',
  },
};

export const missionFilmKey = (faction: Faction, chapter: number, route: number): string =>
  `${faction.toLowerCase()}-${chapter}-${route}`;

export const missionFilmId = (key: string): string => `missions/${key}`;

const storageKey = (campaign: string, seat: number, key: string) => `legatum.missionFilm.${campaign}.${seat}.${key}`;
const storage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };
const seenInMemory = new Set<string>();

/** Whether this game's seat has yet to see this mission's film (and its film exists in the manifest). */
export function missionFilmWanted(campaign: string, seat: number, key: string): boolean {
  if (!Object.hasOwn(MISSION_FILMS, key) || !filmUrl(missionFilmId(key))) return false;
  const full = storageKey(campaign, seat, key);
  if (seenInMemory.has(full)) return false;
  try { return storage()?.getItem(full) !== '1'; } catch { return true; }
}

export function markMissionFilmSeen(campaign: string, seat: number, key: string): void {
  const full = storageKey(campaign, seat, key);
  seenInMemory.add(full);
  try { storage()?.setItem(full, '1'); } catch { /* storage blocked: in-memory set still guards this session */ }
}

/** Tests only. */
export function resetMissionFilms(): void {
  seenInMemory.clear();
}

/**
 * Only the viewer's own newly begun missions (never moves of an already-active mission, teammates, rivals,
 * reloads/first views with `before === null`, or observers).
 */
export function missionBegunMoments(events: readonly Event[], before: PlayerView | null, after: PlayerView): Moment[] {
  if (!before || after.observer) return [];
  const faction = after.players.find((p) => p.id === after.me)?.faction;
  if (!faction) return [];
  const emitted = new Set<string>();
  const out: Moment[] = [];
  events.forEach((event, eventIndex) => {
    if (event.type !== 'MissionBegun' || event.player !== after.me) return;
    // Moving an already-active mission to another city also emits MissionBegun: never play the film on a move.
    const wasActive = before.missions?.some(
      (m) => m.player === after.me && m.chapter === event.chapter && m.route === event.route && m.status === 'active',
    );
    if (wasActive) return;
    const key = missionFilmKey(faction, event.chapter, event.route);
    if (emitted.has(key) || !Object.hasOwn(MISSION_FILMS, key)) return;
    const id = missionFilmId(key);
    if (!filmUrl(id)) return;
    emitted.add(key);
    const copy = MISSION_FILMS[key]!;
    const card: MissionFilmCard = { id, key, faction, chapter: event.chapter, route: event.route, ...copy };
    out.push({
      id: `mission-film:${after.turn}:${after.me}:${key}`,
      eventIndex,
      tier: 'major',
      owner: after.me,
      faction,
      partner: false,
      at: after.cities.find((c) => c.id === event.city)?.pos ?? null,
      kicker: copy.kicker,
      title: copy.title,
      effect: '',
      lore: '',
      details: [],
      deltas: [],
      missionFilm: card,
    });
  });
  return out;
}
