// Quick Trade overview model (issue #562): ranks met empires by their AI deal valuation
// (`client.suggestDealGold`) for Buy (lowest cost first) and Sell (highest Gold offer first).
// Reuses core's `view.diplomacy.actions` and the AI's fogged valuation without duplicating rules.
import type { GameClient } from './client';
import { isNoGoldPlayer } from './data';
import { ROAD_REQUIRED, roadTo, bordersOpen, clampDealGold, dealsOn, eligibleTeamRecipients, freeExportableResource, freeGold, freeGpt, MAX_DEAL_GPT, pendingOutgoingResources, renewableSpareSupplyOf, renewalExportCreditForTeam, spareSupplyOf } from './deals';
import { relationWith, sameDiplomaticAction, withoutOrdersTo } from './diplomacy';
import { distance, hexAt } from './hex';
import { empireMembers, empireOfPlayer, headNamesIfMet, isTeamAlive, unmetPlayer, upkeepPrice, upkeepWaiver } from './empires';
import { hiddenEmpire, endsTheirOffer, OUTSTANDING, pendingOffer, pendingOfferReason, replacesText } from './offerStatus';
import { STRATEGIC_RESOURCES } from './resources';
import { thousands } from './score';
import type { DealSuggestion, DiplomaticAction, Hex, Order, PlayerView, Relation, Resource, ResourceTerm, TeamId, TreatyKind } from './types';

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
  replaces: string | null;
  joinWar: string | null;
  /** Gold a turn you would pay while it lasts (an Alliance's upkeep); absent when there is none. */
  upkeep?: number;
  /** Why none of it is due this turn (`upkeepWaiver`). */
  waiver?: string | null;
}

/** The upkeep that comes on top of a Gold price, or null. With no Gold either way the upkeep is the price itself, and only its waiver is left to say. */
export const upkeepNote = (row: TradeRow): string | null =>
  (row.status !== 'willing' && row.status !== 'unaffordable') || !row.upkeep || row.gold === null ? null
    : row.gold ? `You pay ${upkeepPrice(row.upkeep, row.waiver)}` : row.waiver ? row.waiver.replace(/^n/, 'N') : null;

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
  return gold > 0 && (!quote.affordable || gold > freeGold(view, withoutOrdersTo(view, orders, team))) ? 'refused' : gold;
}

/**
 * The living AI seat on `team` that satisfies core's single-recipient rule for `resources`.
 * Prefer a connected seat even for Food alone. Fall back for treaties that need no route.
 */
