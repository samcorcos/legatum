// The raze toggle on one of your captured cities (core `Order::Raze { city, razing }`, rules 151 and 160): where the
// toggle stands after this turn's orders, and the order edits that turn it on, stop it, or take back either. The desktop
// city panel (ui/CityPanel.tsx) and the phone's city page (mobile/pages/CityPage.tsx) both give these orders. No JSX.
import type { CityView, Order } from './types';

/** off: not razing and nothing queued; starting: Raze ordered this turn; on: razing; stopping: Stop ordered this turn. */
export type RazeStep = 'off' | 'starting' | 'on' | 'stopping';

/** This turn's raze order for a city, if any. */
export const queuedRaze = (orders: readonly Order[], city: number): Extract<Order, { type: 'Raze' }> | undefined =>
  orders.find((o): o is Extract<Order, { type: 'Raze' }> => o.type === 'Raze' && o.city === city);

/** Where the toggle stands once this turn's orders apply. */
export function razeStep(city: Pick<CityView, 'id' | 'razing'>, orders: readonly Order[]): RazeStep {
  const queued = queuedRaze(orders, city.id);
  if (city.razing) return queued && queued.razing === false ? 'stopping' : 'on';
  return queued && queued.razing !== false ? 'starting' : 'off';
}

/** Turn razing on (`true`) or off (`false`) at the turn's end, replacing any earlier raze order for the city. */
export const withRaze = (orders: readonly Order[], city: number, razing: boolean): Order[] =>
  [...withoutRaze(orders, city), { type: 'Raze', city, razing }];

/** Take back this turn's raze order (Undo). */
export const withoutRaze = (orders: readonly Order[], city: number): Order[] =>
  orders.filter((o) => !(o.type === 'Raze' && o.city === city));

/** Why a city of yours offers no Raze: never for an original capital (rules 160); otherwise only a city you captured. */
export function razeOffered(city: Pick<CityView, 'original_capital'> & { detail?: { captured?: boolean } | null }): 'yes' | 'capital' | 'no' {
  if (!city.detail?.captured) return 'no';
  return city.original_capital ? 'capital' : 'yes';
}
