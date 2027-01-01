// Deals (core rules 61, `GameSetup::deals`): Gold in Peace, Alliance and Open Borders offers,
// Gold gifts to any met empire not at War, and Open Borders. Pure helpers for the diplomacy
// panel and the report; nothing here works out a rule the core does not state.
import { isNoGoldPlayer } from './data';
import { diplomaticCost, otherTeam, sameDiplomaticAction, withoutOrdersTo } from './diplomacy';
import { empireMembers } from './empires';
import { MATERIALS, withThe } from './resources';
import { SMALL_COST, freeStock, lumpOf, peacePaidBy, pendingOutgoingResources } from './stockpile';
import { goldAfterPurchases, goldOnHand, pendingSpend } from './ui/productionPurchases';
import { upperFirst, verbFor } from './plural';
import { thousands } from './score';
import type { ForYou } from './diplomacyTerms';
import type { ActiveGptDeal, DiplomaticAction, Order, PeaceProposal, PlayerId, PlayerView, ResourceTerm, TeamId, TreatyKind, StockpileView, SupplyKind } from './types';

/** Core `diplomacy::MAX_DEAL_GOLD`: an offer carries at most this much Gold either way. */
export const MAX_DEAL_GOLD = 999;
/** Core `diplomacy::MAX_DEAL_GPT`: an offer carries at most this much Gold/turn either way. */
export const MAX_DEAL_GPT = 999;
export const MAX_DEAL_FOOD = 999;
export const FOOD_DEAL_TURNS = 30;
export const ROAD_REQUIRED = 'Trade requires a road connection that avoids enemy territory';

/** The seller sees their own limit for each road network. A buyer never sees a rival's harvest. */
export function foodCapacity(view: PlayerView, partners: readonly { id: PlayerId }[]): number {
  return Math.min(MAX_DEAL_FOOD, Math.max(0, ...partners.map((p) =>
    view.diplomacy.exportable_food?.find(([id]) => id === p.id)?.[1] ?? 0)));
}

export function roadTo(view: PlayerView, team: TeamId): boolean {
  const partners = view.diplomacy.commercial_partners;
  return !partners || view.players.some((p) => p.team === team && p.alive && partners.includes(p.id));
}

/** A contract can outlast its road. State the agreed amount without claiming delivery. */
function agreementLine(sender: string, terms: string, turns: number): string {
  return `${sender} agreed to send ${terms} (${turns} ${turns === 1 ? 'turn' : 'turns'} left).`;
}

/** The Gold a turn that runs between you and `team`. Materials move once, when the deal is made, so nothing of them runs on. */
export function activeTradeLines(view: PlayerView, team: TeamId): { sending: boolean; text: string }[] {
  return activeGptDealsWith(view, team).map((deal) => {
    const sending = view.players.find((p) => p.id === deal.from)?.team === view.team;
    const sender = !sending ? 'They' : deal.from === view.me ? 'You' : 'Your teammate';
    return { sending, text: agreementLine(sender, `${deal.gold_per_turn} Gold a turn`, deal.turns_left) };
  });
}

/** Present actual net delivery separately if a road is cut or the harvest falls short. */
export function activeFoodLines(view: PlayerView, team: TeamId): string[] {
  const lines: string[] = [];
  for (const { id } of empireMembers(view, team)) {
    const contracts = (view.diplomacy.food_deals ?? []).filter((f) =>
      (f.from === id && f.to === view.me) || (f.to === id && f.from === view.me));
    if (!contracts.length) continue;
    let agreed = 0;
    for (const f of contracts) {
      const sending = f.from === view.me;
      agreed += sending ? -f.food_per_turn : f.food_per_turn;
      lines.push(agreementLine(sending ? 'You' : 'They', `${f.food_per_turn} Food a turn`, f.turns_left));
    }
    const net = (view.diplomacy.effective_food_transfers ?? []).reduce((sum, [p, delta]) => p === id ? sum + delta : sum, 0);
    if (net !== agreed) lines.push(`This turn: ${net > 0 ? '+' : ''}${net} Food.`);
  }
  return lines;
}

