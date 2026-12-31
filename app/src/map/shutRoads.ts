import { distance, tileIndex } from '../hex';
import type { Event, Hex, PlayerView } from '../types';
import { relationWith } from '../diplomacy';
import { unmetSeats } from '../empires';
import { hostile } from './watch';

/**
 * The tiles no caravan goes to this turn, in order: where a fight was seen, and every town under attack. That is the rule for work on
 * Walls (core `rules::cities::walls_work_blocked`): it was attacked in the turn that just ended, or an enemy military unit stands next to it.
 * Only what this seat sees counts, so a caravan that turns round never gives away a unit in the fog.
 */
export function shutTiles(view: PlayerView, events: readonly Event[]): number[] {
  const { width, height, tiles, cities, units } = view;
  const fought: Hex[] = events.flatMap((e): Hex[] => {
    // An aircraft comes from a town far away.
    if (e.type === 'Battle') return e.attacker_at && !e.air_strike ? [e.at, e.attacker_at] : [e.at];
    if (e.type === 'CityRazed' || e.type === 'CityLiberated') return [e.at];
    return e.type === 'CityCaptured' ? cities.filter((c) => c.id === e.city).map((c) => c.pos) : [];
  });
  const unmet: ReadonlySet<number> = view.diplomacy?.legacy ? new Set() : unmetSeats(view);
  const teamOf = (owner: number) => view.players.find((p) => p.id === owner)?.team;
  // A War that is only queued can still be taken back.
  const queued = (a: number, b: number) => { const [x, y] = [teamOf(a), teamOf(b)]; return x !== undefined && y !== undefined && !!relationWith(view, x, y)?.queued; };
  const army = units.filter((u) => u.military && u.hp > 0);
  const besieged = cities.filter((c) => c.detail?.attacked_last_turn || fought.some((h) => distance(h, c.pos) <= 1)
    || army.some((u) => distance(u.pos, c.pos) === 1 && hostile(view, unmet, c.owner, u.owner) && !queued(c.owner, u.owner)));
  const shut = new Set([...fought, ...besieged.map((c) => c.pos)].map((h) => tileIndex(h, width, height)));
  return [...shut].filter((i) => tiles[i]?.explored).sort((a, b) => a - b);
}
