// What Byzantium's cities send to the capital under the "New rules for peoples" test (core `capital_supply`).
import type { CityView, PlayerView, SupplyLine } from './types';

const amounts = (l: Pick<SupplyLine, 'food' | 'production'>) => `${l.production} Production and ${l.food} Food`;

/** The line on a city's panel, and the rows behind it: what it sends, or what the capital receives from each city. */
export function supplyText(view: Pick<PlayerView, 'cities'>, city: CityView): { line: string; rows: string[] } | null {
  const supply = city.detail?.capital_supply;
  if (!supply) return null;
  const name = (id: number) => view.cities.find((c) => c.id === id)?.name ?? 'your capital';
  const { to, from = [], road_food } = supply;
  if (to) {
    return {
      line: `Sends ${amounts(to)} to ${name(to.city)} each turn.`,
      rows: [
        'Every Byzantine city sends half its Production and half its surplus Food to the capital.',
        to.road ? 'Roads join the two cities, so the Food gets the road bonus.' : `Join ${city.name} to ${name(to.city)} by road for a bonus on the Food.`,
      ],
    };
  }
  if (!from.length) return null;
  const sum = (k: 'food' | 'production') => from.reduce((n, l) => n + l[k], 0);
  return {
    line: `Receives ${amounts({ food: sum('food') + road_food, production: sum('production') })} from ${from.length} ${from.length === 1 ? 'city' : 'cities'} each turn.`,
    rows: [
      ...from.map((l) => `${name(l.city)} sends ${amounts(l)}${l.road ? '' : ' (no road)'}.`),
      road_food > 0 ? `Roads add ${road_food} Food.` : '',
    ].filter(Boolean),
  };
}