/** Core `diplomacy::MAX_DEAL_RESOURCE`: an offer moves at most this much of a material either way. */
export const MAX_DEAL_RESOURCE = 999;
/** Core `data::GPT_DEAL_TURNS`: active GPT deals last 30 turns. */
export const GPT_DEAL_TURNS = 30;
/** What Gold each turn comes to by the end of its deal, to compare with Gold at once. Either sign. */
export const gptTotal = (gpt: number): string => `${thousands(Math.abs(gpt) * GPT_DEAL_TURNS)} Gold over ${GPT_DEAL_TURNS} turns`;
/** When a gift arrives, in one wording for the panel and the Guide (plain-language review of PR 184). */
export const GIFT_ARRIVES = 'It arrives next turn, after this turn’s purchases and fighting.';

/** The stepper's step for lump-sum Gold. */
export const DEAL_GOLD_STEP = 10;
/** The stepper's step for Gold per turn. */
export const DEAL_GPT_STEP = 5;
/** The stepper's step for a material, and what a new term starts at: one build's worth. Any whole number is allowed. */
export const DEAL_RESOURCE_STEP = SMALL_COST;
/** What a new material term starts at, when `free` is all the seller has. */
export const firstResourceAmount = (free: number): number => Math.max(1, Math.min(DEAL_RESOURCE_STEP, free));

/** Deals are on in this game (`DiplomacyView.deals`); old saves and simulations have them off. */
export const dealsOn = (view: Pick<PlayerView, 'diplomacy'>): boolean => view.diplomacy?.deals === true;

/** Whether the viewer's team and `team` have Open Borders (`DiplomacyView.open_borders`, lower id first). */
export function bordersOpen(view: Pick<PlayerView, 'diplomacy' | 'team'>, team: TeamId): boolean {
  const [a, b] = view.team < team ? [view.team, team] : [team, view.team];
  return (view.diplomacy?.open_borders ?? []).some(([x, y]) => x === a && y === b);
}

/** Active GPT deals between the viewer's team and `team`. */
export function activeGptDealsWith(view: Pick<PlayerView, 'diplomacy' | 'players' | 'team'>, team: TeamId): ActiveGptDeal[] {
  const teamOf = (id: PlayerId) => view.players.find((p) => p.id === id)?.team;
  return (view.diplomacy?.gpt_deals ?? []).filter((d) => {
    const tf = teamOf(d.from), tt = teamOf(d.to);
    return (tf === view.team && tt === team) || (tf === team && tt === view.team);
  });
}

/** Whole Gold, inside the core's limit. */
export const clampDealGold = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_GOLD, Math.min(MAX_DEAL_GOLD, Math.trunc(n))) : 0;

/** Whole Gold/turn, inside the core's limit. */
export const clampDealGpt = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_GPT, Math.min(MAX_DEAL_GPT, Math.trunc(n))) : 0;

export const clampDealFood = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_FOOD, Math.min(MAX_DEAL_FOOD, Math.trunc(n))) : 0;

/** A whole amount of a material, inside the core's limit. */
export const clampDealResource = (n: number): number =>
  Number.isFinite(n) ? Math.max(-MAX_DEAL_RESOURCE, Math.min(MAX_DEAL_RESOURCE, Math.trunc(n))) : 0;

