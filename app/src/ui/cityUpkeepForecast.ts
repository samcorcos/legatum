import { ownedCityCount } from '../limitedWars';
import { returnsHome } from '../foreignCity';
import type { CityView, PlayerView } from '../types';

function ordinal(n: number): string {
  const suffix = n % 100 >= 11 && n % 100 <= 13 ? 'th'
    : n % 10 === 1 ? 'st' : n % 10 === 2 ? 'nd' : n % 10 === 3 ? 'rd' : 'th';
  return `${n}${suffix}`;
}

function upkeepForecast(view: PlayerView, when: 'found' | 'peace' | 'now'): string | null {
  const added = view.added_city_upkeep ?? 0;
  if (added <= 0) return null;
  const number = ownedCityCount(view) + 1;
  const rises = `pkeep rises ${added} Gold a turn (your ${ordinal(number)} city).`;
  return when === 'peace' ? `If you keep it, u${rises}` : when === 'now' ? `U${rises}`
    : `City upkeep: −${added} Gold a turn (${ordinal(number)} city)`;
}

/** The core quotes the cost; the view supplies the owned-city count for the ordinal. A cost, so it carries the minus sign. */
export const cityUpkeepForecast = (view: PlayerView): string | null => upkeepForecast(view, 'found');

/** The capture forecast's line. Your own city costs upkeep again at once, a rival's only once a Peace lets you keep it, and one freed for another empire never. */
export const captureUpkeepForecast = (view: PlayerView, city: Pick<CityView, 'occupied_from'>, captor: number): string | null =>
  city.occupied_from === captor ? upkeepForecast(view, 'now') : returnsHome(view, city, captor) ? null : upkeepForecast(view, 'peace');
