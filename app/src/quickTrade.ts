// Quick Trade overview model (issue #562): ranks met empires by their AI deal valuation
// (`client.suggestDealGold`) for Buy (lowest cost first) and Sell (highest Gold offer first).
// Reuses core's `view.diplomacy.actions` and the AI's fogged valuation without duplicating rules.
import type { GameClient } from './client';
import { isNoGoldPlayer } from './data';
import { ROAD_REQUIRED, roadTo, foodCapacity, giftRecipient, MAX_DEAL_FOOD, MAX_DEAL_RESOURCE, DEAL_RESOURCE_STEP, bordersOpen, clampDealGold, dealsOn, eligibleTeamRecipients, freeExportableResource, freeGpt, goldToOffer, MAX_DEAL_GPT, spareSupplyOf, withDealTerms } from './deals';
import { pendingOutgoingResources } from './stockpile';
import { relationWith, sameDiplomaticAction, withoutOrdersTo } from './diplomacy';
import { acceptedOrders } from './orders';
import { distance, hexAt } from './hex';
import { empireMembers, empireOfPlayer, headNamesIfMet, isTeamAlive, unmetPlayer, upkeepPrice, upkeepWaiver, waivedUpkeep } from './empires';
import { hiddenEmpire, endsTheirOffer, OUTSTANDING, pendingOffer, pendingOfferReason, replacesText } from './offerStatus';
import { actButton, canImpose, imposable, ourAct, settleButton, settlementFront } from './limitedWars';
import { MATERIALS } from './resources';
import { thousands } from './score';
import type { DealSuggestion, DiplomaticAction, Hex, Order, OrderError, PlayerId, PlayerView, Relation, ResourceTerm, SupplyKind, TeamId, TreatyKind } from './types';

export type TradeSide = 'buy' | 'sell';
export type PaymentMode = 'lump' | 'gpt';

/** Online Trade rows while the host's price is on its way, and when it never came. */
export const ASKING_FOR_PRICE = 'Asking for a price…';
export const NO_HOST_REPLY = 'No reply yet.';

/** Currently tradeable treaty items in the Quick Deals Treaties grid, in player-facing order. */
export const TRADE_TREATIES: readonly TreatyKind[] = ['OpenBorders', 'Peace', 'Alliance'];

/** All agreement chips shown in the Deal Table, in player-facing order. */
export const DEAL_KINDS: readonly TreatyKind[] = ['OpenBorders', 'Peace', 'Alliance', 'Trade'];

export type TradeRowStatus =
  | 'queued'
  | 'willing'
  | 'wont_pay'
  | 'unaffordable'
  | 'human'
  | 'no_quotes'
  | 'no_answer'
  | 'refused'
  | 'unavailable';

export interface TradeRow {
  team: TeamId;
  relation: Relation | undefined;
  status: TradeRowStatus;
  /** Signed Gold from the player's side: negative = they pay you, 0 = free, positive = you pay them. */
  gold: number | null;
  /** Human-readable explanation when unavailable, refused, or not paying Gold. */
  reason: string | null;
  action: DiplomaticAction | undefined;
  queuedOrder: Order | undefined;
  /** True when one-click Offer (or Peace talks) is immediately actionable. */
  canQuickOffer: boolean;
  /** True when the player can jump to the empire's deal builder to negotiate manually. */
  canOpenDeal: boolean;
  /** Limited wars: this Peace opens the peace table, which settles cities instead of a price. */
  settlesCities?: string;
  replaces: string | null;
  joinWar: string | null;
  /** Gold a turn you would pay while it lasts (an Alliance's upkeep); absent when there is none. */
  upkeep?: number;
  /** Why none of it is due this turn (`upkeepWaiver`). */
  waiver?: string | null;
}

/** The upkeep that comes on top of a Gold price, or null. With no Gold either way the upkeep is the price itself, and only the reason for its waiver is left to say. */
export const upkeepNote = (row: TradeRow): string | null =>
  (row.status !== 'willing' && row.status !== 'unaffordable') || !row.upkeep || row.gold === null ? null
    : row.gold ? (row.waiver ? waivedUpkeep(row.upkeep, row.waiver) : `You pay ${upkeepPrice(row.upkeep)}`)
      : row.waiver ? row.waiver.replace(/^none for now: o/, 'O') : null;

/**
 * "What would it take?": whether this client can quote an AI's deal price. Local games ask the
 * engine at once (`suggestDealGold`); online games ask the host (`requestDealGold`).
 */
export function canQuoteDeal(client: Pick<GameClient, 'suggestDealGold' | 'requestDealGold' | 'canQuoteDeals'> | null | undefined): boolean {
  if (typeof client?.suggestDealGold === 'function') return true;
  return typeof client?.requestDealGold === 'function' && !!client.canQuoteDeals?.();
}

/**
 * The living AI seat to query for a team's deal valuation, matching `useDealQuote` in `ui/dealQuotes.ts`.
 * Returns undefined if the team has no living members or any living human member.
 */
