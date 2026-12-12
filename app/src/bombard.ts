// Bombarding what has no defence left (rules 141, core `rules::bombard`): a city at 0 health with nobody
// inside loses 1 population to every ranged shot or air strike, and the hit on its last population destroys
// it. One place for the map banner, the city card and the Guide, so they never disagree.
import { hexEq } from './hex';
import type { CityView, PlayerView } from './types';

/** The rule, board-game short, for tooltips and the Guide's summary line. */
export const BOMBARD_RULE = 'A city at 0 health with nobody inside loses 1 population to each shot or air strike.';

/** Rules 144, board-game short: an air strike's overkill on a fallen city's garrison reaches its people. */
export const OVERKILL_RULE = 'An air strike that kills the last defender of a city at 0 health, with damage to spare, also kills 1 population.';

/** A city the viewer sees at 0 health with no military unit of its side inside: the next hit kills population. */
export function cityExposed(view: Pick<PlayerView, 'units' | 'players'>, city: Pick<CityView, 'pos' | 'hp' | 'owner' | 'visible'>): boolean {
  if (!city.visible || city.hp > 0) return false;
  const team = (id: number) => view.players.find((p) => p.id === id)?.team;
  return !view.units.some((u) => u.military && hexEq(u.pos, city.pos) && team(u.owner) === team(city.owner));
}

/** The city card's line for an exposed city: for its owner, what to do; for anyone else, what a hit does. */
export function cityExposedLine(view: Pick<PlayerView, 'me' | 'units' | 'players'>, city: CityView): string | null {
  if (!cityExposed(view, city)) return null;
  const team = (id: number) => view.players.find((p) => p.id === id)?.team;
  return team(city.owner) === team(view.me)
    ? 'Undefended: each hit kills 1 population. Move a unit in to protect it.'
    : city.population <= 1 ? 'Undefended: the next hit destroys it.' : 'Undefended: each hit kills 1 population. The last hit destroys it.';
}
