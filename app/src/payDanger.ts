// Why paying an Age card now would be dangerous. The advisor's card tips, the top bar's chip and the end-turn check
// all read this, so none of them presses a payment the others warn against (issue 2107).
import { distance } from './hex';
import { headNameIfMet, isTeamAlive } from './empires';
import { counted, pluralName } from './plural';
import { ownerName } from './barbarians';
import { isThreat } from './diplomacy';
import type { PlayerView } from './types';

const rivalTeam = (v: PlayerView, owner: number) => v.players.find((p) => p.id === owner)?.team !== v.team;

/** A team's army points: an ally's army counts as yours, and a rival's team counts as one. */
export const teamArmy = (v: PlayerView, team: number): number => v.players.filter((p) => p.alive && p.team === team).reduce((n, p) => n + (p.army ?? 0), 0);

/** The rival with a much larger army (1.5 times yours, and at least 10 more) close to your cities, from turn 10. */
export function strongerRivalClose(v: PlayerView) {
  if (v.turn < 10) return null;
  const mine = teamArmy(v, v.team);
  const cities = v.cities.filter((c) => c.owner === v.me);
  const close = (owner: number) => v.cities.some((c) => c.owner === owner && cities.some((own) => distance(own.pos, c.pos) <= 10))
    || v.units.some((u) => u.owner === owner && u.military && cities.some((own) => distance(own.pos, u.pos) <= 6));
  return v.players.filter((p) => p.alive && rivalTeam(v, p.id) && teamArmy(v, p.team) >= Math.max(mine * 1.5, mine + 10) && close(p.id))
    .sort((a, b) => teamArmy(v, b.team) - teamArmy(v, a.team))[0] ?? null;
}

/**
 * Why paying an Age card now would be dangerous, or null when it is safe: a War, enemy units near a city, or a much
 * stronger army close by. A card's price weakens its payer for a while, and every rival sees the payment.
 */
export function payDanger(v: PlayerView): string | null {
  const war = v.diplomacy?.relations.find((r) => r.state === 'War' && [r.a, r.b].includes(v.team) && isTeamAlive(v, r.a === v.team ? r.b : r.a));
  if (war) return `You are at War with ${headNameIfMet(v, war.a === v.team ? war.b : war.a)}.`;
  const cities = v.cities.filter((c) => c.owner === v.me);
  const enemies = v.units.filter((u) => u.military && u.hp > 0 && rivalTeam(v, u.owner) && isThreat(v, u.owner));
  const near = cities.map((city) => ({ city, units: enemies.filter((u) => distance(u.pos, city.pos) <= 6) })).filter((x) => x.units.length).sort((a, b) => b.units.length - a.units.length)[0];
  if (near?.units[0]) {
    const owner = ownerName(v, near.units[0].owner);
    return `${owner} ${pluralName(owner) ? 'have' : 'has'} ${counted(near.units.length, 'military unit')} near ${near.city.name}.`;
  }
  return strongerRivalClose(v) ? 'A rival close to you has a much larger army.' : null;
}