export function aiDealTarget(view: PlayerView, team: TeamId): PlayerView['players'][number] | undefined {
  const living = empireMembers(view, team).filter((p) => p.alive);
  return living.length > 0 && living.every((p) => !p.is_human) ? living[0] : undefined;
}

const prices = new WeakMap<PlayerView, Map<string, DealSuggestion>>();
/**
 * What AI empire `team` asks for a `kind` offer now, as the deal page prices it: the Gold you add (0 when they take it as
 * it stands), 'refused' to skip an unaffordable, rejected or still pending tip, null for an unknown price.
 */
export function dealPrice(client: Pick<GameClient, 'suggestDealGold'> | null | undefined, view: PlayerView, orders: readonly Order[], team: TeamId, kind: TreatyKind,
  hostQuote?: (to: number, kind: TreatyKind) => DealSuggestion | null | undefined): number | 'refused' | null {
  const target = aiDealTargetForTerms(view, team);
  if (!target) return null;
  let quote;
  if (hostQuote) {
    quote = hostQuote(target.id, kind);
    if (quote === undefined) return 'refused'; // Hold this tip until the host answers.
    if (quote === null) return null; // Timed out: retain the unpriced advice.
  } else {
    if (!client?.suggestDealGold) return null;
    const known = prices.get(view) ?? new Map<string, DealSuggestion>();
    prices.set(view, known);
    const key = `${team}:${kind}`;
    quote = known.get(key) ?? client.suggestDealGold(view.me, target.id, kind);
    known.set(key, quote);
  }
  if (quote.unavailable) return null;
  if (quote.no_answer || !quote.acceptable) return 'refused';
  const gold = Math.max(0, clampDealGold(quote.gold));
  if (gold && kind !== 'Peace' && !roadTo(view, team)) return 'refused';
  return gold > 0 && (!quote.affordable || gold > goldToOffer(view, withoutOrdersTo(view, orders, team))) ? 'refused' : gold;
}

/**
 * The living AI seat on `team` that satisfies core's single-recipient rule for `resources`.
 * Prefer a connected seat even for Food alone. Fall back for treaties that need no route.
 */
export function aiDealTargetForTerms(
  view: PlayerView,
  team: TeamId,
  resources: readonly ResourceTerm[] = [],
  food = 0,
): PlayerView['players'][number] | undefined {
  const base = aiDealTarget(view, team);
  if (!base) return undefined;
  const eligible = eligibleTeamRecipients(view, team, resources);
  return eligible.find((p) => food <= 0 || foodCapacity(view, [p]) >= food) ?? base;
}

/** Synthesize the standalone Trade proposal action when deals are enabled (core omits empty Trade). */
function syntheticTradeAction(view: PlayerView, team: TeamId): DiplomaticAction | undefined {
  if (!dealsOn(view) || team === view.team) return undefined;
  const rel = relationWith(view, team);
  const met = view.diplomacy.met === undefined || view.diplomacy.met.includes(team);
  const outstanding = view.diplomacy.proposals != null && pendingOffer(view, team)?.from === view.team;
  const blocked_reason = !met
    ? 'Not met yet.'
    : !rel || rel.state === 'War'
      ? 'At War: make Peace first.'
      : outstanding
        ? OUTSTANDING
        : null;
  return {
    order: { type: 'ProposeTreaty', to: team, kind: 'Trade' },
    cost: 0,
    betrayal: false,
    effective_turn: view.turn + 1,
    blocked_reason,
  };
}

/** The treaty offer we could send `team` now, if any. */
export function proposeAction(view: PlayerView, team: TeamId, kind: TreatyKind): DiplomaticAction | undefined {
  const existing = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === team && a.order.kind === kind);
  const action = (existing && imposable(view, existing)) ?? (kind === 'Trade' ? syntheticTradeAction(view, team) : undefined);
  return action && kind === 'Trade' && !action.blocked_reason && !roadTo(view, team)
    ? { ...action, blocked_reason: ROAD_REQUIRED } : action;
}

/** The agreement the deal table opens on: the asked one, else the first we can offer. */
export function firstDealKind(view: PlayerView, team: TeamId): TreatyKind | null {
  return DEAL_KINDS.find((k) => { const a = proposeAction(view, team, k); return !!a && !a.blocked_reason; }) ?? null;
}

export function joinWarText(action: DiplomaticAction | undefined, view: PlayerView): string | null {
  if (!action || action.order.type !== 'ProposeTreaty' || action.order.kind !== 'Alliance') return null;
  const you = [...new Set((action.new_wars ?? []).filter((w) => w.team === view.team).map((w) => w.enemy))];
  if (!you.length) return null;
  return `Joins you to the war against ${headNamesIfMet(view, you).join(' and ')}`;
}

/**
 * Why an agreement can't be offered to `team` now, in the player's terms. A treaty that doesn't
 * fit the relation ("Already at Peace.") says so first, before any refusal the core gives.
 */
