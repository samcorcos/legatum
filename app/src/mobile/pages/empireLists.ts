// What the phone's Cities and Army list shows (mobile/pages/EmpireListPage.tsx), as data. The city rows are the
// Cities overview's own (citiesOverview.ts: the same numbers the city's tray and page show); this file only chooses the
// one sort a quiet control steps through, and words a unit's row. No JSX.
import { aircraftStatus, unitStatus } from '../../armyStatus';
import { cityRows, DEFAULT_CITY_SORT, nextSort, sortRows, type CityRow, type CitySort, type CitySortKey } from '../../citiesOverview';
import { itemName, unitEraTier } from '../../data';
import { placeName } from '../../empires';
import { tombOnAfterOrders } from '../../goalCities';
import { armyRows, type ArmyOffer } from '../../armyUpgrades';
import type { Order, OrderError, PlayerView, ProductionItem, UnitKind } from '../../types';
import { cityNow } from '../trays/cityCards';

/** The orders a tap on the city list's sort control steps through, each in its natural direction (the desktop
 * table's: names and what needs you run up, the numbers down). Gold is left out for a people with no Gold. */
const CITY_SORTS: { key: CitySortKey; label: string }[] = [
  { key: 'production', label: 'Production' }, { key: 'population', label: 'Population' }, { key: 'food', label: 'Food' },
  { key: 'gold', label: 'Gold' }, { key: 'science', label: 'Science' }, { key: 'defence', label: 'Strength' },
  { key: 'build', label: 'Needs you' }, { key: 'name', label: 'Name' },
];

export const citySorts = (noGold: boolean) => CITY_SORTS.filter((s) => !(noGold && s.key === 'gold'));

/** A sort key in its natural direction. */
export const citySort = (key: CitySortKey): CitySort => nextSort({ key: key === 'name' ? 'build' : 'name', dir: 'asc' }, key);

/** The sort after this one; the list's first sort is the desktop table's default (Production). */
export function nextCitySort(key: CitySortKey, noGold: boolean): CitySortKey {
  const list = citySorts(noGold);
  const i = list.findIndex((s) => s.key === key);
  return list[(i + 1) % list.length]!.key;
}
export const DEFAULT_PHONE_CITY_SORT: CitySortKey = DEFAULT_CITY_SORT.key;

/** What a city is doing, short, in the city tray's own words (trays/cityCards.ts::cityNow). `bad` is a city that needs
 * you: idle, stalled, under attack, with no output, or waiting on something only you can fix. The list draws those rows
 * red, counts them ("2 need you"), and puts them first under Needs you. */
export interface CityDoing { item: ProductionItem | null; text: string; turns: number | null; bad: boolean }

/** A city's doing from its tray line (`cityNow`'s item, name and status), whether it is automated, and whether
 * Egypt's Royal Tomb work is stopping every city. */
export function doingOf(
  now: { item: ProductionItem | null; name: string; status: string },
  automated: boolean,
  tomb: boolean,
  cityStatus?: Pick<CityRow, 'disposition' | 'pendingDisposition' | 'provinceManaged'>,
): CityDoing {
  if (cityStatus?.disposition === 'Pending') {
    if (cityStatus.pendingDisposition) return { item: null, text: cityStatus.pendingDisposition, turns: null, bad: false };
    return { item: null, text: 'Choose disposition', turns: null, bad: true };
  }
  if (cityStatus?.disposition === 'Occupied') {
    if (cityStatus.pendingDisposition) return { item: null, text: cityStatus.pendingDisposition, turns: null, bad: false };
    return { item: null, text: 'Outpost', turns: null, bad: false };
  }
  // Egypt's Royal Tomb work stops every city: an empty one is not idle.
  if (!now.item && tomb) return { item: null, text: 'Royal Tomb', turns: null, bad: false };
  if (!now.item && cityStatus?.provinceManaged) return { item: null, text: 'Province', turns: null, bad: false };
  if (!now.item) return automated ? { item: null, text: 'Automated', turns: null, bad: false } : { item: null, text: 'Idle', turns: null, bad: true };
  const turns = /^(\d+) turns?$/.exec(now.status);
  if (turns) return { item: now.item, text: now.name, turns: Number(turns[1]), bad: false };
  // A queued build that starts when the turn ends is not a problem; any other wait, a stall or no output is.
  // The one-line row cuts the tomb's full name off on a phone, as in the native list (empire_lists.rs).
  const status = now.status.replace(/^Waiting: /, '').replace('the Royal Tomb', 'the tomb');
  return { item: now.item, text: status ? `${now.name} · ${status}` : now.name, turns: null, bad: status !== 'starts at turn end' && /^(Stalled|Under attack|No output|Waiting)/.test(now.status) };
}

export interface CityListRow { row: CityRow; doing: CityDoing }