/** The order with its deal Gold, Gold/turn and materials: each omitted when 0/empty, as core serializes it. */
export function withDealTerms(order: Order, gold: number, goldPerTurn = 0, resources: readonly ResourceTerm[] = [], foodPerTurn = 0): Order {
  if (order.type !== 'ProposeTreaty') return order;
  const { gold: _old, gold_per_turn: _oldGpt, food_per_turn: _oldFood, resources: _oldRes, ...rest } = order;
  const g = clampDealGold(gold);
  const gpt = clampDealGpt(goldPerTurn);
  const food = clampDealFood(foodPerTurn);
  const res = resources
    .map((t) => ({ resource: t.resource, amount: clampDealResource(t.amount) }))
    .filter((t) => t.amount !== 0);
  return {
    ...rest,
    ...(g !== 0 ? { gold: g } : {}),
    ...(gpt !== 0 ? { gold_per_turn: gpt } : {}),
    ...(food !== 0 ? { food_per_turn: food } : {}),
    ...(res.length > 0 ? { resources: res } : {}),
  };
}

/** The treaty as a noun in a sentence: "Peace", "an Alliance", "Open Borders", "a Trade deal". */
export const treatyNoun = (kind: TreatyKind | null | undefined): string =>
  kind === 'Alliance' ? 'an Alliance'
    : kind === 'OpenBorders' ? 'Open Borders'
    : kind === 'Trade' ? 'a Trade deal'
    : 'Peace';

/**
 * Gold already promised by queued orders: gifts, offers we pay
 * for (`gold > 0`), accepting an offer that asks us for Gold, and the price of leaving an Alliance early. Every Gold forecast takes it off the treasury (UI review of PR 184).
 */
export function promisedGold(view: Pick<PlayerView, 'team' | 'diplomacy'> & Partial<Pick<PlayerView, 'me' | 'city_buys'>>, orders: Order[]): number {
  return orders.reduce((n, o) => {
    if (o.type === 'GiveGold') return n + o.amount;
    // Byzantium's city purchase: its price leaves the treasury when the turn ends.
    if (o.type === 'BuyCity') return n + (view.city_buys?.find((b) => b.city === o.city && b.buyer === view.me)?.price ?? 0);
    if (o.type === 'ProposeTreaty') return n + Math.max(0, o.gold ?? 0);
    // Leaving an Alliance inside its protected turns, or declaring War on the ally.
    if (o.type === 'BreakTreaty' || o.type === 'DeclareWar') return n + (diplomaticCost(view, o) ?? 0);
    if (o.type === 'RespondToProposal' && o.accept) {
      const p = view.diplomacy?.proposals?.find((x) => x.id === o.proposal);
      return n + (p ? Math.max(0, -goldForViewer(view, p)) : 0) + (peacePaidBy(view, o)?.gold ?? 0);
    }
    return n + (peacePaidBy(view, o)?.gold ?? 0);
  }, 0);
}

/** Gold/turn already promised by queued orders (outgoing GPT offers or accepting incoming GPT demands). */
export function promisedGpt(view: Pick<PlayerView, 'me' | 'team' | 'diplomacy'>, orders: Order[]): number {
  return orders.reduce((n, o) => {
    if (o.type === 'ProposeTreaty') return n + Math.max(0, o.gold_per_turn ?? 0);
    if (o.type === 'ProposeSettlement') return n + (o.concession?.payer === view.me ? o.concession.gold_per_turn ?? 0 : 0);
    if (o.type === 'RespondToProposal' && o.accept) {
      const p = view.diplomacy?.proposals?.find((x) => x.id === o.proposal);
      return n + (p ? Math.max(0, -gptForViewer(view, p)) : 0);
    }
    return n;
  }, 0);
}

/** The Gold the viewer has free: what this turn's purchases leave, less the Gold queued orders already promise. */
export function freeGold(view: PlayerView, orders: Order[]): number {
  return goldAfterPurchases(view, orders) - promisedGold(view, orders);
}

/** Your unanswered offers from earlier turns that promise Gold, and how much (core `concessions::uncommitted_gold`). */
export const openGoldOffers = (view: PlayerView): { id: number; to: TeamId; gold: number }[] => (view.diplomacy?.proposals ?? []).filter((p) => p.proposer === view.me)
  .map((p) => ({ id: p.id, to: p.to, gold: Math.max(0, p.gold ?? 0) + (peacePaidBy(view, p)?.gold ?? 0) })).filter((p) => p.gold > 0);