export function unavailableReason(view: PlayerView, team: TeamId, kind: TreatyKind, relation: Relation | undefined, action: DiplomaticAction | undefined): string {
  const misfit = relationMisfit(view, team, kind, relation);
  if (misfit) return misfit;
  if (action?.blocked_reason) {
    return action.blocked_reason === OUTSTANDING
      ? pendingOfferReason(view, team) ?? action.blocked_reason
      : action.blocked_reason;
  }
  return 'Not available right now.';
}

/** The treaty already holds, or the relation rules it out ("At War: make Peace first."); else null. */
export function relationMisfit(view: PlayerView, team: TeamId, kind: TreatyKind, relation: Relation | undefined): string | null {
  if (kind === 'OpenBorders') {
    if (relation?.state === 'Alliance') return 'Borders are already open through your Alliance.';
    if (bordersOpen(view, team)) return 'Borders are already open.';
    if (relation?.state === 'War') return 'At War: make Peace first.';
  } else if (kind === 'Peace') {
    if (relation?.state === 'Alliance') return 'Already allied.';
    if (relation?.state === 'Peace') return 'Already at Peace.';
  } else if (kind === 'Alliance') {
    if (relation?.state === 'Alliance') return 'Already allied.';
    if (relation?.state === 'War') return 'At War: make Peace first.';
  } else if (kind === 'Trade') {
    if (relation?.state === 'War') return 'At War: make Peace first.';
  }
  return null;
}

const BUY_RANK: Record<TradeRowStatus, number> = {
  queued: 0,
  willing: 1,
  unaffordable: 2,
  human: 3,
  no_quotes: 4,
  no_answer: 5,
  refused: 6,
  wont_pay: 7,
  unavailable: 8,
};

const SELL_RANK: Record<TradeRowStatus, number> = {
  queued: 0,
  willing: 1,
  wont_pay: 2,
  human: 3,
  no_quotes: 4,
  no_answer: 5,
  refused: 6,
  unaffordable: 7,
  unavailable: 8,
};

/**
 * Build and rank all met living empires for `kind` in either `buy` (lowest cost first)
 * or `sell` (highest Gold offer first) mode.
 */
