// What the Trade and Diplomacy sections of the Empire view say (issue 4798): the trades of this turn apart from the offers that
// wait, what runs between you and each empire, and the next step with it. Prices, stock and forecasts come from the same
// functions as the negotiating table.
import { bordersOpen, dealsOn, freeGold, openGoldOffers, ROAD_REQUIRED, sentOfferGold } from '../deals';
import { incomingOffers, isOffer, offerLabel, otherTeam, relationWith, treatyLabel } from '../diplomacy';
import { imposes, offerAccepted, offersGoods } from '../empireOverview';
import { empireTitle, isTeamAlive, upkeepWaiver } from '../empires';
import { concessionTerm } from '../limitedWars';
import { buyRule, hasMarket, isHandOrder, refusedRules, rulePurchases, ruleSale, sellsAbove, tradeQuote } from '../market';
import { hiddenEmpire, pendingOfferReason } from '../offerStatus';
import { acceptedOrders, heldOrder, orderTitle, refusalOf } from '../orders';
import { runningPayments } from '../peacePayments';
import { counted } from '../plural';
import { proposeAction, type TradeRow } from '../quickTrade';
import { withThe } from '../resources';
import { thousands } from '../score';
import { allianceUpkeep } from '../treaties';
import type { Concession, Order, OrderError, PeaceProposal, PlayerView, SupplyKind, TeamId, TreatyKind } from '../types';

/** Every empire you have met and can deal with, those at War with you first and then in the order of the race, and how many you have not met. */
export function metEmpires(view: PlayerView): { teams: TeamId[]; unmet: number } {
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team)).map((s) => s.team);
  const met = living.filter((t) => !hiddenEmpire(view, t)), war = (t: TeamId) => relationWith(view, t)?.state === 'War';
  const teams = [...met.filter(war), ...met.filter((t) => !war(t))];
  return { teams, unmet: living.length - teams.length };
}

/** The Wars and Alliances of a team with everyone else alive, Wars first: what someone who sees the whole map is told of it. */
export const tiesOf = (view: PlayerView, team: TeamId): { team: TeamId; state: 'War' | 'Alliance'; since: number }[] => view.diplomacy.relations
  .flatMap(({ a, b, state, effective_turn, queued }) => {
    const other = a === team ? b : b === team ? a : null;
    return other !== null && !queued && state !== 'Peace' && isTeamAlive(view, other) ? [{ team: other, state, since: effective_turn }] : [];
  }).sort((x, y) => Number(y.state === 'War') - Number(x.state === 'War') || x.since - y.since);

/** Third-party Wars and Alliances of `team` that the viewer knows about (met empires only; excludes the viewer's own team). */
export const knownTiesOf = (view: PlayerView, team: TeamId): { team: TeamId; state: 'War' | 'Alliance'; since: number }[] =>
  tiesOf(view, team).filter((t) => t.team !== view.team && !hiddenEmpire(view, t.team));

/** Every active War and Alliance between two living empires known to the viewer, Wars first. */
export function knownPairs(view: PlayerView, watching = false): { a: TeamId; b: TeamId; state: 'War' | 'Alliance'; since: number }[] {
  const seen = new Set<string>();
  return view.diplomacy.relations.flatMap(({ a, b, state, effective_turn, queued }) => {
    if (queued || state === 'Peace' || !isTeamAlive(view, a) || !isTeamAlive(view, b)) return [];
    if (!watching && (hiddenEmpire(view, a) || hiddenEmpire(view, b))) return [];
    const key = a < b ? `${a}-${b}` : `${b}-${a}`;
    if (seen.has(key)) return [];
    seen.add(key);
    const flip = !watching && b === view.team;
    return [{ a: flip ? b : a, b: flip ? a : b, state, since: effective_turn }];
  }).sort((x, y) => Number(y.state === 'War') - Number(x.state === 'War') || x.since - y.since);
}

/** The materials of the Trade section: the market's, or for a people without Gold every one it knows, held or not: it can ask for them in a deal. */
export const tradedKinds = (view: PlayerView): { kind: SupplyKind; blocked?: string }[] =>
  hasMarket(view) ? view.market!.map((m) => ({ kind: m.kind, blocked: m.blocked ?? undefined })) : (view.stockpiles ?? []).map((s) => ({ kind: s.kind, blocked: s.revealed ? undefined : s.revealed_by ? s.hint : `You can’t trade ${s.kind} yet.` }));