/** Whether an order of yours pays for cities coming back (core `diplomacy::gold_out`). */
const paysForCities = (view: PlayerView, o: Order) => (o.type === 'ProposeSettlement' ? !!peacePaidBy(view, o) : (peacePaidBy(view, o)?.gold ?? 0) > 0);

/** The Gold a new offer can promise. The engine counts Gold in earlier offers only for a Peace that pays for cities (`forCities`) and for
 *  an offer beside one. It takes any other offer. Gold is paid when an offer is accepted, so whichever is accepted once the Gold is gone lapses.
 *  This turn's other offers are always left out: the engine would take those too, but nobody should promise the same Gold twice in one turn. */
export const goldToOffer = (view: PlayerView, orders: Order[], forCities = false): number =>
  freeGold(view, orders) - (forCities || orders.some((o) => paysForCities(view, o)) ? openGoldOffers(view).reduce((n, p) => n + p.gold, 0) : 0);

/**
 * Leaving an Alliance early, or declaring War on the ally, when this turn's other `orders` leave too little Gold for its price:
 * the action blocked, with the reason. The view checks only the treasury. An order to the same team is replaced, so it takes nothing.
 */
export function fundedExit(view: PlayerView, orders: readonly Order[], action: DiplomaticAction): DiplomaticAction {
  const o = action.order;
  if ((o.type !== 'BreakTreaty' && o.type !== 'DeclareWar') || action.cost <= 0 || action.blocked_reason || orders.some((x) => sameDiplomaticAction(x, o))) return action;
  const gold = Math.max(0, freeGold(view, withoutOrdersTo(view, orders, otherTeam(view, o))));
  return gold >= action.cost ? action : { ...action, blocked_reason: `Breaking the Alliance costs ${n(action.cost)} Gold (${goldOnHand(gold, view)}).` };
}

/** Positive net Gold/turn available for new GPT commitments. */
export function freeGpt(view: PlayerView, orders: Order[]): number {
  // Current income excludes interrupted transfers, but a road reopening restores the debt.
  // The view says which running deals are cut; the known roads can look open or shut either way.
  const blocked = view.diplomacy?.blocked_partners ?? [];
  const suspended = (view.diplomacy?.gpt_deals ?? []).reduce((sum, d) =>
    d.from === view.me && d.turns_left > 0 && blocked.includes(d.to) ? sum + d.gold_per_turn : sum, 0);
  const spare = Math.min(view.economy.gold_per_turn.total - suspended, view.diplomacy?.offer_gpt_cap ?? Infinity);
  return Math.max(0, spare - promisedGpt(view, orders));
}

/** Thousands grouped, as every Gold figure reads ("1,200 Gold"). */
const n = (x: number) => x.toLocaleString('en-US');

export type DealForecast = { tone: 'cost' | 'gain'; text: string; error?: string };

/**
 * The forecast under the Gold field of an offer we are making (pillar 5): who pays, when, and the
 * treasury it comes from. `gold` is from the proposer's side: positive we pay, negative we ask.
 */
export function offerGoldForecast(view: PlayerView, gold: number, orders: Order[]): DealForecast | null {
  const g = clampDealGold(gold);
  if (g === 0) return null;
  const have = goldToOffer(view, orders);
  if (g > 0) return {
    tone: 'cost', text: `You pay ${n(g)} Gold when they accept.`,
    ...(g > have ? { error: `You have ${n(Math.max(0, have))} Gold, so offer at most ${n(Math.max(0, have))}.` } : {}),
  };
  return { tone: 'gain', text: `They pay you ${n(-g)} Gold when they accept.` };
}

/**
 * The forecast under the Gold/turn field of an offer we are making: who pays, for 30 turns,
 * and whether it fits inside our positive net Gold/turn solvency cap. Over it, only the error says what we can spare.
 */