export function buildQuickTradeRows(
  view: PlayerView,
  orders: readonly Order[],
  client: Pick<GameClient, 'suggestDealGold'> | null | undefined,
  side: TradeSide,
  kind: TreatyKind,
  /** Online games: the host's quotes so far (undefined = asked, not answered yet; null = no reply). */
  hostQuote?: (to: number) => DealSuggestion | null | undefined,
  /** An order the engine or the host refused is still found here, but uses nothing. */
  errors: readonly OrderError[] = [],
): TradeRow[] {
  const live = acceptedOrders(orders, errors);
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team));
  const canQuery = typeof client?.suggestDealGold === 'function' || !!hostQuote;

  const rows = metTeams.map((standing): TradeRow => {
    const team = standing.team;
    const relation = relationWith(view, team);
    const action = proposeAction(view, team, kind);
    const queuedOrder = action
      ? orders.find((o) => sameDiplomaticAction(o, action.order))
      : undefined;

    if (queuedOrder?.type === 'ProposeTreaty' || queuedOrder?.type === 'ProposeSettlement') {
      const act = queuedOrder.type === 'ProposeSettlement' ? ourAct(view, queuedOrder) : 'offer';
      return {
        team,
        relation,
        status: 'queued',
        gold: queuedOrder.type === 'ProposeTreaty' ? queuedOrder.gold ?? 0 : 0,
        // Terms that are more than an offer say what they are.
        reason: act === 'offer' ? null : actButton(view, team, act),
        action,
        queuedOrder,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
        joinWar: joinWarText(action, view),
      };
    }

    if (!action || action.blocked_reason) {
      return {
        team,
        relation,
        status: 'unavailable',
        gold: null,
        reason: unavailableReason(view, team, kind, relation, action),
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
        joinWar: null,
      };
    }

    // Limited wars: this Peace is about cities, so there is no Gold price to quote.
    if (kind === 'Peace' && settlementFront(view, team)) {
      return {
        team, relation, action, status: 'unavailable', gold: null, reason: 'Choose who keeps each city.', settlesCities: canImpose(view, team) ? settleButton(view, team) : 'Settles cities', queuedOrder: undefined,
        canQuickOffer: false, canOpenDeal: !view.finished, replaces: null, joinWar: null,
      };
    }

    const row = {
      team,
      relation,
      action,
      gold: null,
      queuedOrder: undefined,
      canQuickOffer: false,
      canOpenDeal: !view.finished,
      replaces: view.finished ? null : replacesText(view, orders, action.order),
      joinWar: joinWarText(action, view),
      upkeep: action.upkeep && !isNoGoldPlayer(view) ? action.upkeep : undefined,
      waiver: upkeepWaiver(view, team),
    };
    const aiTarget = aiDealTargetForTerms(view, team);

    if (!aiTarget) {
      return { ...row, status: 'human', reason: 'Human player. Make a deal to ask.' };
    }

    if (!canQuery) {
      return { ...row, status: 'no_quotes', reason: 'Live quotes unavailable here.' };
    }

    const quote = typeof client?.suggestDealGold === 'function'
      ? client.suggestDealGold(view.me, aiTarget.id, kind)
      : hostQuote!(aiTarget.id);
    if (!quote) {
      return { ...row, status: 'no_quotes', reason: quote === null ? NO_HOST_REPLY : ASKING_FOR_PRICE };
    }
    if (quote.unavailable) {
      return { ...row, status: 'no_quotes', reason: 'Live quotes unavailable here.' };
    }
    if (quote.no_answer) {
      return { ...row, status: 'no_answer', reason: 'Would not answer right now.' };
    }
    if (!quote.acceptable) {
      return { ...row, status: 'refused', reason: quote.reason ?? 'Would not accept right now.' };
    }

    const gold = clampDealGold(quote.gold);
    if (gold && kind !== 'Peace' && !roadTo(view, team)) {
      return { ...row, status: 'unavailable', reason: ROAD_REQUIRED };
    }
    if (side === 'sell') {
      if (gold < 0) {
        return { ...row, status: 'willing', gold, reason: null, canQuickOffer: row.canOpenDeal };
      }
      return {
        ...row,
        status: 'wont_pay',
        gold,
        reason: gold === 0 ? 'Accepts for free.' : `Asks ${thousands(gold)} Gold.`,
      };
    }

    // Buy mode: any acceptable deal, flagging when treasury falls short.
    // `queueDiplomacy` replaces any queued diplomatic order to the same team, so exclude its Gold commitment.
    const have = goldToOffer(view, withoutOrdersTo(view, live, team));
    const affordable = gold <= 0 || (quote.affordable && gold <= have);
    if (!affordable) {
      return {
        ...row,
        status: 'unaffordable',
        gold,
        reason: `Need ${gold - Math.max(0, have)} more Gold (you have ${Math.max(0, have)}).`,
      };
    }

    return { ...row, status: 'willing', gold, reason: null, canQuickOffer: row.canOpenDeal };
  });

  const ranks = side === 'buy' ? BUY_RANK : SELL_RANK;
  return rows.sort((a, b) => {
    const rankDiff = ranks[a.status] - ranks[b.status];
    if (rankDiff !== 0) return rankDiff;
    if (a.gold !== null && b.gold !== null && a.gold !== b.gold) {
      // Lower signed gold is always better for the player:
      // -80 (they pay 80) < -40 (they pay 40) < 0 (free) < 30 (you pay 30) < 60 (you pay 60).
      return a.gold - b.gold;
    }
    return a.team - b.team;
  });
}

export interface SellableResource {
  resource: SupplyKind;
  /** What you can still sell, after this turn's orders. */
  free: number;
}

export interface BuyableResource {
  resource: SupplyKind;
  /** What the met living rivals have free between them. */
  totalFree: number;
  /** Number of met living rivals with any to sell. */
  sellerCount: number;
}

export type TradeItem = SupplyKind | 'Food';

/** The step of the amount to trade, and what it starts at: Food runs each turn, a material moves once. */
export const tradeStep = (item: TradeItem): number => (item === 'Food' ? 1 : DEAL_RESOURCE_STEP);

export function tradeTerms(item: TradeItem, side: TradeSide, quantity: number) {
  const amount = side === 'sell' ? quantity : -quantity;
  return item === 'Food' ? { resources: [], food: amount } : { resources: [{ resource: item, amount }], food: 0 };
}

export interface ResourceTradeRow {
  team: TeamId;
  relation: Relation | undefined;
  resource: TradeItem;
  side: TradeSide;
  paymentMode: PaymentMode;
  status: TradeRowStatus;
  /** Signed lump Gold from the player's side: negative = they pay you, positive = you pay them. */
  gold: number | null;
  /** Signed 30-turn Gold/turn from the player's side: negative = they pay you, positive = you pay them. */
  gpt: number | null;
  /** How much of this resource they have free to sell. */
  theirSpare: number;
  /** How much of it the viewer has free to sell (leaving out any order to this team). */
  ourSpare: number;
  reason: string | null;
  action: DiplomaticAction | undefined;
  queuedOrder: Order | undefined;
  queuedQuantity: number | null;
  canQuickOffer: boolean;
  canOpenDeal: boolean;
  replaces: string | null;
  /** No price, because one of you uses no Gold: goods can still be traded. */
  noGold?: 'you' | 'they';
}

/** Materials the viewer has some of to sell (in canonical era order). */
export function sellableResources(view: PlayerView, orders: readonly Order[]): SellableResource[] {
  return MATERIALS.map((resource) => ({ resource, free: freeExportableResource(view, orders, resource) }))
    .filter((r) => r.free > 0 || (spareSupplyOf(view, view.me, r.resource) ?? 0) > 0);
}

