// Celtic soldiers for hire (core `hire`, the peoples test): the words and choices that the city panel, the camp's panel,
// the map and the turn report share. The core owns every rule and number and sends them in `PlayerView.hire`.
import { itemName } from './data';
import { freeGold } from './deals';
import { distance, hexAt, hexEq, tileIndex } from './hex';
import { heldOrder } from './orders';
import { thousands } from './score';
import { materialShortage } from './stockpile';
import { pendingSpend } from './ui/productionPurchases';
import type { Hex, HireOption, HireSite, Order, OrderError, PlayerView, ProductionItem, UnitKind, UnavailableOption } from './types';

type HireOrder = Extract<Order, { type: 'HireUnit' }>;
const isHire = (at: Hex) => (o: Order): o is HireOrder => o.type === 'HireUnit' && hexEq(o.camp, at);

/** The camp, or the capital standing in for one, that hires out soldiers on this tile. */
export const hireSiteAt = (view: Pick<PlayerView, 'hire'>, at: Hex): HireSite | undefined => view.hire?.sites.find((s) => hexEq(s.at, at));

/** A selected camp is known by its tile's number. */
export const campId = (view: Pick<PlayerView, 'width' | 'height'>, at: Hex): number => tileIndex(at, view.width, view.height);
export const campHex = (view: Pick<PlayerView, 'width'>, id: number): Hex => hexAt(id, view.width);

/** The place to hire nearest `from`. */
export const nearestSite = (view: Pick<PlayerView, 'hire'>, from: Hex): HireSite | undefined =>
  [...view.hire?.sites ?? []].sort((a, b) => distance(a.at, from) - distance(b.at, from))[0];

/** Whether a city's greyed-out row is a soldier it may not train: the hire list shows it instead. */
export const isHired = (view: Pick<PlayerView, 'hire'>, u: Pick<UnavailableOption, 'item' | 'reason'>): boolean =>
  !!view.hire && u.item.kind === 'Unit' && /^Hire soldiers at/.test(u.reason);

const unitItem = (unit: UnitKind): ProductionItem => ({ kind: 'Unit', unit });
export const soldierName = (unit: UnitKind): string => itemName(unitItem(unit), 'Celts');

/** The Gold that `HireUnit` orders take. */
export const hireGold = (view: Partial<Pick<PlayerView, 'hire'>>, o: Order): number =>
  (o.type === 'HireUnit' ? view.hire?.soldiers.find((s) => s.unit === o.kind)?.gold ?? 0 : 0);

/** Order `unit` at `at`, in place of any other soldier there: each camp hires out one a turn. */
export const withHire = (orders: readonly Order[], at: Hex, unit: UnitKind): Order[] => [...withoutHire(orders, at), { type: 'HireUnit', camp: at, kind: unit }];
export const withoutHire = (orders: readonly Order[], at: Hex): Order[] => orders.filter((o) => !isHire(at)(o));

export interface HireChoice { option: HireOption; queued: boolean; reason: string | null }
/** What the list at `site` offers now: each soldier, and why it can't be hired. */
export function hireChoices(view: PlayerView, site: HireSite, orders: readonly Order[], errors: readonly OrderError[] = []): { rows: HireChoice[]; queued?: UnitKind; refused?: string } {
  const held = heldOrder(orders, errors, isHire(site.at));
  const others = withoutHire(orders, site.at), free = freeGold(view, others), stock = pendingSpend(view, others, []).stock;
  const income = view.economy.gold_per_turn.total;
  const rows = (view.hire?.soldiers ?? []).map((option): HireChoice => {
    const short = option.gold - free;
    const wait = Math.ceil(short / Math.max(1, income));
    const reason = option.blocker && !option.short_of_gold ? option.blocker
      : materialShortage(stock, option.costs ?? [])
      ?? (short > 0 ? `Needs ${thousands(short)} more Gold${income > 0 ? `: ${wait} turn${wait === 1 ? '' : 's'}` : ''}`
        : !site.soldier_at ? `No free tile ${site.capital ? 'in or beside the city' : 'beside the camp'}` : null);
    return { option, queued: held?.order.kind === option.unit, reason };
  });
  return { rows, queued: held?.order.kind, refused: held?.refused };
}

/** What to do with no camp to hire at: the next one's turn, or why none is coming. */
export function noCampLine(view: Pick<PlayerView, 'hire' | 'turn'>): string {
  const next = view.hire?.next_camp;
  return next === undefined ? 'No camp is near your cities.'
    : `No camp is near your cities. A camp may appear in your land at the end of turn ${next}.`;
}

/** The great deed's words while the Celts hire (`missions::progress`). */
export const HIRE_DEED = 'Hire a soldier at a barbarian camp';