export interface SureTrade { key: string; text: string; note: string; refused?: string; /** Takes the order back. A rule is changed on the material's page, on this side. */ cancel?: (orders: Order[]) => Order[]; kind?: SupplyKind; rule?: 'buy' | 'sell' }

/** Trades that happen when the turn ends, whatever anybody answers: market orders, what your rules buy and sell, and offers you accept. */
export function sureTrades(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): SureTrade[] {
  const out: SureTrade[] = [], live = acceptedOrders(orders, errors), drop = (o: Order) => (all: Order[]) => all.filter((x) => x !== o), kept = hasMarket(view) ? rulePurchases(view, orders, errors) : null;
  for (const row of hasMarket(view) ? view.market! : []) {
    const hand = heldOrder(orders, errors, isHandOrder(row.kind)), sale = ruleSale(view, orders, errors, row);
    if (hand) {
      const { order, refused } = hand, quote = tradeQuote(row, order.amount), buying = order.type === 'MarketBuy', gold = quote && (buying ? quote.cost : quote.receipt);
      out.push({
        key: row.kind, kind: row.kind, cancel: drop(order), refused,
        text: `${buying ? (refused ? 'Can’t buy' : 'Buying') : refused ? 'Can’t sell' : 'Selling'} ${order.amount} ${row.kind}${gold === null ? '' : ` for ${thousands(gold)} Gold`}`, note: buying ? 'Arrives next turn.' : 'The Gold arrives next turn.',
      });
    }
    for (const r of refusedRules(orders, errors, row.kind, true)) out.push({ key: `${row.kind}-${r.order.type}`, kind: row.kind, text: r.text, note: '', refused: r.refused, cancel: drop(r.order) });
    const buy = kept?.get(row.kind), rule = buyRule(row, live);
    if (buy && rule && buy.bought > 0) out.push({ key: `${row.kind}-keep`, kind: row.kind, rule: 'buy', text: `Buying ${thousands(buy.bought)} ${row.kind} for ${thousands(buy.gold)} Gold`, note: `Keeps at least ${thousands(rule.keep)}, for up to ${thousands(rule.price)} Gold each.` });
    if (sale && sale.sold > 0) out.push({ key: `${row.kind}-above`, kind: row.kind, rule: 'sell', text: `Selling ${thousands(sale.sold)} ${row.kind} for ${thousands(sale.gold)} Gold`, note: `Every turn, all above ${thousands(sellsAbove(row, live)!)}.` });
  }
  for (const o of orders) {
    const p = offerAccepted(view, o), terms = p && theirTerms(view, p);
    const refused = refusalOf(orders, errors, o);
    if (p && terms) out.push({ key: `accept-${p.id}`, text: `${refused ? 'Can’t accept' : 'Accepting'} ${p.kind === 'Trade' ? 'the trade' : offerLabel(p)} with ${withThe(empireTitle(view, p.from))}`, note: terms, cancel: drop(o), refused });
  }
  return out;
}

/** What a Peace that settles cities pays you, or you pay. Nothing where a teammate does: your forecasts leave that out too. */
const peaceTerms = (view: PlayerView, c: Concession | null | undefined, imposed = false): string =>
  (c && [c.payer, c.recipient].includes(view.me) ? concessionTerm(view, c, imposed).text : '');
/** The terms of an offer made to you, from your side. Empty when it only agrees a treaty. */
const theirTerms = (view: PlayerView, p: PeaceProposal): string => {
  const flip = (n: number | undefined) => (n ? -n : undefined);
  const mine = sentOfferGold({ gold: flip(p.gold), gold_per_turn: flip(p.gold_per_turn), food_per_turn: flip(p.food_per_turn), resources: p.resources?.map((r) => ({ ...r, amount: -r.amount })) });
  return [(mine ?? '').replace(' if they accept.', '.').replace('You ask them for', 'You get'), peaceTerms(view, p.settlement?.concession)].filter(Boolean).join(' ');
};


