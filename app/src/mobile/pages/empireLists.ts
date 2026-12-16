// What the phone's Cities and Army list shows (mobile/pages/EmpireListPage.tsx), as data. The city rows are the
// Cities overview's own (citiesOverview.ts: the same numbers the city's tray and page show); this file only chooses the
// one sort a quiet control steps through, and words a unit's row. No JSX.
import { aircraftStatus, unitStatus } from '../../armyStatus';
import { DEFAULT_CITY_SORT, nextSort, type CitySort, type CitySortKey } from '../../citiesOverview';
import { itemName, unitEraTier } from '../../data';
import { placeName } from '../../empires';
import type { Order, PlayerView, UnitKind } from '../../types';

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

export type ArmySortKey = 'idle' | 'health' | 'era' | 'name';
export const ARMY_SORTS: { key: ArmySortKey; label: string }[] = [
  { key: 'idle', label: 'Needs you' }, { key: 'health', label: 'Health' }, { key: 'era', label: 'Oldest' }, { key: 'name', label: 'Name' },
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
}

/** One row per unit and aircraft of yours. */
export function armyList(view: PlayerView, orders: Order[]): ArmyRow[] {
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = (kind: UnitKind) => itemName({ kind: 'Unit', unit: kind }, faction);
  const at = (pos: { q: number; r: number }) => { const p = placeName(view, pos); return p && !/ of /.test(p) ? `In ${p}` : p; };
  const ground = view.units.filter((u) => u.owner === view.me).map((u): ArmyRow => ({
    id: u.id, air: false, kind: u.kind, name: name(u.kind), named: u.name ?? null, hp: u.hp, status: unitStatus(u, orders), where: at(u.pos), era: unitEraTier(u.kind), level: u.level ?? 0,
  }));
  const air = (view.aircraft ?? []).filter((a) => a.owner === view.me).map((a): ArmyRow => {
    const base = view.cities.find((c) => c.id === a.city);
    return { id: a.id, air: true, kind: a.kind, name: name(a.kind), named: null, hp: a.hp, status: aircraftStatus(a, orders), where: base ? `In ${base.name}` : null, era: unitEraTier(a.kind), level: a.level ?? 0 };
  });
  return [...ground, ...air];
}

const byName = (a: ArmyRow, b: ArmyRow) => a.name.localeCompare(b.name, undefined, { numeric: true }) || a.id - b.id;

/** Needs you: idle units first; Health: the most hurt first; Oldest: the oldest era first (the desktop default). */
export function sortArmy(rows: ArmyRow[], key: ArmySortKey): ArmyRow[] {
  const rank = (r: ArmyRow) => key === 'idle' ? (r.status === 'Idle' ? 0 : 1) : key === 'health' ? r.hp : key === 'era' ? r.era : 0;
  return [...rows].sort((a, b) => rank(a) - rank(b) || byName(a, b));
}
