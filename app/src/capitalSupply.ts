// Byzantium (core `capital_supply`): what its cities send to the capital, and
// how far the capital works its land.
import { RULES, WORK_RADIUS } from './data';
import type { CityView, PlayerView, SupplyLine } from './types';

/** How far from its centre a city works the tiles it owns (core `capital_supply::reach`). */
export function cityReach(view: Pick<PlayerView, 'players' | 'rule_experiments'>, city: Pick<CityView, 'owner' | 'is_capital'>): number {
  return city.is_capital
    && view.players.find((p) => p.id === city.owner)?.faction === 'Byzantium'
    && !view.rule_experiments?.faction_rules_off?.includes('byzantium_capital_supply')
    ? RULES.territory.capitalReach : WORK_RADIUS;
}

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
        'Every other Byzantine city sends half its Production and half its surplus Food to the capital.',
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