export function offerGptForecast(view: PlayerView, goldPerTurn: number, orders: Order[]): DealForecast | null {
  const gpt = clampDealGpt(goldPerTurn);
  if (gpt === 0) return null;
  const cap = freeGpt(view, orders);
  const spare = `You have ${cap} Gold a turn to spare.`;
  if (gpt > 0) return {
    tone: 'cost', text: `You pay ${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns (${n(gpt * GPT_DEAL_TURNS)} total).${gpt > cap ? '' : ` ${spare}`}`,
    ...(gpt > cap
      ? {
          error: cap === 0
            ? 'You have no spare Gold income to promise.'
            : `You have ${cap} Gold a turn to spare, so offer at most ${cap}.`,
        }
      : {}),
  };
  return { tone: 'gain', text: `They pay you ${-gpt} Gold a turn for ${GPT_DEAL_TURNS} turns (${n(-gpt * GPT_DEAL_TURNS)} total).` };
}

/** How much `resource` queued orders already promise (offers we make, and accepting one that asks for it). */
export function promisedResources(view: Pick<PlayerView, 'team' | 'diplomacy'> & Partial<Pick<PlayerView, 'me'>>, orders: readonly Order[], resource: SupplyKind): number {
  const amount = (terms: readonly { resource: string; amount: number }[] | undefined) => terms?.find((t) => t.resource === resource)?.amount ?? 0;
  return orders.reduce((n, o) => {
    if (o.type === 'MarketSell') return n + (o.kind === resource ? o.amount : 0);
    if (o.type === 'ProposeTreaty') return n + Math.max(0, amount(o.resources));
    if (o.type === 'RespondToProposal' && o.accept) {
      const p = view.diplomacy?.proposals?.find((x) => x.id === o.proposal);
      return n + (p ? Math.max(0, -amount(resourcesForViewer(view, p))) : 0) + lumpOf(peacePaidBy(view, o), resource);
    }
    return n + lumpOf(peacePaidBy(view, o), resource);
  }, 0);
}

/** How much `resource` `playerId` could sell now, or undefined if one of you has not revealed it. */
export function spareSupplyOf(view: Pick<PlayerView, 'diplomacy'>, playerId: PlayerId | undefined, resource: SupplyKind): number | undefined {
  if (playerId === undefined) return undefined;
  return view.diplomacy?.spare_supply?.[playerId]?.[resource];
}

/** How much `resource` the viewer can still sell this turn, after open offers and queued orders (purchases spend theirs first). */
export function freeExportableResource(view: PlayerView, orders: readonly Order[], resource: SupplyKind): number {
  const free = (stock: readonly StockpileView[]) => { const row = stock.find((s) => s.kind === resource); return row ? freeStock(row) : 0; };
  const used = Math.max(0, free(view.stockpiles ?? []) - free(pendingSpend(view, orders).stock));
  return Math.max(0, (spareSupplyOf(view, view.me, resource) ?? 0) - used - pendingOutgoingResources(view, resource) - promisedResources(view, orders, resource));
}

/**
 * Living members of `team` that could each take the whole deal (core: one empire signs it): a road to them, every
 * resource in `terms` revealed, and enough free of each one asked of them.
 */
export function eligibleTeamRecipients(view: Pick<PlayerView, 'players' | 'diplomacy'>, team: TeamId, terms: readonly ResourceTerm[] = []): PlayerView['players'][number][] {
  return view.players.filter((p) => p.team === team && p.alive
    && (!view.diplomacy.commercial_partners || view.diplomacy.commercial_partners.includes(p.id))
    && terms.every((t) => t.amount === 0 || (spareSupplyOf(view, p.id, t.resource) ?? -1) >= Math.max(0, -t.amount)));
}

/** The most `resource` one member of `team` could sell, among those that could also take `existingTerms`. */
export function theirExportableResource(view: Pick<PlayerView, 'players' | 'diplomacy'>, team: TeamId, resource: SupplyKind, existingTerms: readonly ResourceTerm[] = []): number {
  return Math.max(0, ...eligibleTeamRecipients(view, team, existingTerms).map((p) => spareSupplyOf(view, p.id, resource) ?? 0));
}