/** Needs you: the rows drawn red first, then the soonest done, then by name. */
export function sortCityList(rows: CityListRow[], key: CitySortKey): CityListRow[] {
  if (key !== 'build') {
    const order = sortRows(rows.map((r) => r.row), citySort(key)).map((r) => r.id);
    return [...rows].sort((a, b) => order.indexOf(a.row.id) - order.indexOf(b.row.id));
  }
  const rank = (r: CityListRow) => (r.doing.bad ? 0 : 1e6) + (r.doing.turns ?? 1e5);
  return [...rows].sort((a, b) => rank(a) - rank(b) || a.row.name.localeCompare(b.row.name));
}

/** Every city of yours as a list row, its doing worked out once, sorted. */
export function cityList(view: PlayerView, orders: Order[], key: CitySortKey): CityListRow[] {
  const tomb = tombOnAfterOrders(view, orders);
  const rows = cityRows(view, orders).map((row) => {
    const city = view.cities.find((c) => c.id === row.id)!;
    return { row, doing: doingOf(cityNow({ view, city, orders }, !!row.focus), !!row.focus, tomb, row) };
  });
  return sortCityList(rows, key);
}

/** How many rows the list draws red. */
export const needYou = (rows: CityListRow[]) => rows.filter((r) => r.doing.bad).length;

export type ArmySortKey = 'idle' | 'health' | 'era' | 'name';
export const ARMY_SORTS: { key: ArmySortKey; label: string }[] = [
  { key: 'idle', label: 'Needs you' }, { key: 'health', label: 'Health' }, { key: 'era', label: 'Era' }, { key: 'name', label: 'Name' },
];
export function nextArmySort(key: ArmySortKey): ArmySortKey {
  const i = ARMY_SORTS.findIndex((s) => s.key === key);
  return ARMY_SORTS[(i + 1) % ARMY_SORTS.length]!.key;
}

export interface ArmyRow {
  id: number;
  air: boolean;
  kind: UnitKind;
  name: string;
  /** A veteran's own name, beside its kind. */
  named: string | null;
  hp: number;
  /** In a word or two (armyStatus.ts): "Idle", "Fortified", "Order queued". */
  status: string;
  /** "In Bern", "2 tiles NE of Bern", or null far from any city. */
  where: string | null;
  era: number;
  level: number;
  /** The upgrade it can take now (`armyUpgrades.ts`): the row's Upgrade button. Null when there is none to take, or
   * one it cannot afford; a queued one stays, pressed. */
  upgrade: { offer: ArmyOffer; to: string; cost: number | null; queued: boolean } | null;
}

/** The upgrade a row offers: the first it can take now, or the one already queued. */
function rowUpgrade(offers: ArmyOffer[], orders: Order[]): ArmyRow['upgrade'] {
  const queued = offers.find((o) => orders.some((x) => JSON.stringify(x) === JSON.stringify(o.order)));
  const pick = queued ?? offers.find((o) => !o.blocker);
  return pick ? { offer: pick, to: pick.name, cost: pick.cost, queued: !!queued } : null;
}

/** One row per unit and aircraft of yours. */
export function armyList(view: PlayerView, orders: Order[], errors: OrderError[] = []): ArmyRow[] {
  const offers = new Map(armyRows(view, orders, errors).map((r) => [`${r.air}-${r.id}`, r.offers]));
  const upgradeOf = (air: boolean, id: number) => rowUpgrade(offers.get(`${air}-${id}`) ?? [], orders);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = (kind: UnitKind) => itemName({ kind: 'Unit', unit: kind }, faction);
  const at = (pos: { q: number; r: number }) => { const p = placeName(view, pos); return p && !/ of /.test(p) ? `In ${p}` : p; };
  const ground = view.units.filter((u) => u.owner === view.me).map((u): ArmyRow => ({
    id: u.id, air: false, kind: u.kind, name: name(u.kind), named: u.name ?? null, hp: u.hp, status: unitStatus(u, orders), where: at(u.pos), era: unitEraTier(u.kind), level: u.level ?? 0,
    upgrade: upgradeOf(false, u.id),
  }));
  const air = (view.aircraft ?? []).filter((a) => a.owner === view.me).map((a): ArmyRow => {
    const base = view.cities.find((c) => c.id === a.city);
    return { id: a.id, air: true, kind: a.kind, name: name(a.kind), named: null, hp: a.hp, status: aircraftStatus(a, orders), where: base ? `In ${base.name}` : null, era: unitEraTier(a.kind), level: a.level ?? 0, upgrade: upgradeOf(true, a.id) };
  });
  return [...ground, ...air];
}

const byName = (a: ArmyRow, b: ArmyRow) => a.name.localeCompare(b.name, undefined, { numeric: true }) || a.id - b.id;

/** Needs you: idle units first; Health: the most hurt first; Era: the oldest era first (the desktop default). */
export function sortArmy(rows: ArmyRow[], key: ArmySortKey): ArmyRow[] {
  const rank = (r: ArmyRow) => key === 'idle' ? (r.status === 'Idle' ? 0 : 1) : key === 'health' ? r.hp : key === 'era' ? r.era : 0;
  return [...rows].sort((a, b) => rank(a) - rank(b) || byName(a, b));
}
