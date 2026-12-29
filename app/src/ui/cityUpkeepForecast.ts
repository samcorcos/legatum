import { ownedCityCount } from '../limitedWars';
import type { PlayerView } from '../types';

function ordinal(n: number): string {
  const suffix = n % 100 >= 11 && n % 100 <= 13 ? 'th'
    : n % 10 === 1 ? 'st' : n % 10 === 2 ? 'nd' : n % 10 === 3 ? 'rd' : 'th';
  return `${n}${suffix}`;
}

function upkeepForecast(view: PlayerView, capture: boolean): string | null {
  const added = view.added_city_upkeep ?? 0;
  if (added <= 0) return null;
  const number = ownedCityCount(view) + 1;
  return capture ? `If you ${view.rule_experiments?.limited_wars ? 'keep' : 'take'} it, upkeep rises ${added} Gold a turn (your ${ordinal(number)} city).`
    : `City upkeep: −${added} Gold a turn (${ordinal(number)} city)`;
}

/** The core quotes the cost; the view supplies the owned-city count for the ordinal. A cost, so it carries the minus sign. */
export const cityUpkeepForecast = (view: PlayerView): string | null => upkeepForecast(view, false);

/** The capture forecast's line: the upkeep applies only if the attack takes the city, and in Limited wars only once a Peace lets you keep it. */
export const captureUpkeepForecast = (view: PlayerView): string | null => upkeepForecast(view, true);