/**
 * Who on `team` could take or supply 1 `resource`. `revealed`: any living member knows it. `reachable`: one we have a
 * road to can make this trade. `spare`: the most any one of the reachable members holds, else of any member, so a
 * missing road is never reported as a missing technology or an empty stock.
 */
function tradePartners(
  view: PlayerView,
  team: TeamId,
  resource: SupplyKind,
  sign: 1 | -1,
): { revealed: boolean; reachable: boolean; spare: number } {
  const reachable = eligibleTeamRecipients(view, team, [{ resource, amount: sign }]);
  const knowing = view.players.filter((p) => p.team === team && p.alive && spareSupplyOf(view, p.id, resource) !== undefined);
  const holders = reachable.length ? reachable : knowing;
  return {
    revealed: knowing.length > 0,
    reachable: reachable.length > 0,
    spare: Math.max(0, ...holders.map((p) => spareSupplyOf(view, p.id, resource) ?? 0)),
  };
}

export interface KnownResourceDeposit {
  at: Hex;
  distance: number | null;
  ownerLabel: string;
  improved: boolean;
}

/** Up to `limit` nearest explored tiles holding `resource` outside the viewer's own territory. */
export function knownResourceDeposits(view: PlayerView, resource: SupplyKind, limit = 5): KnownResourceDeposit[] {
  const ownCities = view.cities.filter((c) => c.owner === view.me);
  const out: KnownResourceDeposit[] = [];
  for (let i = 0; i < view.tiles.length; i++) {
    const t = view.tiles[i];
    if (!t || !t.explored || t.resource !== resource) continue;
    if (t.owner === view.me) continue;
    const at = hexAt(i, view.width);
    const dist = ownCities.length
      ? Math.min(...ownCities.map((c) => distance(c.pos, at)))
      : null;
    const ownerLabel = t.owner === null || t.owner === undefined
      ? 'Unclaimed'
      : unmetPlayer(view, t.owner)
        ? 'Unknown empire'
        : empireOfPlayer(view, t.owner);
    out.push({
      at,
      distance: dist,
      ownerLabel,
      improved: Boolean(t.improvement && !t.improvement.pillaged),
    });
  }
  out.sort((a, b) => (a.distance ?? 9999) - (b.distance ?? 9999) || a.at.q - b.at.q || a.at.r - b.at.r);
  return out.slice(0, limit);
}

/** Nearest known living city of `team` to any of the viewer's cities (for "Show on map" on missing roads). */
export function nearestTeamCityHex(view: PlayerView, team: TeamId): Hex | null {
  const ownCities = view.cities.filter((c) => c.owner === view.me);
  const theirCities = view.cities.filter((c) => {
    const p = view.players.find((x) => x.id === c.owner);
    return p && p.team === team && p.alive;
  });
  if (!theirCities.length) return null;
  if (!ownCities.length) return theirCities[0].pos;
  let best = theirCities[0].pos;
  let bestDist = Infinity;
  for (const tc of theirCities) {
    const d = Math.min(...ownCities.map((oc) => distance(oc.pos, tc.pos)));
    if (d < bestDist) {
      bestDist = d;
      best = tc.pos;
    }
  }
  return best;
}

/** Materials at least one met living rival has some of to sell. */
export function buyableResources(view: PlayerView): BuyableResource[] {
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team));
  const out: BuyableResource[] = [];
  for (const resource of MATERIALS) {
    let totalFree = 0;
    let sellerCount = 0;
    for (const s of metTeams) {
      const sp = tradePartners(view, s.team, resource, -1).spare;
      if (sp > 0) {
        totalFree += sp;
        sellerCount += 1;
      }
    }
    if (sellerCount > 0) out.push({ resource, totalFree, sellerCount });
  }
  return out;
}

/** Where to start looking for a Gold-a-turn price: about this much lump Gold to 1 Gold a turn. A heuristic, not the AI's own valuation; it changes how many asks a price takes, never the price. */
const GPT_LUMP_GUESS = 24;

/** A resource quote: `undefined` while an online host is still asked, `null` when it did not reply. */
export type ResourceQuote = (to: number, gpt: number, resources: ResourceTerm[], food?: number) => DealSuggestion | null | undefined;

/**
 * The least whole number from `lo` to `hi` that passes `ok`, which holds from some point up and is
 * known to hold at `hi`. Searches outward from `guess`, so a close guess takes two or three asks:
 * online, each is a message to the host. Null as soon as an answer is missing.
 */
function leastAccepted(lo: number, hi: number, guess: number, ok: (x: number) => boolean | null): number | null {
  let bad = lo - 1;
  let good = hi;
  let probe = Math.min(hi - 1, Math.max(lo, guess));
  let step = 1;
  while (good - bad > 1) {
    const accepted = ok(probe);
    if (accepted === null) return null;
    if (accepted) good = probe;
    else bad = probe;
    probe += accepted ? -step : step;
    step *= 2;
    if (probe <= bad || probe >= good) probe = Math.floor((bad + good) / 2);
  }
  return good;
}

