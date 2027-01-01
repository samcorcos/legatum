// The Cities section of the Empire view (`map/EmpireCities.tsx`): the rows of the Cities window, with those that need a choice first.
import { cityGroups, cityRows, sortRows, type CityGroup, type CityRow, type CitySort, type CitySortKey } from './citiesOverview';
import { itemName } from './data';
import { tombOnAfterOrders } from './goalCities';
import { forgeAsks } from './governorAsk';
import { FORGE } from './provinces';
import { shortAmount, shortKind } from './stockpile';
import type { CityAlarm } from './siege';
import type { PendingDecision } from './turnFlow';
import type { Order, PlayerView, ProductionItem } from './types';
import { cityProductionWarning, queueHeadBlock } from './ui/forecastWarnings';

/** What a city needs from the player, in a word or two, and the whole reason when there is more to say. */
export interface CityNeed { text: string; why?: string; /** An enemy may take it: before every other need. */ siege?: boolean }

/** The queue’s first build in a city with nothing under way. */
const nextUp = (view: PlayerView, row: CityRow) => (!row.build || row.build.state === 'waiting' ? view.cities.find((c) => c.id === row.id)?.detail?.production_queue?.[0] : undefined);

/** Null for a city that looks after itself. `waiting`: its decision in the turn's queue, if it has one. */
export function cityNeed(view: PlayerView, orders: Order[], row: CityRow, waiting: PendingDecision | undefined, asks: boolean, alarm?: CityAlarm): CityNeed | null {
  if (alarm && (alarm.kind === 'approach' || alarm.forecast.level !== 'quiet')) return { text: alarm.kind === 'approach' ? 'Army closing' : 'Under attack', why: alarm.forecast.text, siege: true };
  const city = view.cities.find((c) => c.id === row.id)!, faction = view.players.find((p) => p.id === view.me)?.faction;
  const why = cityProductionWarning(city, orders, faction, view) ?? undefined;
  // A governor's question stands until it is answered, though it holds the turn only once.
  if (asks) return { text: `${itemName(FORGE, faction)}?`, why: `The governor asks to build a ${itemName(FORGE, faction)}.` };
  if (waiting?.kind === 'city' && waiting.refused) return { text: 'Can’t build', why: waiting.refused };
  const head = nextUp(view, row), block = head && queueHeadBlock(city.detail!, head);
  if (block?.kind === 'resource') { const kind = shortKind(block.why); return { text: kind ? `${shortAmount(block.why)} ${kind} short` : 'Waiting', why }; }
  if (block) return { text: block.kind === 'room' ? 'No room' : 'Can’t build', why };
  return row.idle && !head ? { text: 'Nothing', why } : null;
}

export interface NeedyRow extends CityRow { need: CityNeed | null; /** What it starts by itself when the turn ends. */ next?: string; /** Its province, where the row stands outside it. */ of?: string }
export interface SectionGroup extends Omit<CityGroup, 'rows'> { rows: NeedyRow[]; /** Every city of it, those listed first too. */ size: number }

type Waiting = readonly PendingDecision[];
/** What each city needs, for those that need something. While Egypt works on the Royal Tomb no city builds, so none needs a build. */
const needsOf = (view: PlayerView, orders: Order[], rows: CityRow[], decisions: Waiting, alarms: readonly CityAlarm[]) => {
  const tomb = tombOnAfterOrders(view, orders), asking = new Set(forgeAsks(view, orders).map((a) => a.city.id));
  return new Map(rows.flatMap((r) => {
    const n = cityNeed(view, orders, r, decisions.find((d) => d.kind === 'city' && d.id === r.id), asking.has(r.id), alarms.find((a) => a.cityId === r.id));
    return n && (n.siege || !tomb) ? [[r.id, n] as const] : [];
  }));
};
/** How many rows of the section are marked. */
export const needyCities = (view: PlayerView, orders: Order[], decisions: Waiting, alarms: readonly CityAlarm[] = []): number => needsOf(view, orders, cityRows(view, orders), decisions, alarms).size;

/** The cities that need a choice, then the Cities window's own groups without them, each in the order the player sorts by. */
export function sectionGroups(view: PlayerView, orders: Order[], decisions: Waiting, alarms: readonly CityAlarm[], sort: CitySort): SectionGroup[] {
  const rows = sortRows(cityRows(view, orders), sort), needs = needsOf(view, orders, rows, decisions, alarms);
  const groups = cityGroups(view, rows), faction = view.players.find((p) => p.id === view.me)?.faction;
  // The city in most danger first, as on the turn button.
  const danger = (r: { id: number; need: CityNeed }) => (r.need.siege ? alarms.findIndex((a) => a.cityId === r.id) : alarms.length);
  const first = rows.filter((r) => needs.has(r.id)).map((r) => ({ ...r, need: needs.get(r.id)!, of: groups.find((g) => g.province && g.rows.some((x) => x.id === r.id))?.title ?? undefined })).sort((a, b) => danger(a) - danger(b));
  const rest = groups.map((g) => ({ ...g, size: g.rows.length, rows: g.rows.filter((r) => !needs.has(r.id)).map((r) => { const item = nextUp(view, r); return { ...r, need: null, next: item && shortBuild(item, itemName(item, faction)) }; }) }));
  // A province stays listed even when all of its cities stand first: its focus is set there.
  return [...(first.length ? [{ key: 'first', title: null, province: null, size: first.length, rows: first }] : []), ...rest.filter((g) => g.rows.length || g.province)];
}

/** A build's name on one line of the table. Only an upgrade of the Walls is shortened: each people has a name for its own, and the full one is in the hover. */
export const shortBuild = (item: ProductionItem, name: string): string => (item.kind === 'Building' && item.building === 'UpgradeWalls' ? 'Upgrade Walls' : name);

const NARROW: CitySortKey[] = ['name', 'population', 'production', 'gold', 'build'];
const ALL: CitySortKey[] = ['name', 'population', 'food', 'production', 'gold', 'science', 'defence', 'build'];
/** The columns that fit. The one the table is sorted by always shows, in place of Gold where it must. */
export function sectionColumns(wide: boolean, sorted: CitySortKey, noGold: boolean): CitySortKey[] {
  const spare = noGold ? 'science' : 'gold', shown = wide ? ALL : NARROW.map((k) => (k === 'gold' ? spare : k));
  const keys = noGold ? shown.filter((k) => k !== 'gold') : shown;
  return keys.includes(sorted) ? keys : keys.map((k) => (k === spare ? sorted : k));
}
