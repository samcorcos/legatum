// The Cities section of the Empire view (`map/EmpireCities.tsx`): the rows of the Cities window, with those that need a choice first.
import { cityGroups, cityRows, sortRows, type CityGroup, type CityRow, type CitySort, type CitySortKey } from './citiesOverview';
import { itemName } from './data';
import { forgeAsks } from './governorAsk';
import { missionWork } from './missions/model';
import { productionQueue } from './orders';
import { FORGE } from './provinces';
import { shortAmount, shortKind } from './stockpile';
import type { CityAlarm } from './siege';
import type { PendingDecision } from './turnFlow';
import type { Order, PlayerView, ProductionItem } from './types';
import { cityProductionWarning, queueHeadBlock } from './ui/forecastWarnings';
import { cityAtTurnEnd, pendingSpend, type PendingSpend } from './ui/productionPurchases';

/** What a city needs from the player, in a word or two, and the whole reason when there is more to say. */
export interface CityNeed { text: string; why?: string; /** An enemy may take it: before every other need. */ siege?: boolean }

/** What an empty city starts by itself when the turn ends, once `orders` apply: the queue's first build, or its mission's. */
const nextUp = (view: PlayerView, row: CityRow, orders: Order[]): ProductionItem | undefined => {
  if (row.build && row.build.state !== 'waiting') return undefined;
  const d = view.cities.find((c) => c.id === row.id)!.detail!;
  return productionQueue(orders, row.id, d.producing, d.production_queue)[0] ?? missionWork(view, row.id, orders)?.next;
};

/** Null for a city that looks after itself. `waiting`: its own decision in the turn's queue (`pendingDecisions`), which alone says whether it needs
 *  a choice: this only puts it in a word or two. A city in danger is marked too, for as long as it lasts. */
export function cityNeed(view: PlayerView, orders: Order[], row: CityRow, waiting: PendingDecision | undefined, asks: boolean, alarm?: CityAlarm, spend: PendingSpend = pendingSpend(view, orders)): CityNeed | null {
  if (alarm && (alarm.kind === 'approach' || alarm.forecast.level !== 'quiet')) return { text: alarm.kind === 'approach' ? 'Army near' : 'Under attack', why: alarm.forecast.text, siege: true };
  const city = view.cities.find((c) => c.id === row.id)!, faction = view.players.find((p) => p.id === view.me)?.faction;
  // A governor's question stands until it is answered, though it holds the turn only once.
  if (asks) return { text: `${itemName(FORGE, faction)}?`, why: `The governor asks to build a ${itemName(FORGE, faction)}.` };
  if (waiting?.kind !== 'city') return null;
  if (waiting.refused) return { text: 'Can’t build', why: waiting.refused };
  const head = nextUp(view, row, orders), block = head && queueHeadBlock(cityAtTurnEnd(view, city, spend).detail!, head);
  const why = cityProductionWarning(city, orders, faction, view, spend) ?? undefined;
  if (!head) return { text: 'Choose a build', why };
  if (block?.kind === 'resource') { const kind = shortKind(block.why); return { text: kind ? `${shortAmount(block.why)} ${kind} short` : 'Waiting', why }; }
  return { text: block?.kind === 'room' ? 'No room' : 'Can’t build', why: why ?? waiting.label };
}

export interface NeedyRow extends CityRow { need: CityNeed | null; /** What it starts by itself when the turn ends. */ next?: string; /** Its province, where the row stands outside it. */ of?: string }
export interface SectionGroup extends Omit<CityGroup, 'rows'> { rows: NeedyRow[]; /** Every city of it, those listed first too. */ size: number }

type Waiting = readonly PendingDecision[];
/** What each city needs, for those that need something: nothing once the game is over, or for someone who only watches (`watching`). */
const needsOf = (view: PlayerView, orders: Order[], rows: CityRow[], decisions: Waiting, alarms: readonly CityAlarm[], watching: boolean) => {
  if (watching || view.finished) return new Map<number, CityNeed>();
  const spend = pendingSpend(view, orders), asking = new Set(forgeAsks(view, orders).map((a) => a.city.id));
  return new Map(rows.flatMap((r) => {
    const n = cityNeed(view, orders, r, decisions.find((d) => d.kind === 'city' && d.id === r.id), asking.has(r.id), alarms.find((a) => a.cityId === r.id), spend);
    return n ? [[r.id, n] as const] : [];
  }));
};
/** How many rows of the section are marked. `orders` here and below: those the game accepted. */
export const needyCities = (view: PlayerView, orders: Order[], decisions: Waiting, alarms: readonly CityAlarm[] = [], watching = false): number => needsOf(view, orders, cityRows(view, orders), decisions, alarms, watching).size;

/** The cities that need a choice, then the Cities window's own groups without them, each in the order the player sorts by. */
export function sectionGroups(view: PlayerView, orders: Order[], decisions: Waiting, alarms: readonly CityAlarm[], sort: CitySort, watching = false): SectionGroup[] {
  const rows = sortRows(cityRows(view, orders), sort), needs = needsOf(view, orders, rows, decisions, alarms, watching);
  const spend = pendingSpend(view, orders), groups = cityGroups(view, rows), faction = view.players.find((p) => p.id === view.me)?.faction;
  // The city in most danger first, as on the turn button.
  const danger = (r: { id: number; need: CityNeed }) => (r.need.siege ? alarms.findIndex((a) => a.cityId === r.id) : alarms.length);
  const first = rows.filter((r) => needs.has(r.id)).map((r) => ({ ...r, need: needs.get(r.id)!, of: groups.find((g) => g.province && g.rows.some((x) => x.id === r.id))?.title ?? undefined })).sort((a, b) => danger(a) - danger(b));
  const rest = groups.map((g) => ({ ...g, size: g.rows.length, rows: g.rows.filter((r) => !needs.has(r.id)).map((r) => { const item = nextUp(view, r, orders), starts = item && !queueHeadBlock(cityAtTurnEnd(view, view.cities.find((c) => c.id === r.id)!, spend).detail!, item); return { ...r, need: null, next: starts ? shortBuild(item, itemName(item, faction)) : undefined }; }) }));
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