export interface WaitingTrade { key: string; team: TeamId; title: string; terms: string; when: string; refused?: string; imposed?: boolean; /** Not sent yet: this takes it back. */ cancel?: (orders: Order[]) => Order[]; /** Sent: its number, to withdraw it. */ proposal?: number }

const madeNow = (view: PlayerView, orders: readonly Order[], errors: readonly OrderError[], imposed: boolean): WaitingTrade[] =>
  orders.flatMap((o) => {
    if (!offersGoods(o) || imposes(o) !== imposed) return [];
    const terms = o.type === 'ProposeTreaty' ? sentOfferGold(o) : concessionTerm(view, o.concession!, imposed).text;
    return terms ? [{ key: `to-${o.to}`, imposed, team: o.to, title: orderTitle(o, view), terms, when: imposed ? 'Happens when you end the turn.' : 'Sent when you end the turn.', cancel: (all) => all.filter((x) => x !== o), refused: refusalOf(orders, errors, o) }] : [];
  });
/** A Peace you impose that brings or costs Gold or materials. Nobody can refuse it, and no forecast counts it. */
export const imposedPeace = (view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): WaitingTrade[] => madeNow(view, orders, errors, true);

/** Offers you made that carry Gold, Food or materials and need an answer. Nothing of them is in a forecast. */
export function waitingTrades(view: PlayerView, orders: readonly Order[], errors: readonly OrderError[]): WaitingTrade[] {
  const sent = view.diplomacy.proposals.flatMap((p): WaitingTrade[] => {
    const pay = p.settlement?.concession, terms = p.from === view.team ? [sentOfferGold(p), pay && concessionTerm(view, pay).text].filter(Boolean).join(' ') : '';
    return terms ? [{ key: `sent-${p.id}`, team: p.to, title: `${offerLabel(p)} offered to ${withThe(empireTitle(view, p.to))}`, terms, when: `Answer due by turn ${p.respond_by}.`, proposal: p.id }] : [];
  });
  return [...sent, ...madeNow(view, orders, errors, false)];
}

/** Said beside a price that leaves less Gold than an unanswered offer of yours promises. The engine takes both. Gold is paid when an offer is accepted,
 *  so either of two offers can be the one that lapses; what you `buy` at the market is paid first. `orders`: without the one this price would replace. */
export function offerAtRisk(view: PlayerView, orders: readonly Order[], gold: number, buy = false): string | null {
  const promised = openGoldOffers(view).filter((p) => !orders.some((o) => o.type === 'WithdrawProposal' && o.proposal === p.id)).reduce((n, p) => n + p.gold, 0);
  if (gold <= 0 || !promised || freeGold(view, [...orders]) - gold >= promised) return null;
  return `${buy ? 'This may leave too little Gold for an offer you made.' : 'You may not have enough Gold for all your offers.'} An offer lapses if you can’t pay when it is accepted.`;
}

export interface Running { key: string; text: string; /** For you: Gold, Food or materials in, or out. */ gain: boolean | null; turns?: number; goods?: boolean }

/** What runs each turn between you and an empire, and how long it still does. `goods`: a deal, and not a treaty. */
export function runningWith(view: PlayerView, team: TeamId): Running[] {
  const teamOf = (id: number) => view.players.find((p) => p.id === id)?.team, out: Running[] = [];
  const relation = relationWith(view, team), sign = (gain: boolean) => (gain ? '+' : '−');
  if (bordersOpen(view, team)) out.push({ key: 'borders', text: 'Open Borders', gain: null });
  const upkeep = relation?.state === 'Alliance' && !upkeepWaiver(view, team) ? allianceUpkeep(view, team) : 0;
  if (upkeep) out.push({ key: 'upkeep', text: `−${upkeep} Gold a turn for the Alliance`, gain: false });
  const deal = (unit: string) => (d: { from: number; to: number; turns_left: number; n: number }, i: number) => {
    const gain = d.to === view.me && teamOf(d.from) === team;
    if (d.turns_left > 0 && (gain || (d.from === view.me && teamOf(d.to) === team))) out.push({ key: `${unit}-${i}`, text: `${sign(gain)}${d.n} ${unit} a turn`, gain, turns: d.turns_left, goods: true });
  };
  (view.diplomacy.gpt_deals ?? []).map((d) => ({ ...d, n: d.gold_per_turn })).forEach(deal('Gold'));
  (view.diplomacy.food_deals ?? []).map((d) => ({ ...d, n: d.food_per_turn })).forEach(deal('Food'));
  for (const c of runningPayments(view, team)) out.push({ key: c.id, text: c.gain === null ? c.title : `${sign(c.gain)}${c.due} ${c.good} a turn for Peace`, gain: c.gain, turns: c.turns - c.done, goods: true });
  return out;
}
export const turnsLeft = (n: number) => `${counted(n, 'turn')} left`;

