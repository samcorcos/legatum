// Pure helpers for Industry (Beta) Provinces, standing programmes, opt-in manual overrides,
// and Annex / Occupy / Raze conquest dispositions (core `provinces`, #3333).
import { itemName } from './data';
import { hexEq } from './hex';
import type {
  CityDisposition,
  CityDispositionChoice,
  CityId,
  CityView,
  Faction,
  Order,
  PlayerView,
  ProvinceProgramme,
  ProvinceView,
} from './types';

export const PROVINCE_PROGRAMMES: readonly ProvinceProgramme[] = ['Develop', 'Industrialize', 'Fortify'];

export function programmeSummary(programme: ProvinceProgramme, faction?: Faction): string {
  const roadworks = itemName({ kind: 'Building', building: 'Roadworks' }, faction);
  switch (programme) {
    case 'Develop':
      return 'Repairs pillaged tiles, matches Seat Pattern, then improves tiles.';
    case 'Industrialize':
      return `Improves strategic deposits, builds Production and ${roadworks}, then Pattern.`;
    case 'Fortify':
      return 'Builds available defences, then matches the Seat’s Pattern.';
  }
}

export function pendingDispositionOrder(
  orders: readonly Order[],
  cityId: CityId,
): Extract<Order, { type: 'SetCityDisposition' }> | undefined {
  return orders.findLast(
    (o): o is Extract<Order, { type: 'SetCityDisposition' }> =>
      o.type === 'SetCityDisposition' && o.city === cityId,
  );
}

export function isUnannexedOutpost(city: Pick<CityView, 'detail'>): boolean {
  const disp = city.detail?.disposition;
  return disp === 'Pending' || disp === 'Occupied';
}

/** Food the city's people eat a turn. An outpost not yet annexed and a city in resistance neither eat nor grow (core `rules::cities`). */
export function foodEaten(city: Pick<CityView, 'population' | 'detail'>): number {
  return isUnannexedOutpost(city) || (city.detail?.resistance ?? 0) > 0 ? 0 : 2 * city.population;
}

export function effectiveDisposition(
  city: Pick<CityView, 'id' | 'detail'>,
  orders: readonly Order[],
): CityDisposition {
  const pending = pendingDispositionOrder(orders, city.id);
  if (pending) {
    return pending.disposition === 'Occupy' ? 'Occupied' : 'Annexed';
  }
  return city.detail?.disposition ?? 'Annexed';
}

export function hasAnsweredDisposition(
  city: Pick<CityView, 'id' | 'detail'>,
  orders: readonly Order[],
): boolean {
  if (city.detail?.disposition !== 'Pending') return true;
  if (pendingDispositionOrder(orders, city.id)) return true;
  return orders.some((o) => o.type === 'Raze' && o.city === city.id && o.razing !== false);
}

export function effectiveProvinceSeat(
  city: Pick<CityView, 'id' | 'detail'>,
  orders: readonly Order[],
): boolean {
  const pending = orders.findLast(
    (o): o is Extract<Order, { type: 'SetProvinceSeat' }> =>
      o.type === 'SetProvinceSeat' && o.city === city.id,
  );
  return pending ? pending.active : Boolean(city.detail?.province_seat);
}

export function effectiveProvinceProgramme(
  seatId: CityId,
  view: Pick<PlayerView, 'provinces'>,
  orders: readonly Order[],
): ProvinceProgramme {
  const pending = orders.findLast(
    (o): o is Extract<Order, { type: 'SetProvinceProgramme' }> =>
      o.type === 'SetProvinceProgramme' && o.seat === seatId,
  );
  if (pending) return pending.programme;
  return view.provinces?.find((p) => p.seat === seatId)?.programme ?? 'Develop';
}

export function effectiveProvinceOverride(
  city: Pick<CityView, 'id' | 'detail'>,
  orders: readonly Order[],
): boolean {
  const pending = orders.findLast(
    (o): o is Extract<Order, { type: 'SetCityProvinceOverride' }> =>
      o.type === 'SetCityProvinceOverride' && o.city === city.id,
  );
  return pending ? pending.manual : Boolean(city.detail?.province_manual_override);
}

export function provinceForSeat(
  view: Pick<PlayerView, 'provinces'>,
  seatId: CityId,
): ProvinceView | undefined {
  return view.provinces?.find((p) => p.seat === seatId);
}