/**
 * Materials (raw resources, then goods) known to you and at least one living member of `team` that is also
 * eligible for `existingTerms` (in canonical era order).
 */
export function mutuallyRevealedResources(view: Pick<PlayerView, 'players' | 'diplomacy'>, team: TeamId, existingTerms: readonly ResourceTerm[] = []): SupplyKind[] {
  const candidates = eligibleTeamRecipients(view, team, existingTerms);
  return MATERIALS.filter((r) => candidates.some((p) => spareSupplyOf(view, p.id, r) !== undefined));
}

const NO_SINGLE_SELLER = 'No single empire on that team can give all these resources: ask for fewer.';

/** What each material in an offer we are making does when they accept, and whether its seller has that much free. */
export function offerResourcesForecast(view: PlayerView, team: TeamId, resources: readonly ResourceTerm[], orders: readonly Order[]): DealForecast[] {
  const active = resources.map((t) => ({ resource: t.resource, amount: clampDealResource(t.amount) })).filter((t) => t.amount !== 0);
  const out = active.map(({ resource, amount }): DealForecast => {
    if (amount > 0) {
      const have = freeExportableResource(view, orders, resource);
      const error = amount <= have ? null
        : have > 0 ? `You have ${have} ${resource} free, so offer at most ${have}.`
          : pendingOutgoingResources(view, resource) > 0 ? `Your free ${resource} is already promised in an open offer.` : `You have no free ${resource}.`;
      return { tone: 'cost', text: `You give ${amount} ${resource} when they accept.${error ? '' : ` You have ${have} free.`}`, ...(error ? { error } : {}) };
    }
    const want = -amount, theirs = theirExportableResource(view, team, resource);
    const error = want <= theirs ? null : theirs > 0 ? `They have ${theirs} ${resource} free, so ask for at most ${theirs}.` : `They have no free ${resource}.`;
    return { tone: 'gain', text: `They give you ${want} ${resource} when they accept.`, ...(error ? { error } : {}) };
  });
  if (active.length > 0 && !out.some((f) => f.error) && !eligibleTeamRecipients(view, team, active).length) out.push({ tone: 'cost', text: NO_SINGLE_SELLER, error: NO_SINGLE_SELLER });
  return out;
}

/** An offer's Gold from the viewer's side: positive the viewer receives it, negative the viewer pays. 0 when none. */
export function goldForViewer(view: Pick<PlayerView, 'team'>, p: Pick<PeaceProposal, 'gold' | 'from'>): number {
  const g = p.gold ?? 0;
  return p.from === view.team ? -g : g;
}

/** An offer's Gold/turn from the viewer's side: positive the viewer receives it, negative the viewer pays. 0 when none. */
export function gptForViewer(view: Pick<PlayerView, 'team'>, p: Pick<PeaceProposal, 'gold_per_turn' | 'from'>): number {
  const g = p.gold_per_turn ?? 0;
  return p.from === view.team ? -g : g;
}

/** An offer's materials from the viewer's side: positive = viewer receives, negative = viewer sends. */
export function resourcesForViewer(
  view: Pick<PlayerView, 'team'>,
  p: Pick<PeaceProposal, 'resources' | 'from'>,
): { resource: string; amount: number }[] {
  const sign = p.from === view.team ? -1 : 1;
  return (p.resources ?? []).filter((t) => t.amount !== 0).map((t) => ({ resource: t.resource, amount: t.amount * sign }));
}

/** What moves once first, then what runs each turn: "40 Gold and 20 Iron and 5 Gold a turn for 30 turns". */
function formatTerms(lump: number, gpt: number, food: number, resources: { resource: string; amount: number }[] = []): string {
  const parts: string[] = [];
  if (lump > 0) parts.push(`${n(lump)} Gold`);
  for (const r of resources) {
    if (r.amount > 0) parts.push(`${r.amount} ${r.resource}`);
  }
  if (food > 0) parts.push(`${food} Food a turn for ${FOOD_DEAL_TURNS} turns`);
  if (gpt > 0) parts.push(`${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns`);
  return parts.join(' and ');
}

