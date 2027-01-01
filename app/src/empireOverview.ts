// What the Overview of the Empire view (`map/EmpirePanel.tsx`) says: what needs the player, and the Gold and materials they
// will have next turn. Income, prices and stock come from the same functions as the top bar.
import { itemName } from './data';
import { goldForViewer, promisedGold, promisedResources, resourcesForViewer } from './deals';
import { decisionRowLabel } from './decisionLabel';
import { goldLedger, handOrder, rulePurchases, ruleSale, tradeQuote } from './market';
import { acceptedOrders } from './orders';
import { counted } from './plural';
import { freeStock } from './stockpile';
import { queueOrder, sameTier, topDecision, type DecisionTarget, type PendingDecision } from './turnFlow';
import type { Breakdown, Order, OrderError, PlayerView, Settlement, SupplyKind } from './types';
import { goldAfterPurchases, pendingSpend } from './ui/productionPurchases';

/** `place` ends the detail, and goes first where there is no room for both. `spare`: the title says enough without the detail. */
export interface NeedRow { key: string; title: string; detail?: string; place?: string; spare?: boolean; decision: PendingDecision; count: number }

/** Every decision that waits, in the order Return visits them. Units share one row, and so do cities with nothing to build: this is the list for running an empire, not a unit. */
export function needRows(view: PlayerView, decisions: PendingDecision[], selection: DecisionTarget | null): NeedRow[] {
  const rows: NeedRow[] = [], grouped = new Set<string>();
  const kindOf = (d: PendingDecision) => d.kind === 'unit' && d.issue || d.kind === 'city' && (d.asks || d.refused) ? null
    : d.kind === 'unit' || d.kind === 'air' ? 'unit' : d.kind === 'city' || d.kind === 'promotion' ? d.kind : null;
  for (const d of queueOrder(decisions, view)) {
    const kind = kindOf(d), same = kind ? decisions.filter((x) => kindOf(x) === kind) : [d];
    if (!kind || same.length === 1) { rows.push({ key: `${d.kind}-${'id' in d ? d.id : ''}`, ...inTwo(decisionRowLabel(view, d)), spare: d.kind === 'promotion', decision: d, count: 1 }); continue; }
    if (grouped.has(kind)) continue;
    grouped.add(kind);
    const first = topDecision(same, selection && sameTier(selection, d) ? selection : null, view) ?? d;
    const city = first.kind === 'city' ? view.cities.find((c) => c.id === first.id)?.name : undefined;
    const title = kind === 'unit' ? `${counted(same.length, 'unit')} need orders` : kind === 'city' ? `${same.length} cities need production` : `${counted(same.length, 'veteran')} to promote`;
    const name = city ?? (first.kind === 'promotion' ? promotedName(view, first.id) : decisionRowLabel(view, first)), at = kind === 'unit' ? / (?:in|near) /.exec(name)?.index ?? name.length : name.length;
    rows.push({ key: kind, title, detail: `First: ${name.slice(0, at)}`, place: name.slice(at + 1) || undefined, spare: true, decision: first, count: same.length });
  }
  return rows;
}

/** A decision's sentence as a short title and the rest under it: "Alliance offer from Switzerland", "answer by turn 22". */
function inTwo(label: string): Pick<NeedRow, 'title' | 'detail'> {
  const cut = /: | · /.exec(label);
  if (!cut) return { title: label };
  const rest = label.slice(cut.index + cut[0].length);
  return { title: label.slice(0, cut.index), detail: rest.charAt(0).toUpperCase() + rest.slice(1) };
}

function promotedName(view: PlayerView, id: number): string {
  const unit = view.units.find((u) => u.id === id) ?? view.aircraft?.find((a) => a.id === id);
  return unit ? itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === view.me)?.faction) : 'Veteran';
}

/** The Gold breakdown in a few parts: your cities as one, and rows that name the same source ("Treaty upkeep: …") as one. */
export function goldParts(view: PlayerView, ledger: Breakdown): [string, number][] {
  const mine = new Set(view.cities.filter((c) => c.owner === view.me).map((c) => c.name));
  const source = (label: string) => (mine.has(label) ? 'Cities' : label.includes(': ') ? label.slice(0, label.indexOf(': ')) : label);
  const sums = new Map<string, { n: number; rows: string[] }>();
  for (const [label, n] of ledger.parts) {
    const at = sums.get(source(label)) ?? { n: 0, rows: [] };
    sums.set(source(label), { n: at.n + n, rows: [...at.rows, label] });
  }
  return [...sums].filter(([, { n }]) => n !== 0).map(([name, { n, rows }]) => [name === 'Cities' || rows.length > 1 ? name : rows[0]!, n]);
}