/** The next step with an empire, in one line: an answer that is due, an order of this turn, an answer you wait for, or what it would agree to.
 *  `onCard`: an offer between you already has its card above, so the line does not say it again. */
export function nextStep(view: PlayerView, orders: readonly Order[], team: TeamId, pending: readonly number[], rows: ReadonlyMap<TreatyKind, TradeRow[]>, onCard = false, errors: readonly OrderError[] = []): { text: string; due?: boolean } | null {
  const due = incomingOffers(view).find((p) => p.from === team && pending.includes(p.id)) ?? view.diplomacy.calls?.find((c) => c.ally === team && pending.includes(c.id));
  if (due) return onCard ? null : { text: `Needs your answer by turn ${due.respond_by}`, due: true };
  const held = heldOrder(orders, errors, (o) => otherTeam(view, o) === team);
  if (held) return onCard ? null : { text: `${!held.refused ? 'This turn' : isOffer(held.order) ? 'Can’t be sent' : 'Not possible'}: ${orderTitle(held.order, view)}` };
  const waiting = pendingOfferReason(view, team);
  if (waiting) return onCard ? null : { text: waiting };
  const row = (k: TreatyKind) => rows.get(k)?.find((r) => r.team === team), willing = [...rows.keys()].filter((k) => row(k)?.status === 'willing');
  if (relationWith(view, team)?.state === 'War') return peaceStep(row('Peace'));
  if (willing.length) {
    const gold = (k: TreatyKind) => row(k)?.gold ?? 0;
    return { text: `Would agree to ${willing.map((k) => `${k === 'Alliance' ? 'an Alliance' : treatyLabel(k)}${gold(k) > 0 ? ` for ${thousands(gold(k))} Gold` : gold(k) < 0 ? ` and pay ${thousands(-gold(k))} Gold` : ''}`).join(', or ')}` };
  }
  const dear = ([...rows.keys()]).filter((k) => row(k)?.status === 'unaffordable' && row(k)!.gold);
  if (dear.length) return { text: `Wants ${dear.map((k) => `${thousands(row(k)!.gold!)} Gold for ${k === 'Alliance' ? 'an Alliance' : treatyLabel(k)}`).join(', or ')}` };
  const trade = proposeAction(view, team, 'Trade');
  if (trade && !trade.blocked_reason) return { text: 'You can offer a deal' };
  if (trade?.blocked_reason === ROAD_REQUIRED) return { text: 'No road for trade' };
  return row('Alliance')?.status === 'refused' ? { text: 'Refuses an Alliance' } : null;
}

/** What an empire at War with you says to Peace. */
function peaceStep(peace: TradeRow | undefined): { text: string } | null {
  if (!peace) return null;
  const gold = thousands(Math.abs(peace.gold ?? 0));
  if (peace.status === 'willing') return { text: !peace.gold ? 'Would agree to Peace' : peace.gold < 0 ? `Would pay ${gold} Gold for Peace` : `Wants ${gold} Gold for Peace` };
  if (peace.status === 'unaffordable' && peace.gold) return { text: `Wants ${gold} Gold for Peace` };
  if (peace.status === 'refused') return { text: 'Refuses Peace' };
  if (peace.settlesCities) return { text: 'Peace settles who keeps each city' };
  return peace.status === 'human' ? { text: 'You can offer Peace' } : peace.reason ? { text: peace.reason } : null;
}

/** Whether Food or Gold a turn can be agreed in this game. */
export const tradesFood = (view: PlayerView): boolean => !view.diplomacy.legacy && dealsOn(view);
