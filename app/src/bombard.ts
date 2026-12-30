// Bombarding what has no defence left (rules 141, core `rules::bombard`): a city at 0 health with nobody
// inside loses 1 population to every ranged shot or air strike, but never its last one: only a ground unit
// finishes such a city, by capturing it (#4380). One place for the map banner, the city card and the Guide, so they never disagree.
import { hexEq } from './hex';
import type { CityView, PlayerView } from './types';

/** The rule, board-game short, for tooltips and the Guide's summary line. */
export const BOMBARD_RULE = 'A city at 0 health with nobody inside loses 1 population to each shot or air strike, but never its last.';

/** A city the viewer sees at 0 health with no military unit of its side inside: the next hit kills population. */
export function cityExposed(view: Pick<PlayerView, 'units' | 'players'>, city: Pick<CityView, 'pos' | 'hp' | 'owner' | 'visible'>): boolean {
  if (!city.visible || city.hp > 0) return false;
  const team = (id: number) => view.players.find((p) => p.id === id)?.team;
  return !view.units.some((u) => u.military && hexEq(u.pos, city.pos) && team(u.owner) === team(city.owner));
}

/** An exposed city down to its last population: no shot or air strike can hurt it (core `bombard::POPULATION_FLOOR`). */
export function cityAtFloor(view: Pick<PlayerView, 'units' | 'players'>, city: Pick<CityView, 'pos' | 'hp' | 'owner' | 'visible' | 'population'>): boolean {
  return city.population <= 1 && cityExposed(view, city);
}

/** The city card's line for an exposed city: for its owner, what to do; for anyone else, what a hit does. */
export function cityExposedLine(view: Pick<PlayerView, 'me' | 'units' | 'players'>, city: CityView): string | null {
  if (!cityExposed(view, city)) return null;
  const team = (id: number) => view.players.find((p) => p.id === id)?.team;
  const last = cityAtFloor(view, city);
  if (team(city.owner) === team(view.me)) return last ? 'Undefended: an enemy ground unit can capture it. Move a unit in.' : 'Undefended: each hit kills 1 population, down to 1. Move a unit in: it takes the hits first.';
  return last ? "Undefended: ranged attacks can't kill its last population. Capture it with a ground unit." : 'Undefended: each hit kills 1 population, down to 1. A ground unit can capture it.';
}
