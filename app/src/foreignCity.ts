// A rival's city seen from your side: where you stand with its empire, and whether the unit you had selected can attack
// it from here (the desktop's foreign city card, ui/ForeignCityActions.tsx, and the phone's city tray for a city that is
// not yours, mobile/trays/CityLookTray.tsx). No JSX.
import { isBarbarian } from './barbarians';
import { attacksInMelee, isNoGoldPlayer, RULES } from './data';
import { atWar, relationWith, warDeclaration } from './diplomacy';
import { declaredWarTeams, empireIfMet, unmetPlayer } from './empires';
import { distance } from './hex';
import { withThe } from './resources';
import type { CityView, Order, PlayerId, PlayerView, UnitId } from './types';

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

/** The ally or teammate this city goes back to, whole, if you take it (core `forecast::freed_for`); null for any other city. */
export function freedFor(view: PlayerView, city: Pick<CityView, 'freed_for'>): PlayerId | null {
  return city.freed_for != null && !atWar(view, city.freed_for, view.me) ? city.freed_for : null;
}

/** What taking a friend's captured city does, or null for any other city. */
export function freedLine(view: PlayerView, city: Pick<CityView, 'freed_for'>): string | null {
  const home = freedFor(view, city);
  return home === null ? null : `Taking it returns it to ${withThe(empireIfMet(view, home))}`;
}

/** Whether you can't keep this city: you free it for a friend, or retake your own by law (core `forecast::returns_home`). */
export function returnsHome(view: PlayerView, city: Pick<CityView, 'occupied_from' | 'freed_for'>): boolean {
  return city.occupied_from === view.me || freedFor(view, city) !== null;
}

/**
 * What taking this city does when you are the Celts (rules 160): any city you did not found burns for Gold, but an
 * original capital is kept like any capture and never burnt. Null for anyone else, and for a city you founded.
 */
export function celticCapture(view: PlayerView, city: Pick<CityView, 'owner' | 'population' | 'original_capital' | 'founder' | 'occupied_from' | 'freed_for'>): { burns: boolean; gold: number; line: string } | null {
  if (view.players.find((p) => p.id === view.me)?.faction !== 'Celts' || city.owner === view.me || city.founder === view.me || returnsHome(view, city)) return null;
  if (city.original_capital) return { burns: false, gold: 0, line: 'Taking it keeps it: an original capital is never burnt' };
  const gold = RULES.celtsSackGoldPerPopulation * city.population;
  return { burns: true, gold, line: `Taking it burns it: +${gold} Gold` };
}

/** Your own city's capture bounty shows from this many Gold (playtest-6 H4: "~1 Gold" was noise). */
export const OWN_BOUNTY_SHOWN = 25;

/**
 * About how much Gold a captor takes with this city (core `capture_bounty`: a Switzerland city pays from its
 * treasury), or null: none, out of sight, an owner you have not met (only a Swiss city pays, so it would name them), a viewer with no Gold, or your own city's bounty too small to defend over.
 */
export function captureBounty(view: PlayerView, city: Pick<CityView, 'owner' | 'visible' | 'capture_bounty'>): number | null {
  if (isNoGoldPlayer(view) || !city.visible || unmetPlayer(view, city.owner) || city.capture_bounty === undefined || city.capture_bounty === null) return null;
  return city.owner === view.me && city.capture_bounty < OWN_BOUNTY_SHOWN ? null : city.capture_bounty;
}