/**
 * An incoming offer's headline with its Gold, Gold a turn and materials: "The Mongols offer Peace and 40 Gold.",
 * "Sparta offers Peace and asks for 10 Gold a turn for 30 turns", or "Sparta offers 20 Iron for 5 Gold a turn for 30 turns".
 */
export function incomingOfferHeadline(empire: string, p: Pick<PeaceProposal, 'gold' | 'gold_per_turn' | 'food_per_turn' | 'resources' | 'kind'>): string {
  const g = p.gold ?? 0, gpt = p.gold_per_turn ?? 0, what = treatyNoun(p.kind);
  const res = p.resources ?? [];
  const offers = formatTerms(Math.max(0, g), Math.max(0, gpt), p.food_per_turn ?? 0, res.filter((r) => r.amount > 0));
  const asks = formatTerms(Math.max(0, -g), Math.max(0, -gpt), -(p.food_per_turn ?? 0), res.filter((r) => r.amount < 0).map((r) => ({ resource: r.resource, amount: -r.amount })));
  const who = upperFirst(withThe(empire)), offer = verbFor(empire, 'offer'), ask = verbFor(empire, 'ask');
  // "For" already counts the turns of a payment that runs.
  const runs = (terms: string) => terms.includes(' a turn for ');
  if (p.kind === 'Trade') {
    if (offers && asks && runs(offers)) return `${who} ${offer} ${offers} and ${ask} for ${asks}`;
    if (offers && asks) return `${who} ${offer} ${offers} for ${asks}`;
    if (offers) return `${who} ${offer} ${offers}`;
    if (asks) return `${who} ${ask} ${asks}`;
    return `${who} ${offer} ${what}`;
  }
  if (offers && asks) return `${who} ${offer} ${what} and ${offers}${runs(offers) ? `, and ${ask} for ` : ' for '}${asks}`;
  if (offers) return `${who} ${offer} ${what} and ${offers}`;
  if (asks) return runs(asks) ? `${who} ${offer} ${what} and ${ask} for ${asks}` : `${who} ${ask} ${asks} for ${what}`;
  return `${who} ${offer} ${what}`;
}

/** A sent offer's Gold/GPT/resource line ("You pay 40 Gold if they accept.", "You give 20 Iron for 60 Gold."), or null without extra terms. */
export function sentOfferGold(p: Pick<PeaceProposal, 'gold' | 'gold_per_turn' | 'food_per_turn' | 'resources'>): string | null {
  const g = p.gold ?? 0, gpt = p.gold_per_turn ?? 0;
  const res = p.resources ?? [];
  const pays = formatTerms(Math.max(0, g), Math.max(0, gpt), p.food_per_turn ?? 0, res.filter((r) => r.amount > 0));
  const asks = formatTerms(Math.max(0, -g), Math.max(0, -gpt), -(p.food_per_turn ?? 0), res.filter((r) => r.amount < 0).map((r) => ({ resource: r.resource, amount: -r.amount })));
  // "For" already counts the turns of a payment that runs.
  if (pays && asks) return pays.includes(' a turn for ') ? `You give ${pays}, and get ${asks}.` : `You give ${pays} for ${asks}.`;
  if (pays) return `You pay ${pays} if they accept.`;
  if (asks) return `You ask them for ${asks}.`;
  return null;
}

/** The player a gift to `team` goes to: its first living member (a gift goes to one empire). */
export function giftRecipient(view: PlayerView, team: TeamId): PlayerId | null {
  return empireMembers(view, team).find((p) => p.alive && !isNoGoldPlayer(view, p.id))?.id ?? null;
}