/**
 * Find the best pure 30-turn GPT price (with 0 lump Gold) by asking `quote` at different rates.
 * Lower signed GPT is always better for the player (negative = they pay you, positive = you pay them).
 */
function solveGptQuote(
  quote: (gpt: number) => ReturnType<ResourceQuote>,
  side: TradeSide,
  requesterMaxGpt: number,
): { status: 'willing' | 'wont_pay' | 'unaffordable' | 'no_answer' | 'no_quotes' | 'refused' | 'asking' | 'no_reply'; gpt: number | null } {
  let missing: 'asking' | 'no_reply' = 'asking';
  const ask = (gpt: number) => {
    const q = quote(gpt);
    if (!q) missing = q === null ? 'no_reply' : 'asking';
    return q;
  };
  const base = ask(0);
  if (!base) return { status: missing, gpt: null };
  if (base.unavailable) return { status: 'no_quotes', gpt: null };
  if (base.no_answer) return { status: 'no_answer', gpt: null };
  if (!base.acceptable) return { status: 'refused', gpt: null };

  const okAt = (gpt: number): boolean | null => {
    const q = ask(gpt);
    return q ? q.acceptable && !q.no_answer && !q.unavailable && q.gold <= 0 : null;
  };
  const guess = Math.ceil(base.gold / GPT_LUMP_GUESS);
  // Buy side: check if free (or even negative GPT, e.g. warring-ally aid) at 0 first.
  if (side === 'buy' && base.gold <= 0) return { status: 'willing', gpt: 0 };
  const cap = side === 'sell' ? -1 : Math.min(MAX_DEAL_GPT, Math.max(0, requesterMaxGpt));
  const capOk = cap !== 0 && okAt(cap);
  if (capOk === null) return { status: missing, gpt: null };
  if (!capOk) return side === 'sell' ? { status: 'wont_pay', gpt: 0 } : { status: 'unaffordable', gpt: null };
  const gpt = leastAccepted(side === 'sell' ? -MAX_DEAL_GPT : 1, cap, guess, okAt);
  return gpt === null ? { status: missing, gpt: null } : { status: 'willing', gpt };
}

/** Keep a queued sale visible while pricing a different quantity. A bundle is a different deal. */
function queuedQuantity(o: Extract<Order, { type: 'ProposeTreaty' }>, item: TradeItem, side: TradeSide): number | null {
  const res = o.resources ?? [];
  const amount = item === 'Food' && !res.length ? o.food_per_turn
    : !o.food_per_turn && res.length === 1 && res[0].resource === item ? res[0].amount : 0;
  return amount && (amount > 0) === (side === 'sell') ? Math.abs(amount) : null;
}

function describeReplacedTrade(o: Extract<Order, { type: 'ProposeTreaty' }>): string {
  const res = o.resources ?? [];
  if (o.food_per_turn && !res.length) {
    return `Replaces your queued offer to ${o.food_per_turn > 0 ? 'sell' : 'buy'} ${Math.abs(o.food_per_turn)} Food a turn`;
  }
  if (res.length === 1 && !o.food_per_turn) {
    const r = res[0];
    return `Replaces your queued ${r.amount > 0 ? 'sell' : 'buy'} ${r.resource} Trade offer (${Math.abs(r.amount)} ${r.resource})`;
  }
  return 'Replaces your queued Trade offer';
}

/** How the engine refuses an offer for want of Food (core `check_trade_route`). */
const FOOD_SHORT = 'Insufficient connected Food surplus';
/** The Food a turn an offer of this `kind`, with these `resources`, can still send `team` beside this turn's other offers and answers. Buyers on
 *  separate roads eat separate harvests, and only the engine knows which share one, so it is asked about that very offer. Any other refusal says
 *  nothing about Food. A guest in an online game can't ask it: the whole amount, until the host refuses the offer. */
export function foodLeft(view: PlayerView, orders: readonly Order[], client: Partial<Pick<GameClient, 'validate'>> | null | undefined, team: TeamId, partners: readonly { id: PlayerId }[],
  kind: TreatyKind = 'Trade', resources: readonly ResourceTerm[] = []): number {
  const most = foodCapacity(view, partners), rest = withoutOrdersTo(view, orders, team);
  const sends = (o: Order) => Math.max(0, o.type === 'ProposeTreaty' ? o.food_per_turn ?? 0
    : o.type === 'RespondToProposal' && o.accept ? -(view.diplomacy.proposals.find((p) => p.id === o.proposal)?.food_per_turn ?? 0) : 0);
  const sent = rest.reduce((n, o) => n + sends(o), 0);
  if (!most || !sent || !client?.validate) return most;
  const fits = (n: number) => !client.validate!(view.me, [...rest, withDealTerms({ type: 'ProposeTreaty', to: team, kind }, 0, 0, resources, n)]).some((e) => e.index === rest.length && e.message.startsWith(FOOD_SHORT));
  if (fits(most)) return most;
  // Usually they share one harvest, and the difference is the answer at once.
  let good = 0, bad = most, probe = Math.max(1, most - sent);
  while (bad - good > 1) {
    if (fits(probe)) good = probe; else bad = probe;
    probe = probe === good && good === most - sent ? good + 1 : Math.floor((good + bad) / 2);
  }
  return good;
}