/** Orders that are sure to happen: an offer the player makes waits for its answer, so it is left out. */
const sure = (orders: readonly Order[], errors: readonly OrderError[]) => acceptedOrders(orders, errors).filter((o) => o.type !== 'ProposeTreaty' && o.type !== 'ProposeSettlement');
/** The offer an order accepts. The Trade section lists the same ones (`map/empireDeals.ts`). */
export const offerAccepted = (view: PlayerView, o: Order) => (o.type === 'RespondToProposal' && o.accept ? view.diplomacy?.proposals?.find((p) => p.id === o.proposal) : undefined);
const signed = (view: PlayerView, orders: readonly Order[]) => orders.flatMap((o) => offerAccepted(view, o) ?? []);
/** An offer the player makes that would cost or bring Gold, Food or materials. */
export const offersGoods = (o: Order): o is Extract<Order, { type: 'ProposeTreaty' | 'ProposeSettlement' }> =>
  (o.type === 'ProposeTreaty' && !!(o.gold || o.gold_per_turn || o.food_per_turn || o.resources?.length)) || (o.type === 'ProposeSettlement' && !!o.concession);

/** Whether the player makes such an offer this turn: the forecasts leave it out and say so. */
export const offersWaiting = (orders: readonly Order[], errors: readonly OrderError[]): boolean =>
  acceptedOrders(orders, errors).some(offersGoods);

/** What the forecasts leave out this turn, in words; null when nothing. */
export function uncounted(orders: readonly Order[], errors: readonly OrderError[]): string | null {
  const offers = acceptedOrders(orders, errors).filter(offersGoods), imposed = offers.filter(imposes);
  return [offers.length > imposed.length ? 'Offers you make this turn are not counted until they are answered.' : '', imposed.length ? 'What a Peace you impose brings or costs is not counted.' : ''].filter(Boolean).join(' ') || null;
}
/** A Peace the other side can't refuse. */
export const imposes = (o: Order): boolean => o.type === 'ProposeSettlement' && !!o.impose;

/** The treasury after this turn: what is in it, less what this turn's orders spend, and what comes in. */
export function goldNextTurn(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): Breakdown {
  const certain = sure(orders, errors), offers = signed(view, certain), ledger = goldLedger(view, orders, errors);
  const spent = view.economy.gold - goldAfterPurchases(view, orders, [...errors]) + promisedGold(view, certain);
  const sold = certain.reduce((n, o) => {
    const row = o.type === 'MarketSell' && view.market?.find((m) => m.kind === o.kind);
    return n + (row && o.type === 'MarketSell' ? tradeQuote(row, o.amount)?.receipt ?? 0 : 0);
  }, 0);
  const received = offers.reduce((n, p) => n + Math.max(0, goldForViewer(view, p)) + (p.settlement?.concession?.recipient === view.me ? p.settlement.concession.gold ?? 0 : 0), 0);
  const parts: [string, number][] = [['Treasury', view.economy.gold], ['Spent this turn', -spent], ['Sold this turn', sold], ['Deals you accept', received], ['Income this turn', ledger.total]];
  return { total: parts.reduce((n, [, v]) => n + v, 0), parts: parts.filter(([label, n]) => n !== 0 || label === 'Treasury') };
}

/** What a Peace brings at its signing, or takes: all of it at once, or the first turn's part. Gold each turn starts a turn later, so Gold counts only
 *  what is paid at once. What you pay at once is already among what your orders promise (`promisedResources`). */
const peaceBrings = (view: PlayerView, p: { settlement?: Settlement | null }, kind: SupplyKind): number => {
  const c = p.settlement?.concession, amount = c?.resource?.resource === kind ? c.resource.amount : 0;
  return c?.recipient === view.me ? amount : c?.payer === view.me && !c.at_once ? -amount : 0;
};

/** One material: what you can spend before this turn's trades, what comes in, what trades add or take, and what you can spend next turn.
 *  `later`: what trades still add to, or take from, what is free now (`market.ts::freeNow` has taken off a sale by hand and what you give in a deal you accept). */
export interface MaterialRow { kind: SupplyKind; now: number; income: number; trades: number; later: number; next: number }
export function materialRow(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], kind: SupplyKind): MaterialRow {
  const certain = sure(orders, errors), hand = handOrder(certain, kind), market = view.market?.find((m) => m.kind === kind);
  const stock = pendingSpend(view, orders, errors).forecast().find((s) => s.kind === kind)!;
  const answers = certain.filter((o) => o.type === 'RespondToProposal');
  const signedIn = signed(view, answers).reduce((n, p) => n + resourcesForViewer(view, p).reduce((sum, t) => sum + (t.resource === kind ? Math.max(0, t.amount) : 0), 0) + peaceBrings(view, p, kind), 0);
  const traded = (hand ? hand.type === 'MarketBuy' ? hand.amount : -hand.amount : 0) 
    + (market ? (rulePurchases(view, orders, errors).get(kind)?.bought ?? 0) - (ruleSale(view, orders, errors, market)?.sold ?? 0) : 0);
  const deals = signedIn - promisedResources(view, answers, kind);
  const now = freeStock(stock), income = stock.income.total;
  // `coming` already counts the market, what a signed Peace takes and what the next builds cost, but no deal that is accepted only now.
  return { kind, now, income, trades: traded + deals, later: traded + deals + promisedResources(view, certain, kind), next: Math.max(0, now + (stock.coming[0] ?? income + traded) + deals) };
}
