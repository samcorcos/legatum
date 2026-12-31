// A rival's city seen from your side: where you stand with its empire, and whether the unit you had selected can attack
// it from here (the foreign city card, ui/ForeignCityActions.tsx). No JSX.
import { isBarbarian } from './barbarians';
import { attacksInMelee, isNoGoldPlayer } from './data';
import { atWar, relationWith, warDeclaration } from './diplomacy';
import { declaredWarTeams, empireIfMet, unmetPlayer } from './empires';
import { distance } from './hex';
import { ownedCityCount } from './limitedWars';
import { withThe } from './resources';
import type { CityView, Order, PlayerView, UnitId } from './types';

/** Where you stand with a rival city's empire and whether the selected unit can attack it; null for other cities. */
export function foreignCityChoice(view: PlayerView, city: CityView, attackerId: UnitId | null, orders: Order[], errors?: readonly { index: number }[]) {
  const owner = view.players.find((p) => p.id === city.owner);
  if (!owner || owner.team === view.team || isBarbarian(city.owner) || view.finished) return null;
  const team = owner.team;
  const relation = relationWith(view, team);
  const state = view.diplomacy?.legacy ? 'War' : relation?.state ?? 'Peace';
  const atWar = state === 'War';
  const war = warDeclaration(view, team);
  const declared = !atWar && 'action' in war && declaredWarTeams(orders, errors).includes(team);
  const unit = attackerId === null ? undefined : view.units.find((u) => u.id === attackerId && u.owner === view.me && u.military);
  // A Keshig shoots or charges; the card's attack is the charge (it can take the city), the shot a second button.
  const bow = !!unit && unit.ranged > 0 && attacksInMelee(unit.kind);
  const ranged = !!unit && unit.ranged > 0 && !bow;
  const tiles = unit ? distance(unit.pos, city.pos) : 0;
  const reach = ranged ? unit!.range : Math.max(1, unit?.max_moves ?? 0);
  const inRange = !!unit && tiles <= reach;
  const canShoot = bow && tiles <= unit!.range && (atWar || declared || 'action' in war);
  return { team, relation, state, atWar, war, declared, unit, ranged, bow, canShoot, tiles, reach, inRange,
    /** An attack at hand: the card's primary action, so the turn's own call to action steps back. */
    canAttack: inRange && (atWar || declared || 'action' in war) };
}

/** What taking a friend's captured city does, or null for any other city. */
export function freedLine(view: PlayerView, city: Pick<CityView, 'freed_for'>): string | null {
  const home = city.freed_for;
  return home == null ? null : `Taking it returns it to ${withThe(empireIfMet(view, home))}`;
}

/**
 * Limited wars: taking this city sends it home whole, to a legal owner you are not at War with (core `forecast::returns_home`).
 */
export function returnsHome(view: PlayerView, city: Pick<CityView, 'occupied_from'>, captor = view.me): boolean {
  return city.occupied_from != null && !atWar(view, city.occupied_from, captor);
}

/** Your own city's capture bounty shows from this many Gold (playtest-6 H4: "~1 Gold" was noise). */
export const OWN_BOUNTY_SHOWN = 25;

/** A Swiss city's Gold at risk, paid as Food to Inca captors. Hide small domestic
 * amounts and never reveal a city owner through the bounty before contact. */
export function captureBounty(view: PlayerView, city: Pick<CityView, 'owner' | 'visible' | 'capture_bounty'>): number | null {
  if (!city.visible || unmetPlayer(view, city.owner) || city.capture_bounty === undefined || city.capture_bounty === null) return null;
  return city.owner === view.me && city.capture_bounty < OWN_BOUNTY_SHOWN ? null : city.capture_bounty;
}

/** What a Swiss city's bounty is to you: Gold, or for an Inca captor Food in their nearest city, null with none to take it. */
export function bountyUnit(view: PlayerView, city: Pick<CityView, 'owner'>): 'Gold' | 'Food' | null {
  if (!isNoGoldPlayer(view) || view.players.find((p) => p.id === city.owner)?.team === view.team) return 'Gold';
  return ownedCityCount(view) > 0 ? 'Food' : null;
}
