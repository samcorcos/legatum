// The rival whose army is much larger than yours and close by: the advisor's army tip reads this.
import { unmetTeam } from './empires';
import { distance } from './hex';
import type { PlayerView } from './types';

const rivalTeam = (v: PlayerView, owner: number) => v.players.find((p) => p.id === owner)?.team !== v.team;

/** A team's army points: an ally's army counts as yours, and a rival's team counts as one. */
export const teamArmy = (v: PlayerView, team: number): number => v.players.filter((p) => p.alive && p.team === team).reduce((n, p) => n + (p.army ?? 0), 0);

/** The rival with a much larger army (1.5 times yours, and at least 10 more) close to your cities, from turn 10. The strength of an empire you have not met is unknown (#4553). */
export function strongerRivalClose(v: PlayerView) {
  if (v.turn < 10) return null;
  const mine = teamArmy(v, v.team);
  const cities = v.cities.filter((c) => c.owner === v.me);
  const close = (owner: number) => v.cities.some((c) => c.owner === owner && cities.some((own) => distance(own.pos, c.pos) <= 10))
    || v.units.some((u) => u.owner === owner && u.military && cities.some((own) => distance(own.pos, u.pos) <= 6));
  return v.players.filter((p) => p.alive && rivalTeam(v, p.id) && !unmetTeam(v, p.team) && teamArmy(v, p.team) >= Math.max(mine * 1.5, mine + 10) && close(p.id))
    .sort((a, b) => teamArmy(v, b.team) - teamArmy(v, a.team))[0] ?? null;
}
