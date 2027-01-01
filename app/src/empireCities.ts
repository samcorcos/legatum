// The Cities section of the Empire view (`map/EmpireCities.tsx`): the rows of the Cities window, with those that need a choice first.
import { cityGroups, cityRows, sortRows, type CityGroup, type CityRow, type CitySort, type CitySortKey } from './citiesOverview';
import { itemName } from './data';
import { tombOnAfterOrders } from './goalCities';
import { FORGE } from './provinces';
import { shortAmount, shortKind } from './stockpile';
import type { PendingDecision } from './turnFlow';
import type { Order, PlayerView } from './types';
import { cityProductionWarning, queueHeadBlock } from './ui/forecastWarnings';

/** What a city needs from the player, in a word or two, and the whole reason when there is more to say. */
export interface CityNeed { text: string; why?: string }

/** The queue’s first build in a city with nothing under way. */
const nextUp = (view: PlayerView, row: CityRow) => (!row.build || row.build.state === 'waiting' ? view.cities.find((c) => c.id === row.id)?.detail?.production_queue?.[0] : undefined);

/** Null for a city that looks after itself. `waiting`: its decision in the turn's queue, if it has one. */
export function cityNeed(view: PlayerView, orders: Order[], row: CityRow, waiting: PendingDecision | undefined): CityNeed | null {
  const city = view.cities.find((c) => c.id === row.id)!, faction = view.players.find((p) => p.id === view.me)?.faction;
  const why = cityProductionWarning(city, orders, faction, view) ?? undefined;
  if (waiting?.kind === 'city' && waiting.asks) return { text: `${itemName(FORGE, faction)}?`, why: waiting.label };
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
const needsOf = (view: PlayerView, orders: Order[], rows: CityRow[], decisions: Waiting) => new Map(tombOnAfterOrders(view, orders) ? []
  : rows.flatMap((r) => { const n = cityNeed(view, orders, r, decisions.find((d) => d.kind === 'city' && d.id === r.id)); return n ? [[r.id, n] as const] : []; }));
/** How many rows of the section are marked. */
export const needyCities = (view: PlayerView, orders: Order[], decisions: Waiting): number => needsOf(view, orders, cityRows(view, orders), decisions).size;

/** The cities that need a choice, then the Cities window's own groups without them, each in the order the player sorts by. */
export function sectionGroups(view: PlayerView, orders: Order[], decisions: Waiting, sort: CitySort): SectionGroup[] {
  const rows = sortRows(cityRows(view, orders), sort), needs = needsOf(view, orders, rows, decisions);
  const groups = cityGroups(view, rows), faction = view.players.find((p) => p.id === view.me)?.faction;
  const first = rows.filter((r) => needs.has(r.id)).map((r) => ({ ...r, need: needs.get(r.id)!, of: groups.find((g) => g.province && g.rows.some((x) => x.id === r.id))?.title ?? undefined }));
  const rest = groups.map((g) => ({ ...g, size: g.rows.length, rows: g.rows.filter((r) => !needs.has(r.id)).map((r) => { const item = nextUp(view, r); return { ...r, need: null, next: item && itemName(item, faction) }; }) }));
  // A province stays listed even when all of its cities stand first: its focus is set there.
  return [...(first.length ? [{ key: 'first', title: null, province: null, size: first.length, rows: first }] : []), ...rest.filter((g) => g.rows.length || g.province)];
}

const NARROW: CitySortKey[] = ['name', 'population', 'production', 'gold', 'build'];
const ALL: CitySortKey[] = ['name', 'population', 'food', 'production', 'gold', 'science', 'defence', 'build'];
/** The columns that fit. The one the table is sorted by always shows, in place of Gold where it must. */
export function sectionColumns(wide: boolean, sorted: CitySortKey, noGold: boolean): CitySortKey[] {
  const spare = noGold ? 'science' : 'gold', shown = wide ? ALL : NARROW.map((k) => (k === 'gold' ? spare : k));
  const keys = noGold ? shown.filter((k) => k !== 'gold') : shown;
  return keys.includes(sorted) ? keys : keys.map((k) => (k === spare ? sorted : k));
}