export function aiDealTargetForTerms(
  view: PlayerView,
  team: TeamId,
  resources: readonly ResourceTerm[] = [],
): PlayerView['players'][number] | undefined {
  const base = aiDealTarget(view, team);
  if (!base) return undefined;
  const eligible = eligibleTeamRecipients(view, team, resources);
  return eligible.find((p) => !p.is_human) ?? base;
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
  const action = existing ?? (kind === 'Trade' ? syntheticTradeAction(view, team) : undefined);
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
  errors?: readonly { index: number }[],
): TradeRow[] {
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team, orders, errors));
  const canQuery = typeof client?.suggestDealGold === 'function' || !!hostQuote;

  const rows = metTeams.map((standing): TradeRow => {
    const team = standing.team;
    const relation = relationWith(view, team);
    const action = view.diplomacy.actions.find(
      (a) => a.order.type === 'ProposeTreaty' && a.order.to === team && a.order.kind === kind,
    );
    const queuedOrder = action
      ? orders.find((o) => sameDiplomaticAction(o, action.order))
      : undefined;

    if (queuedOrder && queuedOrder.type === 'ProposeTreaty') {
      return {
        team,
        relation,
        status: 'queued',
        gold: queuedOrder.gold ?? 0,
        reason: null,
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
      return { ...row, status: 'human', reason: 'Human empire — negotiate directly.' };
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
    const have = freeGold(view, withoutOrdersTo(view, orders, team));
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
  resource: Resource;
  /** Total exportable spare supply this turn (before queued orders). */
  spare: number;
  /** Exportable spare supply still free after queued orders. */
  free: number;
}

export interface BuyableResource {
  resource: Resource;
  /** Total spare units held across met living rivals. */
  totalSpare: number;
  /** Number of met living rivals with at least 1 spare unit. */
  sellerCount: number;
}

export interface ResourceTradeRow {
  team: TeamId;
  relation: Relation | undefined;
  resource: Resource;
  side: TradeSide;
  paymentMode: PaymentMode;
  status: TradeRowStatus;
  /** Signed lump Gold from the player's side: negative = they pay you, positive = you pay them. */
  gold: number | null;
  /** Signed 30-turn Gold/turn from the player's side: negative = they pay you, positive = you pay them. */
  gpt: number | null;
  /** Counterparty's public exportable spare supply of this resource (including atomic renewal credit on Buy). */
  theirSpare: number;
  /** Counterparty's ordinary (non-renewal) spare supply of this resource. */
  theirOrdinarySpare: number;
  /** Viewer's free exportable spare supply of this resource (excluding any order to this team). */
  ourSpare: number;
  reason: string | null;
  action: DiplomaticAction | undefined;
  queuedOrder: Order | undefined;
  canQuickOffer: boolean;
  canOpenDeal: boolean;
  replaces: string | null;
}

/** Strategic resources the viewer has exportable spare supply (or expiring export renewal credit) for (in canonical era order). */
export function sellableResources(view: PlayerView, orders: readonly Order[]): SellableResource[] {
  const out: SellableResource[] = [];
  for (const resource of STRATEGIC_RESOURCES) {
    const spare = spareSupplyOf(view, view.me, resource) ?? 0;
    const maxCredit = Object.values(view.diplomacy?.renewable_export_credit ?? {})
      .reduce((m, byRes) => Math.max(m, byRes?.[resource] ?? 0), 0);
    if (spare > 0 || maxCredit > 0) {
      out.push({
        resource,
        spare: spare + maxCredit,
        free: freeExportableResource(view, orders, resource) + maxCredit,
      });
    }
  }
  return out;
}

/**
 * Who on `team` could take or supply 1 `resource`. `revealed`: any living member knows it. `reachable`: one we have a
 * road to can make this trade. `spare`: the most any one of the reachable members holds, else of any member, so a
 * missing road is never reported as a missing technology or an empty stock.
 */
function tradePartners(
  view: PlayerView,
  team: TeamId,
  resource: Resource,
  sign: 1 | -1,
  orders: readonly Order[] = [],
): { revealed: boolean; reachable: boolean; spare: number; ordinarySpare: number } {
  const reachable = eligibleTeamRecipients(view, team, [{ resource, amount: sign }], orders);
  const knowing = view.players.filter((p) => p.team === team && p.alive && spareSupplyOf(view, p.id, resource) !== undefined);
  const holders = reachable.length ? reachable : knowing;
  const spareOf = (id: number) => (sign < 0 ? renewableSpareSupplyOf(view, id, resource) : spareSupplyOf(view, id, resource)) ?? 0;
  return {
    revealed: knowing.length > 0,
    reachable: reachable.length > 0,
    spare: Math.max(0, ...holders.map((p) => spareOf(p.id))),
    ordinarySpare: Math.max(0, ...holders.map((p) => spareSupplyOf(view, p.id, resource) ?? 0)),
  };
}

export interface KnownResourceDeposit {
  at: Hex;
  distance: number | null;
  ownerLabel: string;
  improved: boolean;
}

/** Up to `limit` nearest explored tiles holding `resource` outside the viewer's own territory. */
export function knownResourceDeposits(view: PlayerView, resource: Resource, limit = 5): KnownResourceDeposit[] {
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

/** Strategic resources at least one met living rival has public exportable spare supply for. */
export function buyableResources(view: PlayerView, orders: readonly Order[], errors?: readonly { index: number }[]): BuyableResource[] {
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team, orders, errors));
  const out: BuyableResource[] = [];
  for (const resource of STRATEGIC_RESOURCES) {
    let totalSpare = 0;
    let sellerCount = 0;
    for (const s of metTeams) {
      const sp = tradePartners(view, s.team, resource, -1).spare;
      if (sp > 0) {
        totalSpare += sp;
        sellerCount += 1;
      }
    }
    if (sellerCount > 0) out.push({ resource, totalSpare, sellerCount });
  }
  return out;
}

/** Where to start looking for a Gold-a-turn price: about this much lump Gold to 1 Gold a turn. A heuristic, not the AI's own valuation; it changes how many asks a price takes, never the price. */
const GPT_LUMP_GUESS = 24;

/** A resource quote: `undefined` while an online host is still asked, `null` when it did not reply. */
export type ResourceQuote = (to: number, gpt: number, resources: ResourceTerm[]) => DealSuggestion | null | undefined;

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
  quote: ResourceQuote,
  to: number,
  resources: ResourceTerm[],
  side: TradeSide,
  requesterMaxGpt: number,
): { status: 'willing' | 'wont_pay' | 'unaffordable' | 'no_answer' | 'no_quotes' | 'refused' | 'asking' | 'no_reply'; gpt: number | null } {
  let missing: 'asking' | 'no_reply' = 'asking';
  const ask = (gpt: number) => {
    const q = quote(to, gpt, resources);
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

/** True when `o` is a queued 1-unit standalone Trade for the exact same `team`, `resource`, and direction. */
function isExactQueuedResourceTrade(o: Order, team: TeamId, resource: Resource, sign: 1 | -1): boolean {
  if (o.type !== 'ProposeTreaty' || o.to !== team || o.kind !== 'Trade') return false;
  const res = o.resources ?? [];
  return res.length === 1 && res[0].resource === resource && res[0].amount === sign;
}

/** Describe a queued Trade order that a different Trade to the same empire would replace. */
function describeReplacedTrade(o: Extract<Order, { type: 'ProposeTreaty' }>): string {
  const res = o.resources ?? [];
  if (res.length === 1) {
    const r = res[0];
    return `Replaces your queued ${r.amount > 0 ? 'sell' : 'buy'} ${r.resource} Trade offer`;
  }
  return 'Replaces your queued Trade offer';
}

/**
 * Build and rank met living empires for selling 1 unit of `resource` (highest-paying AI first)
 * or buying 1 unit of `resource` (cheapest AI first), in either Lump Gold or 30-turn GPT mode.
 */
export function buildResourceTradeRows(
  view: PlayerView,
  orders: readonly Order[],
  client: Pick<GameClient, 'suggestTradeGold'> | null | undefined,
  side: TradeSide,
  resource: Resource,
  paymentMode: PaymentMode,
  errors?: readonly { index: number }[],
  /** Online games: the host's quotes so far. */
  hostQuote?: ResourceQuote,
): ResourceTradeRow[] {
  const living = view.standings.filter((s) => s.team !== view.team && isTeamAlive(view, s.team));
  const metTeams = living.filter((s) => !hiddenEmpire(view, s.team, orders, errors));
  const quoteFor: ResourceQuote | undefined = typeof client?.suggestTradeGold === 'function'
    ? (to, gpt, resources) => client.suggestTradeGold!(view.me, to, 'Trade', gpt, resources)
    : hostQuote;
  const sign: 1 | -1 = side === 'sell' ? 1 : -1;
  const terms: ResourceTerm[] = [{ resource, amount: sign }];

  const rows: ResourceTradeRow[] = [];
  for (const standing of metTeams) {
    const team = standing.team;
    const relation = relationWith(view, team);
    const rest = withoutOrdersTo(view, orders, team);
    const { revealed, reachable, spare: theirSpare, ordinarySpare: theirOrdinarySpare } = tradePartners(view, team, resource, sign, rest);
    const ourSpare = freeExportableResource(view, rest, resource) + renewalExportCreditForTeam(view, team, resource);
    const action = proposeAction(view, team, 'Trade');
    const queuedOrder = orders.find((o) => isExactQueuedResourceTrade(o, team, resource, sign));

    if (queuedOrder && queuedOrder.type === 'ProposeTreaty') {
      rows.push({
        team,
        relation,
        resource,
        side,
        paymentMode,
        status: 'queued',
        gold: queuedOrder.gold ?? 0,
        gpt: queuedOrder.gold_per_turn ?? 0,
        theirSpare,
        theirOrdinarySpare,
        ourSpare,
        reason: null,
        action,
        queuedOrder,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
      });
      continue;
    }

    // Buy tab lists only empires that publicly hold spare supply of this resource.
    if (side === 'buy' && theirSpare <= 0) continue;

    // War first, then a missing technology: a road would not help with either.
    if (!revealed && relation?.state !== 'War') {
      rows.push({
        team,
        relation,
        resource,
        side,
        paymentMode,
        status: 'unavailable',
        gold: null,
        gpt: null,
        theirSpare,
        theirOrdinarySpare,
        ourSpare,
        reason: `They have not revealed ${resource} yet.`,
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
      });
      continue;
    }

    if (!action || action.blocked_reason) {
      rows.push({
        team,
        relation,
        resource,
        side,
        paymentMode,
        status: 'unavailable',
        gold: null,
        gpt: null,
        theirSpare,
        theirOrdinarySpare,
        ourSpare,
        reason: unavailableReason(view, team, 'Trade', relation, action),
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
      });
      continue;
    }

    if (side === 'sell' && ourSpare <= 0) {
      const pending = pendingOutgoingResources(view, resource);
      rows.push({
        team,
        relation,
        resource,
        side,
        paymentMode,
        status: 'unavailable',
        gold: null,
        gpt: null,
        theirSpare,
        theirOrdinarySpare,
        ourSpare,
        reason: pending > 0
          ? `Your spare ${resource} is already pledged in an open offer.`
          : `Your spare ${resource} is already promised to another offer.`,
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
      });
      continue;
    }

    // Our road reaches the team, but not the member who can make this trade.
    if (!reachable) {
      rows.push({
        team,
        relation,
        resource,
        side,
        paymentMode,
        status: 'unavailable',
        gold: null,
        gpt: null,
        theirSpare,
        theirOrdinarySpare,
        ourSpare,
        reason: `You need a road to their teammate who can trade ${resource}.`,
        action,
        queuedOrder: undefined,
        canQuickOffer: false,
        canOpenDeal: false,
        replaces: null,
      });
      continue;
    }

    const otherQueuedTrade = orders.find(
      (o): o is Extract<Order, { type: 'ProposeTreaty' }> =>
        o.type === 'ProposeTreaty' &&
        o.to === team &&
        o.kind === 'Trade' &&
        !isExactQueuedResourceTrade(o, team, resource, sign),
    );
    const replaces = view.finished
      ? null
      : (replacesText(view, orders, action.order) ?? (otherQueuedTrade ? describeReplacedTrade(otherQueuedTrade) : endsTheirOffer(view, team)));

    const baseRow = {
      team,
      relation,
      resource,
      side,
      paymentMode,
      theirSpare,
      theirOrdinarySpare,
      ourSpare,
      action,
      queuedOrder: undefined,
      canQuickOffer: false,
      canOpenDeal: !view.finished,
      replaces,
    };
    const aiTarget = aiDealTargetForTerms(view, team, terms);
    if (!aiTarget) {
      rows.push({ ...baseRow, status: 'human', gold: null, gpt: null, reason: 'Human empire — negotiate directly.' });
      continue;
    }
    // An online host prices only a team's first living seat (`DealQuote` in crates/wasm/src/host/mod.rs).
    const hostCannotPrice = quoteFor === hostQuote && aiTarget.id !== aiDealTarget(view, team)?.id;
    if (!quoteFor || hostCannotPrice) {
      rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: 'Live resource quotes unavailable here.' });
      continue;
    }

    if (paymentMode === 'gpt') {
      const cap = freeGpt(view, rest);
      const res = solveGptQuote(quoteFor, aiTarget.id, terms, side, cap);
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
    const quote = quoteFor(aiTarget.id, 0, terms);
    if (!quote) {
      rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: quote === null ? NO_HOST_REPLY : ASKING_FOR_PRICE });
      continue;
    }
    if (quote.unavailable) {
      rows.push({ ...baseRow, status: 'no_quotes', gold: null, gpt: null, reason: 'Live resource quotes unavailable here.' });
      continue;
    }
    if (quote.no_answer) {
      rows.push({ ...baseRow, status: 'no_answer', gold: null, gpt: null, reason: 'Would not answer right now.' });
      continue;
    }
    if (!quote.acceptable) {
      rows.push({ ...baseRow, status: 'refused', gold: null, gpt: null, reason: side === 'sell' ? `Doesn’t need ${resource} right now.` : 'Would not sell right now.' });
      continue;
    }
    const gold = clampDealGold(quote.gold);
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

    const have = freeGold(view, rest);
    const affordable = gold <= 0 || (quote.affordable && gold <= have);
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