/** A gift to another team is possible: deals on, met, not at War, and both sides have a Gold-using member (core `gifts::gift_blocker`). */
export function canGiftTo(view: PlayerView, team: TeamId): boolean {
  if (!dealsOn(view) || team === view.team || isNoGoldPlayer(view)) return false;
  if (giftRecipient(view, team) === null) return false;
  const relation = view.diplomacy.relations.find((r) => (r.a === view.team && r.b === team) || (r.b === view.team && r.a === team));
  const met = view.diplomacy.met === undefined || view.diplomacy.met.includes(team);
  return met && !!relation && relation.state !== 'War';
}

/**
 * The queued gifts to `to`: the Gold ordered, and what arrives. Core pays this turn's purchases
 * and Buy a city first, then after combat moves gifts in list order, each capped at the Gold left (`gifts::apply_gifts`).
 */
export function queuedGift(view: PlayerView, to: PlayerId, orders: Order[]): { promised: number; arrives: number } {
  const promised = orders.reduce((n, o) => n + (o.type === 'GiveGold' && o.to === to ? o.amount : 0), 0);
  const first = orders.findIndex((o) => o.type === 'GiveGold' && o.to === to);
  const before = orders.filter((o, i) => o.type === 'BuyCity' || (o.type === 'GiveGold' && i < first));
  return { promised, arrives: Math.min(promised, Math.max(0, goldAfterPurchases(view, orders) - promisedGold(view, before))) };
}

/** Why a queued gift arrives short: the Gold ordered against what is left for it. */
export const giftShort = ({ promised, arrives }: { promised: number; arrives: number }): string => arrives === 0
  ? 'Your other payments go first, so no Gold is left for this gift.'
  : `Your other payments go first, so not all ${n(promised)} Gold arrives.`;

/**
 * The forecast for a gift: what you keep and what the teammate has next turn (before either side's
 * income). Gold already promised in queued orders (gifts, Buy a city, offers you pay for) is not yours to keep.
 */
export function giftForecast(view: PlayerView, to: PlayerId, amount: number, orders: Order[]): { keep: number; theirs: number | null } {
  const keep = freeGold(view, orders) - amount;
  const mate = view.players.find((p) => p.id === to);
  const theirs = typeof mate?.gold === 'number' ? mate.gold + amount : null;
  return { keep, theirs };
}

/** Deals: an offer's Gold, Gold/turn and materials as terms for the viewer. */
export function goldTerm(p: PeaceProposal, view: PlayerView): ForYou[] {
  const g = goldForViewer(view, p);
  const gpt = gptForViewer(view, p);
  const out: ForYou[] = [];
  if (g > 0) out.push({ tone: 'gain', text: `You get ${g} Gold.`, icon: 'yield-gold' });
  else if (g < 0) out.push({ tone: 'cost', text: `You pay ${-g} Gold.`, icon: 'yield-gold' });
  if (gpt > 0) out.push({ tone: 'gain', text: `You get ${gpt} Gold a turn for ${GPT_DEAL_TURNS} turns.`, icon: 'yield-gold' });
  else if (gpt < 0) out.push({ tone: 'cost', text: `You pay ${-gpt} Gold a turn for ${GPT_DEAL_TURNS} turns.`, icon: 'yield-gold' });
  const food = (p.from === view.team ? -1 : 1) * (p.food_per_turn ?? 0);
  if (food) out.push({ tone: food > 0 ? 'gain' : 'cost', text: `You ${food > 0 ? 'get' : 'supply'} ${Math.abs(food)} Food a turn for ${FOOD_DEAL_TURNS} turns.`, icon: 'yield-food' });
  for (const r of resourcesForViewer(view, p)) {
    if (r.amount > 0) out.push({ tone: 'gain', text: `You get ${r.amount} ${r.resource}.` });
    else if (r.amount < 0) out.push({ tone: 'cost', text: `You give ${-r.amount} ${r.resource}.` });
  }
  return out;
}