/** True when `city` is an Annexed member of a Province operating in abstracted Option B2 mode (not manually overridden). */
export function isProvinceManagedMember(
  view: Pick<PlayerView, 'me' | 'rule_experiments' | 'provinces'>,
  city: Pick<CityView, 'id' | 'owner' | 'detail'>,
  orders: readonly Order[],
): boolean {
  if (city.owner === view.me && city.detail?.colony) return true;
  if (!view.rule_experiments?.provinces || city.owner !== view.me || !city.detail) return false;
  if (effectiveDisposition(city, orders) !== 'Annexed') return false;
  if (effectiveProvinceSeat(city, orders)) return false;
  const seatId = city.detail.province_of ?? null;
  if (seatId === null) return false;
  // If the governing Seat is queued to retire this turn, the member leaves provincial management.
  const seatRetiring = orders.findLast(
    (o): o is Extract<Order, { type: 'SetProvinceSeat' }> =>
      o.type === 'SetProvinceSeat' && o.city === seatId,
  );
  if (seatRetiring && !seatRetiring.active) return false;
  return !effectiveProvinceOverride(city, orders);
}

/** True when core's provincial scheduler has a legal paid build ready for this idle member city under its Seat's active programme. */
export function provinceWillScheduleBuild(
  view: Pick<PlayerView, 'me' | 'rule_experiments' | 'provinces'>,
  city: Pick<CityView, 'id' | 'owner' | 'detail'>,
  orders: readonly Order[],
): boolean {
  if (city.owner === view.me && city.detail?.colony) return true;
  if (!isProvinceManagedMember(view, city, orders)) return false;
  // Core (`schedule_member_builds_except`) skips any city that has an explicit production order this turn.
  if (orders.some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id)) {
    return false;
  }
  const seatId = city.detail?.province_of;
  if (seatId == null) return false;
  const programme = effectiveProvinceProgramme(seatId, view, orders);
  return Boolean(city.detail?.province_scheduled_programmes?.includes(programme));
}

export function canEstablishProvinceSeat(
  view: Pick<PlayerView, 'me' | 'rule_experiments' | 'research' | 'finished'>,
  city: Pick<CityView, 'id' | 'owner' | 'razing' | 'detail'>,
  orders: readonly Order[],
): boolean {
  if (view.finished || !view.rule_experiments?.provinces || city.owner !== view.me || !city.detail) {
    return false;
  }
  if (effectiveProvinceSeat(city, orders)) return false;
  if (effectiveDisposition(city, orders) !== 'Annexed') return false;
  if (city.detail.resistance > 0 || city.razing) return false;
  if (!view.research.known.includes('Feudalism')) return false;
  return city.detail.buildings.includes('Roadworks');
}

export function outpostGarrisoned(view: Pick<PlayerView, 'me' | 'units'>, city: Pick<CityView, 'pos'>): boolean {
  return view.units.some((u) => u.owner === view.me && u.military && hexEq(u.pos, city.pos));
}

export function withProvinceSeat(
  orders: readonly Order[],
  city: CityId,
  active: boolean,
  current: boolean,
): Order[] {
  const rest = orders.filter((o) => !(o.type === 'SetProvinceSeat' && o.city === city));
  return active === current ? rest : [...rest, { type: 'SetProvinceSeat', city, active }];
}

export function withProvinceProgramme(
  orders: readonly Order[],
  seat: CityId,
  programme: ProvinceProgramme,
  current: ProvinceProgramme,
): Order[] {
  const rest = orders.filter((o) => !(o.type === 'SetProvinceProgramme' && o.seat === seat));
  return programme === current ? rest : [...rest, { type: 'SetProvinceProgramme', seat, programme }];
}

export function withProvinceOverride(
  orders: readonly Order[],
  city: CityId,
  manual: boolean,
  current: boolean,
): Order[] {
  const rest = orders.filter((o) => !(o.type === 'SetCityProvinceOverride' && o.city === city));
  return manual === current ? rest : [...rest, { type: 'SetCityProvinceOverride', city, manual }];
}

export function withCityDisposition(
  orders: readonly Order[],
  city: CityId,
  disposition: CityDispositionChoice,
): Order[] {
  return [
    ...withoutCityDisposition(orders, city),
    { type: 'SetCityDisposition', city, disposition },
  ];
}

export function withoutCityDisposition(orders: readonly Order[], city: CityId): Order[] {
  return orders.filter((o) => !(o.type === 'SetCityDisposition' && o.city === city));
}
