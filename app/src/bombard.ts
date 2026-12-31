// Bombarding what has no defence left (rules 141, core `rules::bombard`): a city at 0 health with nobody
// inside loses 1 population to every ranged shot or air strike, but never its last one: only a melee unit
// finishes such a city, by capturing it (#4380). One place for the map banner, the city card and the Guide, so they never disagree.
import { hexEq } from './hex';
import type { BattleForecast, CityView, Hex, Order, PlayerView } from './types';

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

/** The city card's line for an exposed city: for its owner, what to do; for anyone else, what a hit does. Another empire's unit inside may defend it, so the card then says nothing. */
export function cityExposedLine(view: Pick<PlayerView, 'me' | 'units' | 'players'>, city: CityView): string | null {
  if (!cityExposed(view, city) || view.units.some((u) => u.military && hexEq(u.pos, city.pos))) return null;
  const team = (id: number) => view.players.find((p) => p.id === id)?.team;
  const last = cityAtFloor(view, city);
  if (team(city.owner) === team(view.me)) return last ? 'Undefended: an enemy melee unit can capture it. Move a unit in.' : 'Undefended: each hit kills 1 population, down to 1. Move a unit in: it takes the hits first.';
  return last ? "Undefended: ranged attacks can't kill its last population. Move a melee unit in to take it." : 'Undefended: each hit kills 1 population, down to 1. A melee unit can capture it.';
}

/**
 * A forecast of a hit on an exposed city, with your other shots and strikes on it this turn counted first (`orders`: the accepted
 * ones). Each kills 1 population down to the last, so a hit they leave nothing for is wasted, and its forecast says so. An Air
 * Defence stops one of the strikes, which then kills nobody.
 */
export function afterOrderedHits<F extends Pick<BattleForecast, 'bombard'>>(f: F, view: Pick<PlayerView, 'cities' | 'aircraft' | 'me'>, orders: readonly Order[], unit: number, target: Hex): F {
  const b = f.bombard;
  if (!b || b.camp) return f;
  const strikes = orders.flatMap((o) => (o.type === 'AirStrike' && o.plane !== unit && hexEq(o.target, target) ? [o.plane] : []));
  const shots = orders.filter((o) => o.type === 'RangedAttack' && o.unit !== unit && hexEq(o.target, target)).length;
  const stopped = view.cities.some((c) => hexEq(c.pos, target) && c.has_air_defence)
    && strikes.some((id) => view.aircraft?.some((a) => a.id === id && a.owner === view.me && a.kind !== 'StealthBomber'));
  const earlier = Math.min(shots + strikes.length - (stopped ? 1 : 0), Math.max(0, b.population - 1));
  if (earlier <= 0) return f;
  return { ...f, bombard: { ...b, earlier, population_lost: Math.min(b.population_lost, Math.max(0, b.population - 1 - earlier)) } };
}