/** Compare the same quantity across empires, asking for the entire offer at every price. */
export function buildResourceTradeRows(
  view: PlayerView,
  orders: readonly Order[],
  client: (Pick<GameClient, 'suggestTradeGold'> & Partial<Pick<GameClient, 'validate'>>) | null | undefined,
  side: TradeSide,
  resource: TradeItem,
  paymentMode: PaymentMode,
  /** Online games: the host's quotes so far. */
  hostQuote?: ResourceQuote,
  quantity = tradeStep(resource),
  /** A refused order is still shown, but uses nothing. */
  errors: readonly OrderError[] = [],
): ResourceTradeRow[] {
  if (!Number.isInteger(quantity) || quantity < 1 || quantity > (resource === 'Food' ? MAX_DEAL_FOOD : MAX_DEAL_RESOURCE)) return [];
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team));
  const terms = tradeTerms(resource, side, quantity);
  const { resources, food } = terms;
  const rows: ResourceTradeRow[] = [], live = acceptedOrders(orders, errors);
  for (const { team } of metTeams) {
    const relation = relationWith(view, team);
    const rest = withoutOrdersTo(view, live, team);
    const action = proposeAction(view, team, 'Trade');
    const supply = resource === 'Food' ? null : tradePartners(view, team, resource, side === 'sell' ? 1 : -1);
    const theirSpare = supply?.spare ?? 0;
    const ourSpare = resource === 'Food' ? foodLeft(view, live, client, team, eligibleTeamRecipients(view, team))
      : freeExportableResource(view, rest, resource);
    const queued = orders.find((o): o is Extract<Order, { type: 'ProposeTreaty' }> =>
      o.type === 'ProposeTreaty' && o.to === team && o.kind === 'Trade');
    const queuedAmount = queued ? queuedQuantity(queued, resource, side) : null;
    const row = {
      team, relation, resource, side, paymentMode, theirSpare,
      ourSpare, action, queuedOrder: queued, queuedQuantity: queuedAmount, canQuickOffer: false, canOpenDeal: false, replaces: null,
    };
    if (queued && queuedAmount === quantity) {
      rows.push({ ...row, status: 'queued', gold: queued.gold ?? 0, gpt: queued.gold_per_turn ?? 0, reason: null });
      continue;
    }

    // Only the amount of a strategic resource is public. A Food buyer has to ask each partner for a price.
    if (supply && side === 'buy' && theirSpare <= 0) continue;
    const unavailable = (reason: string) => rows.push({ ...row, status: 'unavailable', gold: null, gpt: null, reason });
    if (supply && !supply.revealed && relation?.state !== 'War') {
      unavailable(`They have not revealed ${resource} yet.`);
      continue;
    }
    if (!action || action.blocked_reason) {
      unavailable(unavailableReason(view, team, 'Trade', relation, action));
      continue;
    }
    if (side === 'sell' && ourSpare < quantity) {
      if (resource === 'Food') unavailable(ourSpare ? `You can supply up to ${ourSpare} Food a turn.` : foodCapacity(view, eligibleTeamRecipients(view, team)) ? 'This turn’s other deals already use this Food.' : 'You have no Food to send them.');
      else if (ourSpare > 0) unavailable(`You have only ${ourSpare} ${resource} free.`);
      else unavailable(pendingOutgoingResources(view, resource) > 0
        ? `Your free ${resource} is already promised in an open offer.`
        : `This turn’s orders already use your ${resource}.`);
      continue;
    }
    if (supply && !supply.reachable) {
      unavailable(`You need a road to their teammate who can trade ${resource}.`);
      continue;
    }
    if (supply && side === 'buy' && theirSpare < quantity) {
      unavailable(`They have only ${theirSpare} ${resource} free.`);
      continue;
    }
    if (supply && !eligibleTeamRecipients(view, team, resources).length) {
      unavailable(`No connected partner can trade ${quantity} ${resource}.`);
      continue;
    }
    const replaces = view.finished ? null : queuedAmount ? 'Replaces your queued offer'
      : (replacesText(view, orders, action.order) ?? (queued ? describeReplacedTrade(queued) : endsTheirOffer(view, team)));
    const baseRow = { ...row, canOpenDeal: !view.finished, replaces };
    if (isNoGoldPlayer(view) || giftRecipient(view, team) === null) {
      rows.push({ ...baseRow, status: 'unavailable', gold: null, gpt: null, noGold: isNoGoldPlayer(view) ? 'you' : 'they',
        reason: `${isNoGoldPlayer(view) ? 'You use' : 'They use'} no Gold. Customize to trade goods instead.` });
      continue;
    }
    const aiTarget = aiDealTargetForTerms(view, team, resources, food);
    if (!aiTarget) {
      rows.push({ ...baseRow, status: 'human', gold: null, gpt: null, reason: 'Human player. Change the terms to make an offer.' });
      continue;
    }
    // Online the host prices only a team's first living seat.
    const quote: ResourceQuote | undefined = client?.suggestTradeGold
      ? (to, gpt, ...goods) => client.suggestTradeGold!(view.me, to, 'Trade', gpt, ...goods)
      : aiTarget.id === aiDealTarget(view, team)?.id ? hostQuote : undefined;
    if (!quote) {
      rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: 'Live resource quotes unavailable here.' });
      continue;
    }
    const ask = (gpt: number) => food ? quote(aiTarget.id, gpt, resources, food) : quote(aiTarget.id, gpt, resources);

    if (paymentMode === 'gpt') {
      const cap = freeGpt(view, rest);
      const res = solveGptQuote(ask, side, cap);
      if (res.status === 'asking' || res.status === 'no_reply') {
        rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: res.status === 'asking' ? ASKING_FOR_PRICE : NO_HOST_REPLY });
      } else if (res.status === 'no_quotes') {
        rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: 'Live resource quotes unavailable here.' });
      } else if (res.status === 'no_answer') {
        rows.push({ ...baseRow, status: 'no_answer', gold: null, gpt: null, reason: 'Would not answer right now.' });
      } else if (res.status === 'refused') {
        rows.push({ ...baseRow, status: 'refused', gold: null, gpt: null, reason: side === 'sell' ? `Doesn’t need ${resource} right now.` : 'Would not sell right now.' });
      } else if (res.status === 'wont_pay') {
        rows.push({ ...baseRow, status: 'wont_pay', gold: 0, gpt: 0, reason: 'Won’t pay Gold a turn.' });
      } else if (res.status === 'unaffordable') {
        rows.push({
          ...baseRow,
          status: 'unaffordable',
          gold: null,
          gpt: null,
          reason: cap === 0 ? 'You have no spare Gold income to promise.' : `Need more than ${cap} Gold a turn.`,
        });
      } else {
        rows.push({ ...baseRow, status: 'willing', gold: 0, gpt: res.gpt, reason: null, canQuickOffer: baseRow.canOpenDeal });
      }
      continue;
    }

    // Lump Gold mode.
    const price = ask(0);
    if (!price) {
      rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: price === null ? NO_HOST_REPLY : ASKING_FOR_PRICE });
      continue;
    }
    if (price.unavailable) {
      rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: 'Live resource quotes unavailable here.' });
      continue;
    }
    if (price.no_answer) {
      rows.push({ ...baseRow, status: 'no_answer', gold: null, gpt: null, reason: 'Would not answer right now.' });
      continue;
    }
    if (!price.acceptable) {
      rows.push({ ...baseRow, status: 'refused', gold: null, gpt: null, reason: side === 'sell' ? `Doesn’t need ${resource} right now.` : 'Would not sell right now.' });
      continue;
    }
    const gold = clampDealGold(price.gold);
    if (side === 'sell') {
      if (gold < 0) {
        rows.push({ ...baseRow, status: 'willing', gold, gpt: 0, reason: null, canQuickOffer: baseRow.canOpenDeal });
      } else {
        rows.push({
          ...baseRow,
          status: 'wont_pay',
          gold,
          gpt: 0,
          reason: gold === 0 ? 'Won’t pay Gold.' : `Asks ${thousands(gold)} Gold.`,
        });
      }
      continue;
    }

    const have = goldToOffer(view, rest);
    const affordable = gold <= 0 || (price.affordable && gold <= have);
    if (!affordable) {
      rows.push({
        ...baseRow,
        status: 'unaffordable',
        gold,
        gpt: 0,
        reason: `Need ${gold - Math.max(0, have)} more Gold (you have ${Math.max(0, have)}).`,
      });
      continue;
    }
    rows.push({ ...baseRow, status: 'willing', gold, gpt: 0, reason: null, canQuickOffer: baseRow.canOpenDeal });
  }

  // Best offer first only once every price is in, so rows don't shuffle under the pointer as they arrive.
  if (rows.some((row) => row.reason === ASKING_FOR_PRICE)) return rows.sort((a, b) => a.team - b.team);
  const ranks = side === 'buy' ? BUY_RANK : SELL_RANK;
  return rows.sort((a, b) => {
    const rankDiff = ranks[a.status] - ranks[b.status];
    if (rankDiff !== 0) return rankDiff;
    const pa = paymentMode === 'gpt' ? a.gpt : a.gold;
    const pb = paymentMode === 'gpt' ? b.gpt : b.gold;
    if (pa !== null && pb !== null && pa !== pb) return pa - pb;
    return a.team - b.team;
  });
}
